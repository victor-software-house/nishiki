import { Mount, Subscription } from "@effect/ui";
import { Html } from "@effect/ui/html";
import { Effect, Queue, Schema, Stream } from "effect";
import type {
  HudModel,
  ServerConfig,
  TabKind,
  WorkbenchModelType,
  WorkbenchMsgType,
} from "@/app/model";
import { INITIAL_HUD, ServerConfigSchema, WorkbenchModel, WorkbenchMsg } from "@/app/model";
import type { CommandItem } from "@/components/command-palette";
import { CommandPalette } from "@/components/command-palette";
import { FlickerInspector } from "@/components/flicker-inspector";
import { SparklineMount } from "@/components/sparkline";
import type { SelectOption } from "@/components/ui";
import {
  FluidBadge,
  FluidButton,
  FluidScrubber,
  FluidSelect,
  FluidSwitch,
  FluidTabs,
  formatThroughput,
  KeyCap,
} from "@/components/ui";
import { readUrlState, writeUrlState } from "@/lib/url-state";
import { MountPlayground } from "@/playground/playground-mount";
import { MountLinuxSandbox, sendSandboxCommand } from "@/sandbox/sandbox-mount";
import type { HudSnapshot } from "@/stream/store";
import { decodeCompareFrame, labRuntime } from "@/stream/store";
import {
  ensureGhosttyReady,
  fitGrid,
  GhosttyViewport,
  resolvePalette,
} from "@/terminal/ghostty-host";
import { loadNishikiWasm } from "@/wasm/nishiki-wasm";

const M = WorkbenchMsg;

const CARD_HEADER_CLS = [
  "flex flex-none flex-wrap items-center justify-between gap-2",
  "border-b border-border bg-surface-2 px-3 py-1.5",
].join(" ");

const SANDBOX_INTRO = [
  "Boots a real Linux 7.x kernel on WebAssembly using pithings/unkernel",
  "inside ghostty-web with zero backend server.",
  "Sample source files are mounted under /work and a live nishiki command",
  "highlights files and stdin pipes in 16-colour, 256-colour, or 24-bit TrueColor.",
].join(" ");

const SANDBOX_NOTICE = [
  "Lazy-loaded on demand (~10 MB Linux 7.x WASM kernel,",
  "GPL-2.0 source at github.com/pithings/unkernel).",
  "Requires WebAssembly JSPI (Chrome/Edge 137+, Firefox 153+, Safari 27+).",
].join(" ");

const CADENCE_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: "llm", label: "LLM Agent" },
  { value: "steady", label: "Steady" },
  { value: "firehose", label: "Uncapped Firehose" },
];

const DURATION_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: "8", label: "8 s" },
  { value: "20", label: "20 s" },
  { value: "45", label: "45 s" },
  { value: "90", label: "90 s" },
  { value: "0", label: "Uncapped" },
];

type DepthValue = "truecolor" | "256" | "16";

const DEPTH_OPTIONS: ReadonlyArray<{ readonly value: DepthValue; readonly label: string }> = [
  { value: "truecolor", label: "TrueColor (24-bit)" },
  { value: "256", label: "ANSI 256" },
  { value: "16", label: "ANSI 16 (Hue)" },
];

const LAYOUT_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: "split", label: "Split (Fast vs ZeroFlicker)" },
  { value: "zero", label: "ZeroFlicker only" },
  { value: "fast", label: "Fast only" },
];

function snapToModel(s: HudSnapshot): HudModel {
  return {
    pass: s.pass,
    frameIdx: s.frameIdx,
    frameCount: s.frameCount,
    chunks: s.chunks,
    totalChunks: s.totalChunks,
    bytes: s.bytes,
    totalBytes: s.totalBytes,
    elapsedMs: s.elapsedMs,
    fastMibS: s.fastMibS,
    fastChunksS: s.fastChunksS,
    fastP99Us: s.fastP99Us,
    fastFlickers: s.fastFlickers,
    fastAnsiBytes: s.fastAnsiBytes,
    zeroMibS: s.zeroMibS,
    zeroChunksS: s.zeroChunksS,
    zeroP99Us: s.zeroP99Us,
    zeroFlickers: s.zeroFlickers,
    zeroAnsiBytes: s.zeroAnsiBytes,
  };
}

function applyUiMode(mode: "dark" | "light"): void {
  document.documentElement.classList.toggle("dark", mode === "dark");
  document.documentElement.classList.toggle("light", mode === "light");
}

function syncUrl(m: WorkbenchModelType): void {
  writeUrlState({
    tab: m.tab,
    scenario: m.scenario,
    theme: m.theme,
    depth: m.depth,
    cadence: m.cadence,
    durationS: m.durationS,
    loop: m.loop,
    layout: m.layout,
    uiMode: m.uiMode,
  });
}

function triggerCastDownload(m: WorkbenchModelType): void {
  if (m.serverMode === "static") {
    const header = JSON.stringify({
      version: 2,
      width: m.cols,
      height: m.rows,
      title: `nishiki · ${m.scenario} (${m.theme})`,
    });
    const useFast = m.layout === "fast";
    const lines = [header];
    for (const f of labRuntime.frames) {
      const ansi = useFast ? f.fast.ansi : f.zero.ansi;
      lines.push(JSON.stringify([Number((f.t_ms / 1000).toFixed(4)), "o", ansi]));
    }
    const blob = new Blob([`${lines.join("\n")}\n`], { type: "text/plain" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = `${m.scenario}-${m.theme}.cast`;
    document.body.append(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
    return;
  }

  const qs = new URLSearchParams({
    scenario: m.scenario,
    theme: m.theme,
    depth: m.depth,
    stability: m.layout === "fast" ? "fast" : "zero-flicker",
    cols: String(m.cols),
    rows: String(m.rows),
  });
  const link = document.createElement("a");
  link.href = `/api/export-cast?${qs}`;
  link.download = `${m.scenario}-${m.theme}.cast`;
  document.body.append(link);
  link.click();
  link.remove();
}

type StreamHostEvent =
  | { readonly _tag: "Resized"; readonly cols: number; readonly rows: number }
  | { readonly _tag: "WheelStep"; readonly delta: number };

const MountGhosttyStream = Mount.makeStream(
  "MountGhosttyStream",
  { args: { lane: Schema.Literals(["fast", "zero"]), theme: Schema.String } },
  (host: HTMLElement, args) =>
    Stream.callback<StreamHostEvent>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          let disposed = false;
          let vp: GhosttyViewport | null = null;
          void ensureGhosttyReady().then(() => {
            if (disposed) {
              return;
            }
            const pal = resolvePalette(args.theme);
            vp = new GhosttyViewport(host, {
              scrollback: 0,
              palette: pal,
              onStreamWheel: (deltaY) => {
                Queue.offerUnsafe(queue, {
                  _tag: "WheelStep",
                  delta: deltaY > 0 ? 1 : -1,
                });
              },
              onResize: (cols, rows) => {
                if (args.lane === "zero" || labRuntime.zeroTerm === null) {
                  Queue.offerUnsafe(queue, { _tag: "Resized", cols, rows });
                }
              },
            });
            if (args.lane === "fast") {
              labRuntime.fastTerm = vp;
            } else {
              labRuntime.zeroTerm = vp;
            }
            if (labRuntime.currentIdx >= 0) {
              labRuntime.paintFrame(labRuntime.currentIdx, true);
            }
            if (args.lane === "zero") {
              Queue.offerUnsafe(queue, { _tag: "Resized", cols: vp.cols, rows: vp.rows });
            }
          });
          return () => {
            disposed = true;
            if (args.lane === "fast" && labRuntime.fastTerm === vp) {
              labRuntime.fastTerm = null;
            }
            if (args.lane === "zero" && labRuntime.zeroTerm === vp) {
              labRuntime.zeroTerm = null;
            }
            vp?.dispose();
          };
        }),
        (cleanup) => Effect.sync(cleanup),
      ),
    ),
);

type PtyHostEvent = {
  readonly altScreen: boolean;
  readonly mouseTracking: boolean;
};

const MountGhosttyPty = Mount.makeStream(
  "MountGhosttyPty",
  { args: { runId: Schema.Number } },
  (host: HTMLElement) =>
    Stream.callback<PtyHostEvent>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          let disposed = false;
          let vp: GhosttyViewport | null = null;
          let ws: WebSocket | null = null;

          void ensureGhosttyReady().then(() => {
            if (disposed) {
              return;
            }
            const dims = fitGrid(host);
            const sendPty = (seq: string) => {
              if (ws?.readyState === WebSocket.OPEN) {
                ws.send(seq);
              }
            };
            vp = new GhosttyViewport(host, {
              scrollback: 500,
              palette: { bg: "#0d1117", fg: "#c9d1d9" },
              sendPty,
              onData: sendPty,
              onResize: (cols, rows) => sendPty(`\u0000resize:${cols},${rows}`),
            });
            labRuntime.ptyTerm = vp;

            const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
            ws = new WebSocket(
              `${proto}//${window.location.host}/ws/pty?cols=${dims.cols}&rows=${dims.rows}`,
            );
            ws.binaryType = "arraybuffer";
            labRuntime.ptyWs = ws;

            ws.onmessage = (ev) => {
              if (disposed || !vp) {
                return;
              }
              const raw: unknown = ev.data;
              const data = isArrayBufferValue(raw) ? new Uint8Array(raw) : String(raw);
              vp.writeRaw(data);
              Queue.offerUnsafe(queue, vp.ptyMode());
            };
            vp.focus();
          });

          return () => {
            disposed = true;
            ws?.close();
            if (labRuntime.ptyWs === ws) {
              labRuntime.ptyWs = null;
            }
            if (labRuntime.ptyTerm === vp) {
              labRuntime.ptyTerm = null;
            }
            vp?.dispose();
          };
        }),
        (cleanup) => Effect.sync(cleanup),
      ),
    ),
);

function compareStreamSubscription(m: WorkbenchModelType) {
  const key = [
    m.serverMode,
    m.scenario,
    m.cadence,
    m.durationS,
    m.theme,
    m.depth,
    m.loop ? "1" : "0",
    m.cols,
    m.rows,
    m.runId,
  ].join("|");

  return Subscription.make("compare-stream", key, () =>
    Stream.callback<WorkbenchMsgType>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          labRuntime.resetRun();
          labRuntime.applyPalette(resolvePalette(m.theme));

          if (m.serverMode === "static") {
            let cancelled = false;
            let timer: ReturnType<typeof setTimeout> | null = null;
            let pass = 1;

            void loadNishikiWasm().then((wasm) => {
              if (cancelled) {
                return;
              }
              const durationS = m.cadence === "firehose" ? 2.5 : Math.max(2, m.durationS);
              const frames = wasm.streamReplay({
                scenario: m.scenario,
                theme: m.theme,
                depth: m.depth,
                cadence: m.cadence,
                durationS,
                cols: m.cols,
                rows: m.rows,
              });
              if (frames.length === 0) {
                return;
              }

              let idx = 0;
              const emitNext = () => {
                if (cancelled) {
                  return;
                }
                if (labRuntime.paused) {
                  timer = setTimeout(emitNext, 200);
                  return;
                }
                const baseFrame = frames[idx];
                if (!baseFrame) {
                  if (m.loop) {
                    pass += 1;
                    idx = 0;
                    timer = setTimeout(emitNext, 900);
                  }
                  return;
                }
                const frame = pass === 1 ? baseFrame : { ...baseFrame, pass };
                const snap = labRuntime.ingestFrame(frame);
                if (snap) {
                  Queue.offerUnsafe(queue, M.HudUpdated({ hud: snapToModel(snap) }));
                }
                const nextFrame = frames[idx + 1];
                idx += 1;
                if (nextFrame) {
                  const delay = Math.max(12, Math.round(nextFrame.t_ms - baseFrame.t_ms));
                  timer = setTimeout(emitNext, delay);
                } else if (m.loop) {
                  pass += 1;
                  idx = 0;
                  timer = setTimeout(emitNext, 1200);
                }
              };
              emitNext();
            });

            return () => {
              cancelled = true;
              if (timer !== null) {
                clearTimeout(timer);
              }
              labRuntime.stopReplay();
            };
          }

          const qs = new URLSearchParams({
            scenario: m.scenario,
            cadence: m.cadence,
            durationS: m.cadence === "firehose" ? "0" : String(m.durationS),
            theme: m.theme,
            depth: m.depth,
            loop: m.loop ? "1" : "0",
            cols: String(m.cols),
            rows: String(m.rows),
          });
          const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
          const ws = new WebSocket(`${proto}//${window.location.host}/ws/compare?${qs}`);
          labRuntime.streamWs = ws;

          let pendingHud: HudModel | null = null;
          let raf: number | null = null;
          const flushHud = () => {
            raf = null;
            if (pendingHud) {
              Queue.offerUnsafe(queue, M.HudUpdated({ hud: pendingHud }));
              pendingHud = null;
            }
          };

          ws.onmessage = (ev) => {
            if (labRuntime.streamWs !== ws) {
              return;
            }
            const frame = decodeCompareFrame(String(ev.data));
            const snap = labRuntime.ingestFrame(frame);
            if (!snap) {
              return;
            }
            pendingHud = snapToModel(snap);
            if (frame.done || frame.new_flickers.length > 0 || frame.seq <= 2) {
              if (raf !== null) {
                cancelAnimationFrame(raf);
              }
              flushHud();
            } else if (raf === null) {
              raf = requestAnimationFrame(flushHud);
            }
          };

          return () => {
            if (raf !== null) {
              cancelAnimationFrame(raf);
            }
            labRuntime.stopReplay();
            if (labRuntime.streamWs === ws) {
              labRuntime.streamWs = null;
            }
            ws.close();
          };
        }),
        (cleanup) => Effect.sync(cleanup),
      ),
    ),
  );
}

let activeReplayDispatch: ((snap: HudSnapshot) => void) | null = null;

function isArrayBufferValue(value: unknown): value is ArrayBuffer {
  return Object.prototype.toString.call(value) === "[object ArrayBuffer]";
}

function hasClosest(
  target: EventTarget,
): target is EventTarget & { readonly closest: (selector: string) => Element | null } {
  return "closest" in target && typeof target.closest === "function";
}

function isEditableOrPtyTarget(target: EventTarget | null): boolean {
  if (typeof target !== "object" || target === null) {
    return false;
  }
  if (
    "tagName" in target &&
    (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT")
  ) {
    return true;
  }
  if (hasClosest(target)) {
    return Boolean(target.closest("#pty-host-shell, #sandbox-host-shell, #playground-host-shell"));
  }
  return false;
}

function makeGlobalKeyListener(dispatch: (msg: WorkbenchMsgType) => void) {
  return (ev: KeyboardEvent): void => {
    handleGlobalKey(dispatch, ev);
  };
}

function handleGlobalKey(dispatch: (msg: WorkbenchMsgType) => void, ev: KeyboardEvent): void {
  if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === "k") {
    ev.preventDefault();
    dispatch(M.OpenPalette());
    return;
  }
  if (isEditableOrPtyTarget(ev.target)) {
    return;
  }
  if (ev.key === " ") {
    ev.preventDefault();
    dispatch(M.TogglePause());
  } else if (ev.key === "ArrowLeft") {
    ev.preventDefault();
    dispatch(M.StepFrame({ delta: -1 }));
  } else if (ev.key === "ArrowRight") {
    ev.preventDefault();
    dispatch(M.StepFrame({ delta: 1 }));
  } else if (ev.key.toLowerCase() === "r" && !ev.metaKey && !ev.ctrlKey) {
    ev.preventDefault();
    dispatch(M.RestartStream());
  }
}

function globalKeysSubscription() {
  return Subscription.make(
    "global-keys",
    Stream.callback<WorkbenchMsgType>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          activeReplayDispatch = (snap: HudSnapshot) => {
            Queue.offerUnsafe(queue, M.HudUpdated({ hud: snapToModel(snap) }));
          };
          const onKey = makeGlobalKeyListener((msg) => {
            Queue.offerUnsafe(queue, msg);
          });
          window.addEventListener("keydown", onKey);
          return () => {
            activeReplayDispatch = null;
            window.removeEventListener("keydown", onKey);
          };
        }),
        (cleanup) => Effect.sync(cleanup),
      ),
    ),
  );
}

function buildCommands(m: WorkbenchModelType): Array<CommandItem<WorkbenchMsgType>> {
  const items: Array<CommandItem<WorkbenchMsgType>> = [
    {
      id: "act-pause",
      group: "Playback",
      label: m.paused ? "Resume stream" : "Pause stream (SIGSTOP)",
      shortcut: "Space",
      msg: M.TogglePause(),
    },
    {
      id: "act-restart",
      group: "Playback",
      label: "Restart current stream",
      shortcut: "R",
      msg: M.RestartStream(),
    },
    {
      id: "act-export",
      group: "Playback",
      label: "Export asciinema .cast recording",
      hint: `${m.scenario}.cast`,
      msg: M.ExportCast(),
    },
    {
      id: "act-uimode",
      group: "Interface",
      label: m.uiMode === "dark" ? "Switch chrome to light mode" : "Switch chrome to dark mode",
      msg: M.ToggleUiMode(),
    },
  ];

  items.push(
    {
      id: "act-tab-playground",
      group: "Views",
      label: "Switch to Playground & Scope Inspector",
      msg: M.SetTab({ tab: "playground" }),
    },
    {
      id: "act-tab-stream",
      group: "Views",
      label: "Switch to Ghostty Stream Lab",
      msg: M.SetTab({ tab: "stream" }),
    },
    {
      id: "act-tab-sandbox",
      group: "Views",
      label: "Switch to Browser Linux Sandbox (unkernel)",
      msg: M.SetTab({ tab: "sandbox" }),
    },
  );

  if (m.hasPty) {
    items.push({
      id: "act-tab-pty",
      group: "Views",
      label: `Switch to Live PTY (${m.ptyLabel})`,
      msg: M.SetTab({ tab: "pty" }),
    });
  }

  for (const s of m.scenarios) {
    items.push({
      id: `sc-${s.id}`,
      group: s.group === "corpus" ? "Corpus Scenarios" : "Micro Probes",
      label: s.label,
      hint: s.id,
      msg: M.SetScenario({ scenario: s.id }),
    });
  }

  for (const t of m.themes) {
    items.push({
      id: `th-${t}`,
      group: "Themes",
      label: t,
      msg: M.SetTheme({ theme: t }),
    });
  }

  for (const d of DEPTH_OPTIONS) {
    items.push({
      id: `dp-${d.value}`,
      group: "Color Depth",
      label: d.label,
      msg: M.SetDepth({ depth: d.value }),
    });
  }

  for (const fl of labRuntime.flickers.slice(0, 12)) {
    items.push({
      id: `fl-cmd-${fl.side}-${fl.chunk}-${fl.line}`,
      group: "Jump to Flicker Event",
      label: `L${fl.line} · "${fl.text}" (${fl.cells} cells, ${fl.side})`,
      hint: `chunk ${fl.chunk}`,
      msg: M.ScrubTo({ frameIdx: fl.frameIdx }),
    });
  }

  return items;
}

function renderFlickerBadge(
  h: Html.H<WorkbenchMsgType>,
  side: "fast" | "zero-flicker",
  count: number,
) {
  if (count > 0) {
    return FluidBadge(h, {
      text: `flicker ${count} ▾`,
      tone: "warn",
      dot: true,
      onPress: M.OpenFlickerDrawer({ side }),
      title: "Inspect recolor flicker events",
    });
  }
  return FluidBadge(h, {
    text: "flicker 0",
    tone: "good",
    dot: true,
    title: "Zero committed recolor flickers",
  });
}

function formatFooterStatus(model: WorkbenchModelType, pct: number): string {
  if (model.hud.frameCount === 0) {
    return "connecting...";
  }
  const prefix = model.paused ? "paused · " : "";
  const frame = `frame ${model.hud.frameIdx + 1}/${model.hud.frameCount}`;
  const chunks = `${model.hud.chunks}/${model.hud.totalChunks} ch`;
  const kib = `${(model.hud.bytes / 1024).toFixed(1)}/${(model.hud.totalBytes / 1024).toFixed(1)} KiB`;
  const secs = `${(model.hud.elapsedMs / 1000).toFixed(1)}s`;
  return `${prefix}pass ${model.hud.pass} · ${frame} · ${chunks} · ${kib} (${pct}%) · ${secs}`;
}

export const Workbench = Html.component({
  name: "NishikiGhosttyLab",
  props: ServerConfigSchema,
  model: WorkbenchModel,
  message: WorkbenchMsg,
}).make({
  init: ({ props }: { readonly props: ServerConfig }) => {
    const url = readUrlState();
    const validScenario = props.scenarios.some((s) => s.id === url.scenario)
      ? url.scenario
      : (props.scenarios[0]?.id ?? "polyglot-md");
    const validTheme = props.themes.includes(url.theme) ? url.theme : "github-dark";
    applyUiMode(url.uiMode);
    const pal = resolvePalette(validTheme);
    document.documentElement.style.setProperty("--term-bg", pal.bg);
    document.documentElement.style.setProperty("--term-fg", pal.fg);

    const defaultTab: TabKind = props.serverMode === "static" ? "playground" : "stream";
    let initialTab: TabKind = url.tab ?? defaultTab;
    if (initialTab === "pty" && !props.hasPty) {
      initialTab = defaultTab;
    }

    return {
      title: props.title,
      serverMode: props.serverMode,
      hasPty: props.hasPty,
      ptyLabel: props.ptyLabel,
      scenarios: props.scenarios,
      themes: props.themes,
      tab: initialTab,
      scenario: validScenario,
      theme: validTheme,
      depth: url.depth,
      cadence: url.cadence,
      durationS: url.durationS,
      loop: url.loop,
      layout: url.layout,
      uiMode: url.uiMode,
      paused: false,
      cols: 84,
      rows: 26,
      runId: 1,
      ptyRunId: 1,
      ptyAltScreen: false,
      ptyMouseTracking: false,
      sandboxBooted: false,
      sandboxBootId: 1,
      sandboxStatus: "Not booted (zero kernel bytes downloaded until you opt in)",
      sandboxReady: false,
      openSelect: null,
      paletteOpen: false,
      paletteQuery: "",
      flickerDrawerSide: null,
      hud: INITIAL_HUD,
    };
  },

  subscriptions: ({ model }) => [
    globalKeysSubscription(),
    model.tab === "stream" ? compareStreamSubscription(model) : false,
  ],

  update: ($, message) =>
    M.match(message, {
      SetTab: ({ tab }) => {
        syncUrl({ ...$.model, tab });
        return $.evolve({ tab, openSelect: null, paletteOpen: false });
      },
      SetScenario: ({ scenario }) => {
        syncUrl({ ...$.model, scenario });
        return $.evolve({
          scenario,
          paused: false,
          openSelect: null,
          paletteOpen: false,
          flickerDrawerSide: null,
          hud: INITIAL_HUD,
        });
      },
      SetTheme: ({ theme }) => {
        syncUrl({ ...$.model, theme });
        return $.evolve({
          theme,
          paused: false,
          openSelect: null,
          paletteOpen: false,
          hud: INITIAL_HUD,
        });
      },
      SetDepth: ({ depth }) => {
        syncUrl({ ...$.model, depth });
        return $.evolve({
          depth,
          paused: false,
          openSelect: null,
          paletteOpen: false,
          hud: INITIAL_HUD,
        });
      },
      SetCadence: ({ cadence }) => {
        syncUrl({ ...$.model, cadence });
        return $.evolve({
          cadence,
          paused: false,
          openSelect: null,
          paletteOpen: false,
          hud: INITIAL_HUD,
        });
      },
      SetDuration: ({ durationS }) => {
        syncUrl({ ...$.model, durationS });
        return $.evolve({
          durationS,
          paused: false,
          openSelect: null,
          paletteOpen: false,
          hud: INITIAL_HUD,
        });
      },
      SetLoop: ({ loop }) => {
        syncUrl({ ...$.model, loop });
        return $.evolve({ loop, paused: false, hud: INITIAL_HUD });
      },
      SetLayout: ({ layout }) => {
        syncUrl({ ...$.model, layout });
        return $.evolve({ layout, openSelect: null, paletteOpen: false });
      },
      ToggleUiMode: () => {
        const uiMode = $.model.uiMode === "dark" ? "light" : "dark";
        applyUiMode(uiMode);
        syncUrl({ ...$.model, uiMode });
        return $.evolve({ uiMode, paletteOpen: false });
      },
      RestartStream: () =>
        $.evolve({
          runId: (n) => n + 1,
          paused: false,
          paletteOpen: false,
          flickerDrawerSide: null,
          hud: INITIAL_HUD,
        }),
      TogglePause: () => {
        if ($.model.paused) {
          labRuntime.resume((snap) => activeReplayDispatch?.(snap));
          return $.evolve({ paused: false, paletteOpen: false });
        }
        labRuntime.pause();
        return $.evolve({ paused: true, paletteOpen: false });
      },
      ScrubTo: ({ frameIdx }) => {
        labRuntime.pause();
        const snap = labRuntime.paintFrame(frameIdx, true);
        return $.evolve({
          paused: true,
          paletteOpen: false,
          flickerDrawerSide: null,
          hud: snap ? snapToModel(snap) : $.model.hud,
        });
      },
      StepFrame: ({ delta }) => {
        if (labRuntime.frames.length === 0) {
          return $;
        }
        labRuntime.pause();
        const base =
          labRuntime.currentIdx < 0
            ? delta > 0
              ? 0
              : labRuntime.frames.length - 1
            : labRuntime.currentIdx;
        const snap = labRuntime.paintFrame(base + delta, true);
        return $.evolve({
          paused: true,
          hud: snap ? snapToModel(snap) : $.model.hud,
        });
      },
      HudUpdated: ({ hud }) => $.evolve({ hud }),
      ResizedStream: ({ cols, rows }) =>
        cols === $.model.cols && rows === $.model.rows
          ? $
          : $.evolve({ cols, rows, paused: false, hud: INITIAL_HUD }),
      SetOpenSelect: ({ key }) => $.evolve({ openSelect: key }),
      OpenPalette: () => $.evolve({ paletteOpen: true, paletteQuery: "", openSelect: null }),
      ClosePalette: () => $.evolve({ paletteOpen: false }),
      SetPaletteQuery: ({ query }) => $.evolve({ paletteQuery: query }),
      OpenFlickerDrawer: ({ side }) => $.evolve({ flickerDrawerSide: side }),
      CloseFlickerDrawer: () => $.evolve({ flickerDrawerSide: null }),
      RestartPty: () => $.evolve({ ptyRunId: (n) => n + 1 }),
      PtyModeUpdated: ({ altScreen, mouseTracking }) =>
        $.evolve({ ptyAltScreen: altScreen, ptyMouseTracking: mouseTracking }),
      BootSandbox: () =>
        $.evolve({
          sandboxBooted: true,
          sandboxStatus: "Loading pithings/unkernel Linux 7.x kernel…",
          sandboxReady: false,
        }),
      RestartSandbox: () =>
        $.evolve({
          sandboxBooted: true,
          sandboxBootId: (n) => n + 1,
          sandboxStatus: "Rebooting Linux 7.x sandbox…",
          sandboxReady: false,
        }),
      SandboxStatusUpdated: ({ status, ready }) =>
        $.evolve({ sandboxStatus: status, sandboxReady: ready }),
      RunSandboxCmd: ({ cmd }) => {
        sendSandboxCommand(cmd);
        return $;
      },
      ExportCast: () => {
        triggerCastDownload($.model);
        return $.evolve({ paletteOpen: false });
      },
    }),

  view: (h, model) => {
    const scenarioOptions: Array<SelectOption> = model.scenarios.map((s) => ({
      value: s.id,
      label: s.label,
      group: s.group === "corpus" ? "Long Corpus (Permissive)" : "Micro Probes",
    }));
    const themeOptions: Array<SelectOption> = model.themes.map((t) => ({ value: t, label: t }));
    const pct =
      model.hud.totalBytes > 0 ? Math.round((model.hud.bytes / model.hud.totalBytes) * 100) : 0;

    return h.div.class("flex h-dvh w-screen flex-col overflow-hidden bg-surface-1").children(
      // Top navigation chrome
      h.header
        .class(
          "flex flex-none items-center justify-between gap-2.5 border-b border-border bg-surface-2 px-3 py-1.5",
        )
        .children(
          h.div.class("flex flex-none items-center gap-2.5").children(
            h.div
              .class("flex items-center gap-2")
              .children(
                h.span
                  .class("inline-block h-2 w-2 rounded-full bg-[var(--fluid-accent)]")
                  .attr("aria-hidden", "true"),
                h.h1
                  .class("m-0 text-[13.5px] font-semibold tracking-tight whitespace-nowrap")
                  .children(model.title),
              ),
            FluidTabs(h, {
              key: "main-view-tabs",
              value: model.tab,
              label: "Workbench views",
              items: model.hasPty
                ? [
                    { value: "playground", label: "Playground" },
                    { value: "stream", label: "Stream Lab" },
                    { value: "sandbox", label: "Linux Sandbox" },
                    { value: "pty", label: "Live PTY" },
                  ]
                : [
                    { value: "playground", label: "Playground" },
                    { value: "stream", label: "Stream Lab" },
                    { value: "sandbox", label: "Linux Sandbox" },
                  ],
              onSelect: (value) => {
                const nextTab: TabKind =
                  value === "stream" || value === "sandbox" || value === "pty"
                    ? value
                    : "playground";
                return M.SetTab({ tab: nextTab });
              },
            }),
          ),
          h.div.class("flex min-w-0 items-center gap-2").children(
            h.div
              .class(
                "hidden sm:flex items-center gap-2 rounded-md border border-border bg-surface-1 px-2 py-0.5",
              )
              .attr("title", "Live p99 latency sparkline: Fast (coral) vs ZeroFlicker (mint)")
              .children(
                h.span
                  .class("font-mono text-[10px] text-muted-foreground select-none")
                  .children("p99"),
                h.canvas.class("block h-[18px] w-[92px]").onMount(SparklineMount({})),
              ),
            FluidButton(h, {
              label: "Command",
              variant: "secondary",
              shortcut: "⌘K",
              onPress: M.OpenPalette(),
            }),
            FluidButton(h, {
              label: ".cast",
              variant: "ghost",
              title: "Export asciinema v2 .cast recording",
              onPress: M.ExportCast(),
            }),
            FluidButton(h, {
              label: model.uiMode === "dark" ? "☀" : "☾",
              variant: "ghost",
              iconOnly: true,
              title: "Toggle light/dark UI chrome",
              onPress: M.ToggleUiMode(),
            }),
          ),
        ),

      // Main view body: Playground | Stream Lab | Linux Sandbox | Live PTY
      model.tab === "playground"
        ? h.section
            .id("playground-host-shell")
            .class("flex min-h-0 flex-1 flex-col overflow-hidden")
            .onMount(
              MountPlayground({ uiMode: model.uiMode }).pipe(
                Mount.map(() => M.SetOpenSelect({ key: null })),
              ),
            )
        : model.tab === "sandbox"
          ? h.section
              .id("sandbox-host-shell")
              .class("flex min-h-0 flex-1 flex-col overflow-hidden p-3")
              .children(
                model.sandboxBooted
                  ? h.div.class("term-card flex-1").children(
                      h.div
                        .class(
                          "flex flex-none flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2 px-3 py-1.5",
                        )
                        .children(
                          h.div.class("flex items-center gap-2").children(
                            h.span
                              .class("text-[12.5px] font-semibold")
                              .children("Browser Linux 7.x Sandbox · pithings/unkernel"),
                            FluidBadge(h, {
                              text: model.sandboxStatus,
                              tone: model.sandboxReady ? "good" : "neutral",
                              dot: true,
                            }),
                          ),
                          h.div.class("flex flex-wrap items-center gap-1.5").children(
                            FluidButton(h, {
                              label: "nishiki demo.rs",
                              variant: "ghost",
                              onPress: M.RunSandboxCmd({ cmd: "nishiki /work/demo.rs" }),
                            }),
                            FluidButton(h, {
                              label: "ANSI-16 reply.md",
                              variant: "ghost",
                              onPress: M.RunSandboxCmd({
                                cmd: "nishiki --theme tokyo-night --depth 16 /work/reply.md",
                              }),
                            }),
                            FluidButton(h, {
                              label: "Pipe + Detect",
                              variant: "ghost",
                              onPress: M.RunSandboxCmd({
                                cmd: "cat /work/demo.ts | nishiki --detect --theme catppuccin-mocha",
                              }),
                            }),
                            FluidButton(h, {
                              label: "Reboot",
                              variant: "secondary",
                              onPress: M.RestartSandbox(),
                            }),
                          ),
                        ),
                      h.div
                        .key(`sandbox-${model.sandboxBootId}`)
                        .class("term-host")
                        .onMount(
                          MountLinuxSandbox({ bootId: model.sandboxBootId }).pipe(
                            Mount.map(({ status, ready }) =>
                              M.SandboxStatusUpdated({ status, ready }),
                            ),
                          ),
                        ),
                    )
                  : h.div
                      .class(
                        "mx-auto my-auto flex max-w-xl flex-col gap-4 rounded-xl border border-border bg-surface-2 p-6",
                      )
                      .children(
                        h.div
                          .class("flex flex-col gap-1.5")
                          .children(
                            h.h2
                              .class("m-0 text-[16px] font-semibold tracking-tight")
                              .children("In-Browser Linux 7.x Sandbox (Opt-In)"),
                            h.p
                              .class("m-0 text-[12.5px] leading-5 text-muted-foreground")
                              .children(SANDBOX_INTRO),
                          ),
                        h.div
                          .class(
                            "rounded-lg border border-border bg-surface-1 px-3 py-2 font-mono text-[11px] text-muted-foreground",
                          )
                          .children(SANDBOX_NOTICE),
                        h.div.class("flex items-center gap-3").children(
                          FluidButton(h, {
                            label: "Boot Linux 7.x Sandbox",
                            variant: "primary",
                            onPress: M.BootSandbox(),
                          }),
                          h.a
                            .class("text-[12px] text-[var(--fluid-accent)] underline")
                            .attr("href", "https://github.com/pithings/unkernel")
                            .attr("target", "_blank")
                            .attr("rel", "noopener noreferrer")
                            .children("pithings/unkernel source (GPL-2.0)"),
                        ),
                      ),
              )
          : model.tab === "stream"
            ? h.section.class("flex min-h-0 flex-1 flex-col overflow-hidden").children(
                // Compact control ribbon
                h.div
                  .class(
                    "flex flex-none flex-wrap items-center gap-x-2.5 gap-y-1.5 border-b border-border bg-surface-1 px-3 py-1.5",
                  )
                  .attr("role", "toolbar")
                  .children(
                    FluidButton(h, {
                      label: "Restart",
                      variant: "primary",
                      shortcut: "R",
                      onPress: M.RestartStream(),
                    }),
                    FluidButton(h, {
                      label: model.paused ? "Resume" : "Pause",
                      variant: "secondary",
                      shortcut: "Space",
                      active: model.paused,
                      onPress: M.TogglePause(),
                    }),
                    FluidSwitch(h, {
                      key: "loop-switch",
                      label: "Loop",
                      checked: model.loop,
                      onToggle: (loop) => M.SetLoop({ loop }),
                    }),
                    FluidSelect(h, {
                      key: "sel-scenario",
                      label: "Scenario",
                      value: model.scenario,
                      open: model.openSelect === "scenario",
                      items: scenarioOptions,
                      widthClass: "max-w-[230px]",
                      onOpenChange: (open) => M.SetOpenSelect({ key: open ? "scenario" : null }),
                      onPick: (scenario) => M.SetScenario({ scenario }),
                    }),
                    FluidSelect(h, {
                      key: "sel-cadence",
                      label: "Cadence",
                      value: model.cadence,
                      open: model.openSelect === "cadence",
                      items: CADENCE_OPTIONS,
                      onOpenChange: (open) => M.SetOpenSelect({ key: open ? "cadence" : null }),
                      onPick: (v) =>
                        M.SetCadence({
                          cadence: v === "steady" || v === "firehose" ? v : "llm",
                        }),
                    }),
                    FluidSelect(h, {
                      key: "sel-duration",
                      label: "Duration",
                      value: String(model.durationS),
                      open: model.openSelect === "duration",
                      items: DURATION_OPTIONS,
                      onOpenChange: (open) => M.SetOpenSelect({ key: open ? "duration" : null }),
                      onPick: (v) => M.SetDuration({ durationS: Number(v) }),
                    }),
                    FluidSelect(h, {
                      key: "sel-theme",
                      label: "Theme",
                      value: model.theme,
                      open: model.openSelect === "theme",
                      items: themeOptions,
                      onOpenChange: (open) => M.SetOpenSelect({ key: open ? "theme" : null }),
                      onPick: (theme) => M.SetTheme({ theme }),
                    }),
                    FluidSelect(h, {
                      key: "sel-depth",
                      label: "Depth",
                      value: model.depth,
                      open: model.openSelect === "depth",
                      items: DEPTH_OPTIONS,
                      onOpenChange: (open) => M.SetOpenSelect({ key: open ? "depth" : null }),
                      onPick: (v) =>
                        M.SetDepth({ depth: v === "256" || v === "16" ? v : "truecolor" }),
                    }),
                    FluidSelect(h, {
                      key: "sel-layout",
                      label: "View",
                      value: model.layout,
                      open: model.openSelect === "layout",
                      items: LAYOUT_OPTIONS,
                      onOpenChange: (open) => M.SetOpenSelect({ key: open ? "layout" : null }),
                      onPick: (v) =>
                        M.SetLayout({ layout: v === "zero" || v === "fast" ? v : "split" }),
                    }),
                  ),

                // Side-by-side Ghostty terminal cards
                h.main
                  .class("lab-stage")
                  .attr("data-single", model.layout === "split" ? "false" : "true")
                  .children(
                    model.layout !== "zero"
                      ? h.section
                          .key("card-fast")
                          .class("term-card")
                          .children(
                            h.div.class(CARD_HEADER_CLS).children(
                              h.span
                                .class("text-[12px] font-semibold whitespace-nowrap")
                                .children("nishiki · Stability::Fast"),
                              h.div.class("flex flex-wrap items-center gap-1.5").children(
                                FluidBadge(h, { text: formatThroughput(model.hud.fastMibS) }),
                                FluidBadge(h, {
                                  text: `${Math.round(model.hud.fastChunksS).toLocaleString()} ch/s`,
                                }),
                                FluidBadge(h, { text: `p99 ${model.hud.fastP99Us} us` }),
                                renderFlickerBadge(h, "fast", model.hud.fastFlickers),
                                FluidBadge(h, {
                                  text: `${(model.hud.fastAnsiBytes / 1024).toFixed(1)} KiB`,
                                }),
                              ),
                            ),
                            h.div
                              .class("term-host")
                              .onMount(
                                MountGhosttyStream({ lane: "fast", theme: model.theme }).pipe(
                                  Mount.map((ev) =>
                                    ev._tag === "Resized"
                                      ? M.ResizedStream({ cols: ev.cols, rows: ev.rows })
                                      : M.StepFrame({ delta: ev.delta }),
                                  ),
                                ),
                              ),
                          )
                      : null,

                    model.layout !== "fast"
                      ? h.section
                          .key("card-zero")
                          .class("term-card")
                          .children(
                            h.div.class(CARD_HEADER_CLS).children(
                              h.span
                                .class("text-[12px] font-semibold whitespace-nowrap")
                                .children("nishiki · Stability::ZeroFlicker"),
                              h.div.class("flex flex-wrap items-center gap-1.5").children(
                                FluidBadge(h, { text: formatThroughput(model.hud.zeroMibS) }),
                                FluidBadge(h, {
                                  text: `${Math.round(model.hud.zeroChunksS).toLocaleString()} ch/s`,
                                }),
                                FluidBadge(h, { text: `p99 ${model.hud.zeroP99Us} us` }),
                                renderFlickerBadge(h, "zero-flicker", model.hud.zeroFlickers),
                                FluidBadge(h, {
                                  text: `${(model.hud.zeroAnsiBytes / 1024).toFixed(1)} KiB`,
                                }),
                              ),
                            ),
                            h.div
                              .class("term-host")
                              .onMount(
                                MountGhosttyStream({ lane: "zero", theme: model.theme }).pipe(
                                  Mount.map((ev) =>
                                    ev._tag === "Resized"
                                      ? M.ResizedStream({ cols: ev.cols, rows: ev.rows })
                                      : M.StepFrame({ delta: ev.delta }),
                                  ),
                                ),
                              ),
                          )
                      : null,
                  ),

                // Unified lockstep transport & scrubber footer
                h.footer
                  .class(
                    [
                      "flex flex-none items-center gap-2 border-t border-border",
                      "bg-surface-2 px-3 py-1.5 font-mono text-[11px]",
                      "tabular-nums text-muted-foreground",
                    ].join(" "),
                  )
                  .children(
                    FluidButton(h, {
                      label: "◀",
                      iconOnly: true,
                      variant: "secondary",
                      title: "Previous frame (Left arrow)",
                      onPress: M.StepFrame({ delta: -1 }),
                    }),
                    FluidButton(h, {
                      label: "▶",
                      iconOnly: true,
                      variant: "secondary",
                      title: "Next frame (Right arrow)",
                      onPress: M.StepFrame({ delta: 1 }),
                    }),
                    FluidScrubber(h, {
                      value: model.hud.frameIdx,
                      max: Math.max(0, model.hud.frameCount - 1),
                      onScrub: (frameIdx) => M.ScrubTo({ frameIdx }),
                    }),
                    h.span.class("whitespace-nowrap").children(formatFooterStatus(model, pct)),
                  ),
              )
            : // Live PTY tab (real rawr binary)
              h.section
                .id("pty-host-shell")
                .class("flex min-h-0 flex-1 flex-col overflow-hidden p-3")
                .children(
                  h.div.class("term-card flex-1").children(
                    h.div
                      .class(
                        "flex flex-none flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2 px-3 py-1.5",
                      )
                      .children(
                        h.div.class("flex items-center gap-2").children(
                          h.span
                            .class("text-[12.5px] font-semibold")
                            .children(`Live PTY · ${model.ptyLabel}`),
                          FluidBadge(h, {
                            text:
                              model.ptyAltScreen || model.ptyMouseTracking
                                ? model.ptyMouseTracking
                                  ? "alt-screen · SGR mouse · selection locked"
                                  : "alt-screen · selection locked"
                                : "normal screen · Cmd+C copies",
                            tone: model.ptyAltScreen || model.ptyMouseTracking ? "good" : "neutral",
                            dot: true,
                          }),
                        ),
                        h.div.class("flex items-center gap-2").children(
                          h.span
                            .class(
                              "hidden md:inline-flex items-center gap-1 text-[11px] text-muted-foreground",
                            )
                            .children(
                              KeyCap(h, "Ctrl+F"),
                              "search sessions ·",
                              KeyCap(h, "Shift"),
                              "drag selects",
                            ),
                          FluidButton(h, {
                            label: "Restart PTY",
                            variant: "secondary",
                            onPress: M.RestartPty(),
                          }),
                        ),
                      ),
                    h.div
                      .key(`pty-${model.ptyRunId}`)
                      .class("term-host")
                      .onMount(
                        MountGhosttyPty({ runId: model.ptyRunId }).pipe(
                          Mount.map(({ altScreen, mouseTracking }) =>
                            M.PtyModeUpdated({ altScreen, mouseTracking }),
                          ),
                        ),
                      ),
                  ),
                ),

      // Top-layer Command Palette (Cmd+K)
      CommandPalette(h, {
        open: model.paletteOpen,
        query: model.paletteQuery,
        items: buildCommands(model),
        onQuery: (query) => M.SetPaletteQuery({ query }),
        onClose: M.ClosePalette(),
        onPick: (msg) => msg,
      }),

      // Top-layer Flicker Inspector
      FlickerInspector(h, {
        openSide: model.flickerDrawerSide,
        events: labRuntime.flickers,
        onClose: M.CloseFlickerDrawer(),
        onJumpFrame: (frameIdx) => M.ScrubTo({ frameIdx }),
      }),
    );
  },
});
