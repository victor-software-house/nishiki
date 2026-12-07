import { Mount, Subscription } from "@effect/ui";
import { Html } from "@effect/ui/html";
import { Dialog as KitDialog } from "@effect/ui-kit";
import { Effect, Queue, Schema, Stream } from "effect";
import type {
  DeadlineMode,
  FrameCap,
  Sparks,
  TabKind,
  WorkbenchModelType,
  WorkbenchMsgType,
  WorkbenchProps,
} from "@/app/model";
import { WorkbenchModel, WorkbenchMsg, WorkbenchPropsSchema } from "@/app/model";
import type { CommandItem } from "@/components/command-palette";
import { CommandPalette } from "@/components/command-palette";
import { FlickerInspector } from "@/components/flicker-inspector";
import { SparklineMount } from "@/components/sparkline";
import type { SelectOption } from "@/components/ui";
import { FluidBadge, FluidButton, FluidSelect, FluidSwitch, KeyCap } from "@/components/ui";
import { readUrlState, writeUrlState } from "@/lib/url-state";
import { MountPlayground } from "@/playground/playground-mount";
import { MountLinuxSandbox, sendSandboxCommand } from "@/sandbox/sandbox-mount";
import { boot } from "@/stage/boot";
import { MountCopyInstall } from "@/stage/install";
import { FOCUS_MARGIN_PX, MountPageScroll, PAGE_SCROLL_EVENT } from "@/stage/page-scroll";
import { stageLook } from "@/stage/look";
import { backdrop, MountBackdrop, MountSceneCaption, PLAIN_BACKDROP, SCENES } from "@/stage/scenes";
import { setSparksOn, SparkShower } from "@/stage/sparks";
import { MountLaneMetrics, MountPlaybarScrubber, MountStreamMeter } from "@/stream/hud-mount";
import { labRuntime } from "@/stream/store";
import type { CellStyle } from "@/terminal/ghostty-viewport";
import { ensureGhosttyReady, GhosttyViewport, resolvePalette } from "@/terminal/ghostty-viewport";
import { getNishikiWasmSync, loadNishikiWasm, preloadSandboxModule } from "@/wasm/nishiki-wasm";

const M = WorkbenchMsg;

const GITHUB_URL = "https://github.com/victor-software-house/nishiki";
const DOCS_URL = "https://docs.rs/nishiki";

/** The stream window's row height, the hero page's airy rows. */
const STREAM_ROW_PX = 26;

/** The fewest and the most rows the stream window shows. */
const STREAM_ROWS = { min: 8, max: 60 } as const;

/** The stream font follows the window width, as on the hero page: 12 px to 14.5 px. */
function streamCell(): CellStyle {
  const fontSize = Math.min(14.5, Math.max(12, window.innerWidth * 0.0126));
  return { fontSize, lineHeight: STREAM_ROW_PX / fontSize };
}

/**
 * The view height that lets the stream window fill the screen once the page scrolls down to it.
 *
 * At rest the heading sits above the window, so the window runs past the bottom of the screen.
 * The transport bar sticks to the bottom of the screen, and `hiddenRows` keeps the writing row above it.
 * The transport bar sits inside a single window, or under the stage when two windows compare.
 */
function streamHeight(host: HTMLElement, rowHeight: number): number {
  const page = host.closest<HTMLElement>(".page");
  const top =
    host.getBoundingClientRect().top - (host.closest(".win")?.getBoundingClientRect().top ?? 0);
  const style = getComputedStyle(host);
  const padding = Number.parseFloat(style.paddingTop) + Number.parseFloat(style.paddingBottom);
  const win = host.closest<HTMLElement>(".win");
  const foot = win?.querySelector<HTMLElement>(".foot");
  const shared = page?.querySelector<HTMLElement>(".transport");
  const transport = foot
    ? foot.offsetHeight + (win ? win.offsetHeight - win.clientHeight : 0)
    : shared
      ? shared.offsetHeight + Number.parseFloat(getComputedStyle(shared).marginTop)
      : 0;
  const free =
    (page?.clientHeight ?? window.innerHeight) - top - padding - transport - 2 * FOCUS_MARGIN_PX;
  return Math.max(STREAM_ROWS.min * rowHeight, Math.min(STREAM_ROWS.max * rowHeight, free));
}

/** Empty rows kept below the writing row in the stream window. */
const STREAM_SPARE_ROWS = 3;

/** How much of the stream view lies below the transport bar or the bottom of the screen, in CSS pixels. */
function hiddenHeight(host: HTMLElement): number {
  const page = host.closest<HTMLElement>(".page");
  const bar =
    host.closest(".win")?.querySelector<HTMLElement>(".foot") ??
    page?.querySelector<HTMLElement>(".transport");
  const limit =
    (page?.getBoundingClientRect().bottom ?? window.innerHeight) - (bar?.offsetHeight ?? 0);
  const style = getComputedStyle(host);
  const viewBottom = host.getBoundingClientRect().bottom - Number.parseFloat(style.paddingBottom);
  return Math.max(0, viewBottom - limit);
}

const TABS: ReadonlyArray<{ readonly value: TabKind; readonly label: string }> = [
  { value: "stream", label: "Stream" },
  { value: "playground", label: "Playground" },
  { value: "sandbox", label: "Sandbox" },
];

const SANDBOX_INTRO = [
  "Boots a Linux 7.x kernel on WebAssembly using pithings/unkernel",
  "inside ghostty-web with zero backend server.",
  "Sample files live under /work with a nishiki command backed by nishiki.wasm.",
].join(" ");

const SANDBOX_NOTICE = [
  "Module preloads on idle (~10 MB Linux 7.x WASM kernel, GPL-2.0 source at github.com/pithings/unkernel).",
  "Requires WebAssembly JSPI (Chrome/Edge 137+, Firefox 153+, Safari 27+).",
].join(" ");

const TPS_PRESETS: ReadonlyArray<{
  readonly value: number;
  readonly label: string;
  readonly short: string;
}> = [
  { value: 60, label: "60 tok/s · reading", short: "60" },
  { value: 150, label: "150 tok/s · chat", short: "150" },
  { value: 400, label: "400 tok/s · fast", short: "400" },
  { value: 2000, label: "2,000 tok/s · firehose", short: "2k" },
  { value: 10_000, label: "10,000 tok/s · flood", short: "10k" },
];

function parseCustomTps(raw: string): number | null {
  const n = Number(raw.trim());
  if (!Number.isFinite(n) || n < 10 || n > 50_000) {
    return null;
  }
  return Math.round(n);
}

type DepthValue = "truecolor" | "256" | "16";

const DEPTH_OPTIONS: ReadonlyArray<{ readonly value: DepthValue; readonly label: string }> = [
  { value: "truecolor", label: "TrueColor" },
  { value: "256", label: "ANSI 256" },
  { value: "16", label: "ANSI 16" },
];

type LayoutValue = "split" | "zero" | "fast";

const LAYOUT_OPTIONS: ReadonlyArray<{ readonly value: LayoutValue; readonly label: string }> = [
  { value: "zero", label: "ZeroFlicker" },
  { value: "split", label: "Compare" },
  { value: "fast", label: "Fast" },
];

const SPARK_OPTIONS: ReadonlyArray<{ readonly value: Sparks; readonly label: string }> = [
  { value: "fire", label: "Fire" },
  { value: "off", label: "Off" },
];

const FRAME_CAP_OPTIONS: ReadonlyArray<{ readonly value: FrameCap; readonly label: string }> = [
  { value: "raf", label: "Display (rAF)" },
  { value: "uncapped", label: "Uncapped" },
];

const DEADLINE_OPTIONS: ReadonlyArray<{ readonly value: DeadlineMode; readonly label: string }> = [
  { value: "wait", label: "Hold until highlighted" },
  { value: "raw-delta", label: "Best-effort (raw delta first)" },
];

const BUDGET_OPTIONS: ReadonlyArray<{ readonly value: number; readonly label: string }> = [
  { value: 0, label: "Unlimited" },
  { value: 2000, label: "2 ms / frame" },
  { value: 400, label: "400 µs / frame" },
  { value: 100, label: "100 µs / frame" },
  { value: 25, label: "25 µs / frame" },
];

const SIM_LAG_OPTIONS: ReadonlyArray<{ readonly value: number; readonly label: string }> = [
  { value: 0, label: "Off (real nishiki)" },
  { value: 500, label: "+500 µs / line" },
  { value: 2000, label: "+2 ms / line" },
  { value: 6000, label: "+6 ms / line" },
];

function syncUrl(m: WorkbenchModelType): void {
  writeUrlState({
    tab: m.tab,
    scenario: m.scenario,
    theme: m.theme,
    depth: m.depth,
    tps: m.tps,
    loop: m.loop,
    layout: m.layout,
    frameCap: m.frameCap,
    deadlineMode: m.deadlineMode,
    budgetUs: m.budgetUs,
    simLagUs: m.simLagUs,
    backdrop: m.backdrop,
    sparks: m.sparks,
  });
}

function triggerCastDownload(m: WorkbenchModelType): void {
  const run = async () => {
    const wasm = getNishikiWasmSync() ?? (await loadNishikiWasm());
    const frames = wasm.streamReplay({
      scenario: m.scenario,
      theme: m.theme,
      depth: m.depth,
      tps: m.tps,
      cols: m.cols,
      rows: m.rows,
    });
    const header = JSON.stringify({
      version: 2,
      width: m.cols,
      height: m.rows,
      title: `nishiki · ${m.scenario} (${m.theme})`,
    });
    const useFast = m.layout === "fast";
    const lines = [header];
    for (const f of frames) {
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
  };
  void run().catch((error_: unknown) => {
    reportError(error_);
  });
}

type StreamHostEvent = { readonly _tag: "Resized"; readonly cols: number; readonly rows: number };

const MountGhosttyStream = Mount.makeStream(
  "MountGhosttyStream",
  { args: { lane: Schema.Literals(["fast", "zero"]), theme: Schema.String } },
  (host: HTMLElement, args) =>
    Stream.callback<StreamHostEvent>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          let disposed = false;
          let vp: GhosttyViewport | null = null;
          let shower: SparkShower | null = null;
          let unlook: (() => void) | null = null;
          let unreveal: (() => void) | null = null;
          let heroWatch: ResizeObserver | null = null;
          void ensureGhosttyReady().then(() => {
            if (disposed) {
              return;
            }
            const pal = resolvePalette(args.theme);
            const term = new GhosttyViewport(host, {
              scrollback: 5000,
              palette: pal,
              cell: streamCell,
              spareRows: STREAM_SPARE_ROWS,
              glide: true,
              fitHeight: (rowHeight) => streamHeight(host, rowHeight),
              colours: stageLook,
              onResize: (cols, rows) => {
                if (args.lane === "zero" || labRuntime.zeroTerm === null) {
                  Queue.offerUnsafe(queue, { _tag: "Resized", cols, rows });
                }
              },
            });
            vp = term;
            const hero = host.closest(".page")?.querySelector(".hero");
            if (hero) {
              heroWatch = new ResizeObserver(() => {
                if (!disposed) {
                  term.refit();
                }
              });
              heroWatch.observe(hero);
            }
            void document.fonts.ready.then(() => {
              if (!disposed) {
                term.refit();
              }
            });
            term.setCursorColour(stageLook.accent);
            shower = new SparkShower(
              host,
              () => host.closest(".win"),
              {
                caret: () => term.caret(),
                writing: () => labRuntime.writing(),
                seeks: () => labRuntime.seekCount(),
              },
              () => boot.sparks,
            );
            shower.setAccent(stageLook.accent);
            const page = host.closest<HTMLElement>(".page");
            const reveal = () => {
              term.setBottomInset(hiddenHeight(host));
            };
            reveal();
            page?.addEventListener(PAGE_SCROLL_EVENT, reveal);
            const resized = new ResizeObserver(reveal);
            resized.observe(host);
            const history = host.querySelector<HTMLElement>(".nk-vt-scroll");
            const release = () => {
              history?.blur();
            };
            const releaseOnEscape = (ev: KeyboardEvent) => {
              if (ev.key === "Escape") {
                release();
              }
            };
            history?.addEventListener("pointerleave", release);
            history?.addEventListener("keydown", releaseOnEscape);
            unreveal = () => {
              page?.removeEventListener(PAGE_SCROLL_EVENT, reveal);
              resized.disconnect();
              history?.removeEventListener("pointerleave", release);
              history?.removeEventListener("keydown", releaseOnEscape);
            };
            unlook = stageLook.subscribe(() => {
              term.setCursorColour(stageLook.accent);
              shower?.setAccent(stageLook.accent);
            });
            if (args.lane === "fast") {
              labRuntime.fastTerm = vp;
            } else {
              labRuntime.zeroTerm = vp;
            }
            if (labRuntime.ready) {
              labRuntime.repaintCurrent();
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
            unlook?.();
            unreveal?.();
            heroWatch?.disconnect();
            shower?.dispose();
            vp?.dispose();
          };
        }),
        (cleanup) => Effect.sync(cleanup),
      ),
    ),
);

function streamSessionKey(m: WorkbenchModelType): string {
  return [m.scenario, m.tps, m.theme, m.depth, m.cols, m.rows].join("|");
}

function liveStreamSubscription(m: WorkbenchModelType) {
  const key = streamSessionKey(m);

  return Subscription.make("live-stream", key, () =>
    Stream.callback<WorkbenchMsgType>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          let cancelled = false;
          const gen = labRuntime.beginGeneration();
          labRuntime.applyPalette(resolvePalette(m.theme));
          labRuntime.attachEndedCallback(() => {
            if (!cancelled && labRuntime.generation === gen) {
              Queue.offerUnsafe(queue, M.PlaybackEnded());
            }
          });

          void labRuntime
            .openSession(
              gen,
              {
                scenario: m.scenario,
                theme: m.theme,
                depth: m.depth,
                tps: m.tps,
                cols: m.cols,
                rows: m.rows,
              },
              {
                loop: m.loop,
                frameCap: m.frameCap,
                deadlineMode: m.deadlineMode,
                budgetUs: m.budgetUs,
                simLagUs: m.simLagUs,
              },
              m.tab === "stream",
            )
            .catch((error_: unknown) => {
              if (!cancelled && labRuntime.generation === gen) {
                const message = error_ instanceof Error ? error_.message : String(error_);
                labRuntime.setError(message);
              }
            });

          return () => {
            cancelled = true;
            if (labRuntime.generation === gen) {
              labRuntime.stopLoop();
            }
          };
        }),
        (cleanup) => Effect.sync(cleanup),
      ),
    ),
  );
}

function hasClosest(
  target: EventTarget,
): target is EventTarget & { readonly closest: (selector: string) => Element | null } {
  return "closest" in target && typeof target.closest === "function";
}

function isEditableOrTerminalTarget(target: EventTarget | null): boolean {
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
    return Boolean(target.closest("#sandbox-host-shell, #playground-host-shell"));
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
  if (isEditableOrTerminalTarget(ev.target)) {
    return;
  }
  if (ev.key === " ") {
    ev.preventDefault();
    dispatch(M.TogglePause());
  } else if (ev.key === "ArrowLeft") {
    ev.preventDefault();
    dispatch(M.StepMs({ deltaMs: -150 }));
  } else if (ev.key === "ArrowRight") {
    ev.preventDefault();
    dispatch(M.StepMs({ deltaMs: 150 }));
  } else if (ev.metaKey || ev.ctrlKey || ev.altKey) {
    return;
  } else if (ev.key.toLowerCase() === "r") {
    ev.preventDefault();
    dispatch(M.RestartStream());
  } else if (ev.key.toLowerCase() === "b") {
    dispatch(M.SetBackdrop({ backdrop: backdrop.index + (ev.shiftKey ? -1 : 1) }));
  } else if (ev.key.toLowerCase() === "o") {
    dispatch(M.ToggleOptions());
  }
}

function globalKeysSubscription() {
  return Subscription.make(
    "global-keys",
    Stream.callback<WorkbenchMsgType>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          const onKey = makeGlobalKeyListener((msg) => {
            Queue.offerUnsafe(queue, msg);
          });
          window.addEventListener("keydown", onKey);
          return () => {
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
      label: m.paused ? "Play stream" : "Pause stream",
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
      id: "act-tune",
      group: "Playback",
      label: "Open stream tuning and pacing controls",
      msg: M.ToggleTune(),
    },
    {
      id: "act-fps",
      group: "Frame Pacing",
      label:
        m.frameCap === "raf"
          ? "Uncap frame rate (as fast as machine allows)"
          : "Limit frame rate to display refresh (rAF)",
      msg: M.SetFrameCap({ frameCap: m.frameCap === "raf" ? "uncapped" : "raf" }),
    },
    {
      id: "act-deadline",
      group: "Highlight Mode",
      label:
        m.deadlineMode === "wait"
          ? "Switch highlight mode to Best-effort (raw delta first)"
          : "Switch highlight mode to Hold until highlighted",
      msg: M.SetDeadlineMode({
        deadlineMode: m.deadlineMode === "wait" ? "raw-delta" : "wait",
      }),
    },
    {
      id: "act-export",
      group: "Playback",
      label: "Export asciinema .cast recording",
      hint: `${m.scenario}.cast`,
      msg: M.ExportCast(),
    },
    {
      id: "act-options",
      group: "Interface",
      label: m.optionsOpen ? "Hide the options" : "Show the options",
      shortcut: "O",
      msg: M.ToggleOptions(),
    },
    {
      id: "act-backdrop",
      group: "Interface",
      label: "Next photograph",
      shortcut: "B",
      msg: M.SetBackdrop({ backdrop: m.backdrop + 1 }),
    },
    {
      id: "act-sparks",
      group: "Interface",
      label: m.sparks === "fire" ? "Turn the sparks off" : "Turn the sparks on",
      msg: M.SetSparks({ sparks: m.sparks === "fire" ? "off" : "fire" }),
    },
    {
      id: "act-tab-stream",
      group: "Views",
      label: "Stream",
      msg: M.SetTab({ tab: "stream" }),
    },
    {
      id: "act-tab-playground",
      group: "Views",
      label: "Playground & Scope Inspector",
      msg: M.SetTab({ tab: "playground" }),
    },
    {
      id: "act-tab-sandbox",
      group: "Views",
      label: "Linux 7.x Sandbox",
      msg: M.SetTab({ tab: "sandbox" }),
    },
  ];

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

  for (const p of TPS_PRESETS) {
    items.push({
      id: `tps-${p.value}`,
      group: "Stream Speed (tok/s)",
      label: p.label,
      msg: M.SetTps({ tps: p.value }),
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
      msg: M.SeekMs({ targetMs: fl.targetMs }),
    });
  }

  return items;
}

function renderPillGroup<T extends string | number>(
  h: Html.H<WorkbenchMsgType>,
  label: string,
  options: ReadonlyArray<{ readonly value: T; readonly label: string }>,
  current: T,
  onPick: (value: T) => WorkbenchMsgType,
) {
  return h.div.class("flex flex-col gap-1.5").children(
    h.span
      .class("text-[11px] font-semibold uppercase tracking-wider text-muted-foreground")
      .children(label),
    h.div.class("flex flex-wrap gap-1.5").children(
      ...options.map((opt) =>
        FluidButton(h, {
          label: opt.label,
          variant: opt.value === current ? "primary" : "secondary",
          onPress: onPick(opt.value),
        }),
      ),
    ),
  );
}

function TuneDialog(h: Html.H<WorkbenchMsgType>, model: WorkbenchModelType) {
  return KitDialog(h, {
    key: "tune-dialog",
    props: { open: model.tuneOpen, modal: true },
    onEmit: {
      RequestedOpen: () => undefined,
      RequestedClose: () => M.CloseTune(),
      Settled: () => undefined,
    },
    view: (dialog) =>
      h.div.class("contents").children(
        dialog.portal(h.div.class("ff-dialog-portal"))?.children(
          dialog.backdrop(h.div.class("ff-dialog-backdrop")),
          dialog.viewport(h.div.class("ff-dialog-viewport")).children(
            dialog.popup(h.div.class("ff-dialog-popup")).children(
              h.div
                .class(
                  "flex items-center justify-between gap-2 border-b border-border bg-surface-2 px-4 py-2.5",
                )
                .children(
                  dialog
                    .title(h.h2.class("m-0 text-[13.5px] font-semibold"))
                    .children("Stream Pacing & Display"),
                  dialog
                    .close(
                      h.button.class("ff-btn").attrs({ type: "button", "data-variant": "ghost" }),
                    )
                    .children("Close", KeyCap(h, "Esc")),
                ),
              h.div.class("flex max-h-[70vh] flex-col gap-4 overflow-y-auto p-4").children(
                h.div.class("flex items-center justify-between").children(
                  h.span
                    .class("text-[12.5px] font-medium text-foreground")
                    .children("Loop playback"),
                  FluidSwitch(h, {
                    key: "tune-loop-switch",
                    label: model.loop ? "On" : "Off",
                    checked: model.loop,
                    onToggle: (loop) => M.SetLoop({ loop }),
                  }),
                ),
                h.div.class("flex flex-col gap-1.5").children(
                  h.span
                    .class(
                      "text-[11px] font-semibold uppercase tracking-wider text-muted-foreground",
                    )
                    .children("Speed (tokens / sec)"),
                  h.div.class("flex flex-wrap items-center gap-1.5").children(
                    ...TPS_PRESETS.map((opt) =>
                      FluidButton(h, {
                        label: opt.short,
                        variant: opt.value === model.tps ? "primary" : "secondary",
                        onPress: M.SetTps({ tps: opt.value }),
                      }),
                    ),
                    h.div
                      .class(
                        "inline-flex items-center gap-1 rounded-md border border-border bg-surface-1 px-2 h-[31px]",
                      )
                      .children(
                        h.input
                          .class(
                            "w-[72px] bg-transparent font-mono text-[12px] text-foreground tabular-nums outline-none",
                          )
                          .value(String(model.tps))
                          .attrs({
                            type: "number",
                            min: "10",
                            max: "50000",
                            step: "10",
                            "aria-label": "Custom speed in tokens per second",
                          })
                          .on("change", ({ value }) => {
                            const parsed = parseCustomTps(value);
                            return parsed !== null ? M.SetTps({ tps: parsed }) : undefined;
                          }),
                        h.span
                          .class("font-mono text-[11px] text-muted-foreground")
                          .children("tok/s"),
                      ),
                  ),
                ),
                renderPillGroup(h, "Frame rate", FRAME_CAP_OPTIONS, model.frameCap, (frameCap) =>
                  M.SetFrameCap({ frameCap }),
                ),
                renderPillGroup(
                  h,
                  "Highlight mode",
                  DEADLINE_OPTIONS,
                  model.deadlineMode,
                  (deadlineMode) => M.SetDeadlineMode({ deadlineMode }),
                ),
                renderPillGroup(
                  h,
                  "Per-frame highlight budget",
                  BUDGET_OPTIONS,
                  model.budgetUs,
                  (budgetUs) => M.SetBudgetUs({ budgetUs }),
                ),
                renderPillGroup(
                  h,
                  "Simulated highlight lag (stress test)",
                  SIM_LAG_OPTIONS,
                  model.simLagUs,
                  (simLagUs) => M.SetSimLagUs({ simLagUs }),
                ),
                renderPillGroup(h, "Color depth", DEPTH_OPTIONS, model.depth, (depth) =>
                  M.SetDepth({ depth }),
                ),
                renderPillGroup(h, "Pane layout", LAYOUT_OPTIONS, model.layout, (layout) =>
                  M.SetLayout({ layout }),
                ),
              ),
            ),
          ),
        ),
      ),
  });
}

function countActiveTuningOverrides(m: WorkbenchModelType): number {
  const overrides = [
    m.frameCap !== "raf",
    m.budgetUs > 0,
    m.simLagUs > 0,
    m.depth !== "truecolor",
    m.layout !== "split",
  ];
  return overrides.filter(Boolean).length;
}

type H = Html.H<WorkbenchMsgType>;

/** The style attribute that sets a `.rv` element's reveal delay. */
function revealDelay(ms: number): string {
  return `--d: ${ms}`;
}

function Segmented<T extends string | number>(
  h: H,
  label: string,
  options: ReadonlyArray<{ readonly value: T; readonly label: string }>,
  current: T,
  onPick: (value: T) => WorkbenchMsgType,
) {
  return h.div.class("grp").children(
    h.span.class("lab").children(label),
    h.div
      .class("seg")
      .attr("role", "group")
      .attr("aria-label", label)
      .children(
        ...options.map((opt) =>
          h.button
            .key(String(opt.value))
            .attrs({ type: "button", "aria-pressed": opt.value === current ? "true" : "false" })
            .on("click", () => onPick(opt.value))
            .children(opt.label),
        ),
      ),
  );
}

function StageHeader(h: H, model: WorkbenchModelType) {
  return h.header
    .class("top rv")
    .attr("style", revealDelay(0))
    .children(
      h.a
        .class("mark")
        .attrs({ href: GITHUB_URL, target: "_blank", rel: "noopener noreferrer" })
        .children(model.title, h.i.children("錦")),
      h.nav.class("nav").children(
        h.div
          .class("tabs")
          .attr("role", "tablist")
          .attr("aria-label", "Views")
          .children(
            ...TABS.map((t) =>
              h.button
                .key(t.value)
                .attrs({
                  type: "button",
                  role: "tab",
                  "aria-selected": model.tab === t.value ? "true" : "false",
                })
                .on("click", () => M.SetTab({ tab: t.value }))
                .children(t.label),
            ),
          ),
        h.a
          .class("link")
          .attrs({ href: DOCS_URL, target: "_blank", rel: "noopener noreferrer" })
          .children("Docs"),
        h.a
          .class("link keep")
          .attrs({ href: GITHUB_URL, target: "_blank", rel: "noopener noreferrer" })
          .children("GitHub", h.sup.children("↗")),
        h.button
          .class("round")
          .attrs({
            type: "button",
            title: "Commands (⌘K)",
            "aria-label": "Open the command palette",
          })
          .on("click", () => M.OpenPalette())
          .children(h.span.class("ic ic-command").attr("aria-hidden", "true")),
        h.button
          .class("round")
          .attrs({
            type: "button",
            title: "Change the photograph (B)",
            "aria-label": "Change the photograph",
          })
          .on("click", () => M.SetBackdrop({ backdrop: model.backdrop + 1 }))
          .children(h.span.class("ic ic-photo").attr("aria-hidden", "true")),
      ),
    );
}

function Hero(h: H) {
  return h.section.class("hero").children(
    h.h1.children(
      h.span
        .class("ln1")
        .children(h.span.children("Perfect"), " ", h.span.class("hl").children("highlighting")),
      " ",
      h.span
        .class("ln2")
        .children(
          h.span.children("at"),
          " ",
          h.span.class("w").children("lightning"),
          " ",
          h.span.children("speed"),
          h.span.class("stop").children("."),
        ),
    ),
    h.p
      .class("lede rv")
      .attr("style", revealDelay(320))
      .children(
        "A syntax highlighter in Rust, written from scratch. Colours that match Shiki, built to keep up with streaming code.",
      ),
    h.div
      .class("row rv")
      .attr("style", revealDelay(400))
      .children(
        h.div
          .class("install glass")
          .children(
            h.b.children("$"),
            h.span.children("cargo add nishiki"),
            h.button
              .class("copy")
              .attr("type", "button")
              .onMount(MountCopyInstall({}))
              .children("Copy"),
          ),
        h.a
          .class("more")
          .attrs({ href: DOCS_URL, target: "_blank", rel: "noopener noreferrer" })
          .children("Read the docs ", h.u.children("→")),
      ),
  );
}

function scenarioOptions(model: WorkbenchModelType): Array<SelectOption> {
  return model.scenarios.map((s) => ({
    value: s.id,
    label: s.label,
    group: s.group === "corpus" ? "Corpus" : "Probes",
  }));
}

function Transport(h: H, model: WorkbenchModelType) {
  const preset = TPS_PRESETS.find((p) => p.value === model.tps);
  const nextPreset =
    TPS_PRESETS[(TPS_PRESETS.findIndex((p) => p.value === model.tps) + 1) % TPS_PRESETS.length];
  return h.div.class("foot").children(
    h.button
      .class("play")
      .attrs({
        type: "button",
        "aria-label": model.paused ? "Play (Space)" : "Pause (Space)",
        title: model.paused ? "Play (Space)" : "Pause (Space)",
      })
      .on("click", () => M.TogglePause())
      .children(
        h.span.class(model.paused ? "ic ic-play" : "ic ic-pause").attr("aria-hidden", "true"),
      ),
    h.button
      .class("play")
      .attrs({ type: "button", "aria-label": "Restart (R)", title: "Restart (R)" })
      .on("click", () => M.RestartStream())
      .children(h.span.class("ic ic-restart").attr("aria-hidden", "true")),
    h.div.class("track").onMount(MountPlaybarScrubber({})),
    h.div.class("sep").attr("aria-hidden", "true"),
    h.button
      .class("speed")
      .attrs({ type: "button", title: "Change the speed" })
      .on("click", () => M.SetTps({ tps: nextPreset?.value ?? 150 }))
      .children(
        `${model.tps.toLocaleString("en-US")} tok/s`,
        h.span.children(preset ? ` · ${preset.label.split(" · ")[1] ?? ""}` : " · custom"),
      ),
  );
}

function LaneWindow(
  h: H,
  model: WorkbenchModelType,
  lane: "fast" | "zero",
  withTransport: boolean,
) {
  return h.section
    .key(`win-${lane}`)
    .class("win glass rv")
    .attr("style", revealDelay(460))
    .children(
      h.div.class("strip").children(
        h.div.class("dots").attr("aria-hidden", "true").children(h.i, h.i, h.i),
        h.div.class("path").children(
          FluidSelect(h, {
            key: `sel-scenario-${lane}`,
            label: "Scenario",
            hideLabel: true,
            value: model.scenario,
            open: model.openSelect === `scenario-${lane}`,
            items: scenarioOptions(model),
            onOpenChange: (open) => M.SetOpenSelect({ key: open ? `scenario-${lane}` : null }),
            onPick: (scenario) => M.SetScenario({ scenario }),
          }),
        ),
        h.b.class("lane").children(lane === "fast" ? "Stability::Fast" : "Stability::ZeroFlicker"),
        h.div
          .class("where")
          .onMount(
            MountLaneMetrics({ lane }).pipe(Mount.map(({ side }) => M.OpenFlickerDrawer({ side }))),
          ),
      ),
      h.div
        .class("view term-host")
        .onMount(
          MountGhosttyStream({ lane, theme: model.theme }).pipe(
            Mount.map((ev) => M.ResizedStream({ cols: ev.cols, rows: ev.rows })),
          ),
        ),
      withTransport ? Transport(h, model) : null,
    );
}

function ThemeRow(h: H, model: WorkbenchModelType) {
  return h.div.class("themes").children(
    h.span.children("Theme"),
    h.em.children(model.theme),
    ...stageLook.featuredThemes().map((t) =>
      h.button
        .key(t.name)
        .class("sw")
        .attrs({
          type: "button",
          title: t.name,
          "aria-label": `Theme ${t.name}`,
          "aria-pressed": t.name === model.theme ? "true" : "false",
          style: `background: linear-gradient(135deg, ${t.swatches[0]} 0 50%, ${t.swatches[1]} 50% 100%)`,
        })
        .on("click", () => M.SetTheme({ theme: t.name })),
    ),
  );
}

function OptionsDock(h: H, model: WorkbenchModelType) {
  const themeOptions: Array<SelectOption> = model.themes.map((t) => ({ value: t, label: t }));
  return h.div
    .key("dock")
    .class("dock")
    .attr("role", "toolbar")
    .attr("aria-label", "Options")
    .children(
      h.div.class("grp").children(
        h.span.class("lab").children("Scene"),
        h.div.class("thumbs").children(
          ...SCENES.map((s, i) =>
            h.button
              .key(String(i))
              .attrs({
                type: "button",
                title: s.caption || "No photograph",
                "aria-label": s.caption || "No photograph",
                "aria-pressed": i === model.backdrop ? "true" : "false",
                style: s.photo
                  ? `background-image: url(${s.photo.thumb})`
                  : `background: ${PLAIN_BACKDROP}`,
              })
              .on("click", () => M.SetBackdrop({ backdrop: i })),
          ),
        ),
      ),
      Segmented(h, "Layout", LAYOUT_OPTIONS, model.layout, (layout) => M.SetLayout({ layout })),
      Segmented(h, "Sparks", SPARK_OPTIONS, model.sparks, (sparks) => M.SetSparks({ sparks })),
      Segmented(
        h,
        "Speed",
        TPS_PRESETS.map((p) => ({ value: p.value, label: p.short })),
        model.tps,
        (tps) => M.SetTps({ tps }),
      ),
      Segmented(
        h,
        "Highlight",
        [
          { value: "wait", label: "Hold" },
          { value: "raw-delta", label: "Best-effort" },
        ] as const,
        model.deadlineMode,
        (deadlineMode) => M.SetDeadlineMode({ deadlineMode }),
      ),
      h.div.class("grp").children(
        h.span.class("lab").children("Theme"),
        FluidSelect(h, {
          key: "sel-theme",
          label: "Theme",
          hideLabel: true,
          value: model.theme,
          open: model.openSelect === "theme",
          items: themeOptions,
          onOpenChange: (open) => M.SetOpenSelect({ key: open ? "theme" : null }),
          onPick: (theme) => M.SetTheme({ theme }),
        }),
      ),
      h.div
        .class("grp p99")
        .attr("title", "Live p99 latency per frame: Fast and ZeroFlicker")
        .children(
          h.span.class("lab").children("p99"),
          h.canvas.class("spark").onMount(SparklineMount({})),
        ),
      h.div.class("grp").children(
        h.button
          .class("tunebtn")
          .attrs({ type: "button", title: "Frame cap, budget, lag, depth and loop" })
          .on("click", () => M.ToggleTune())
          .children(
            h.span.class("ic ic-tune").attr("aria-hidden", "true"),
            countActiveTuningOverrides(model) > 0
              ? `Tune (${countActiveTuningOverrides(model)})`
              : "Tune",
          ),
        h.button
          .class("tunebtn")
          .attrs({ type: "button", title: "Export an asciinema v2 recording" })
          .on("click", () => M.ExportCast())
          .children(".cast"),
      ),
    );
}

function StreamTab(h: H, model: WorkbenchModelType) {
  const compare = model.layout === "split";
  const lanes: ReadonlyArray<"fast" | "zero"> =
    model.layout === "split" ? ["fast", "zero"] : [model.layout === "fast" ? "fast" : "zero"];
  return h.section
    .key("tab-stream")
    .class(model.tab === "stream" ? "tab" : "hidden")
    .children(
      Hero(h),
      h.div
        .class("stage")
        .attr("data-compare", String(compare))
        .children(...lanes.map((lane) => LaneWindow(h, model, lane, !compare))),
      compare
        ? h.div
            .class("transport glass rv")
            .attr("style", revealDelay(860))
            .children(Transport(h, model))
        : null,
      h.div
        .class("under rv")
        .attr("style", revealDelay(920))
        .children(
          h.div
            .class("facts")
            .children(
              h.span.children("Shiki-exact output"),
              h.span.children("Nothing fetched at run time"),
              h.span.children("MIT or Apache-2.0"),
            ),
          ThemeRow(h, model),
        ),
      model.optionsOpen ? OptionsDock(h, model) : null,
      h.footer
        .class("caps rv")
        .attr("style", revealDelay(1000))
        .children(
          h.span.children(
            "Streams live through nishiki.wasm · ",
            h.button
              .class("prog")
              .attrs({ type: "button", "aria-expanded": model.optionsOpen ? "true" : "false" })
              .on("click", () => M.ToggleOptions())
              .children("Options"),
            " · ",
            h.button
              .class("prog")
              .attr("type", "button")
              .on("click", () => M.OpenPalette())
              .children("Commands ⌘K"),
            " · ",
            h.i.attr("aria-hidden", "true"),
            h.span.class("meter").onMount(MountStreamMeter({})),
          ),
          h.span.class("caption").attr("data-on", "false").onMount(MountSceneCaption({})),
        ),
    );
}

function SandboxTab(h: H, model: WorkbenchModelType) {
  return h.section
    .key("tab-sandbox")
    .id("sandbox-host-shell")
    .class(model.tab === "sandbox" ? "tab tab-fill" : "hidden")
    .children(
      model.sandboxBooted
        ? h.div
            .key("sandbox-live")
            .class("win glass panel")
            .children(
              h.div.class("strip").children(
                h.div.class("dots").attr("aria-hidden", "true").children(h.i, h.i, h.i),
                h.div.class("path").children(h.b.children("Linux 7.x"), " on WebAssembly"),
                FluidBadge(h, {
                  text: model.sandboxStatus,
                  tone: model.sandboxReady ? "good" : "neutral",
                  dot: true,
                }),
                h.div.class("where cmds").children(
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
                    label: "uname -a",
                    variant: "ghost",
                    onPress: M.RunSandboxCmd({ cmd: "uname -a && ls -la /work" }),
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
                    Mount.map(({ status, ready }) => M.SandboxStatusUpdated({ status, ready })),
                  ),
                ),
            )
        : h.div
            .key("sandbox-intro")
            .class("card glass")
            .children(
              h.h2.children("Linux 7.x Sandbox"),
              h.p.children(SANDBOX_INTRO),
              h.div.class("notice").children(SANDBOX_NOTICE),
              h.div.class("row").children(
                h.button
                  .class("copy")
                  .attr("type", "button")
                  .on("click", () => M.BootSandbox())
                  .children("Boot Linux 7.x"),
                h.a
                  .class("more")
                  .attrs({
                    href: "https://github.com/pithings/unkernel",
                    target: "_blank",
                    rel: "noopener noreferrer",
                  })
                  .children("pithings/unkernel (GPL-2.0) ", h.u.children("→")),
              ),
            ),
    );
}

export const Workbench = Html.component({
  name: "NishikiApp",
  props: WorkbenchPropsSchema,
  model: WorkbenchModel,
  message: WorkbenchMsg,
}).make({
  init: ({ props }: { readonly props: WorkbenchProps }) => {
    const url = readUrlState();
    const validScenario = props.scenarios.some((s) => s.id === url.scenario)
      ? url.scenario
      : (props.scenarios[0]?.id ?? "agent-uv-docker");
    const validTheme = props.themes.includes(url.theme) ? url.theme : "github-dark-default";
    stageLook.setTheme(validTheme);
    backdrop.index = url.backdrop % SCENES.length;
    setSparksOn(url.sparks === "fire");
    const pal = resolvePalette(validTheme);
    document.documentElement.style.setProperty("--term-bg", pal.bg);
    document.documentElement.style.setProperty("--term-fg", pal.fg);

    return {
      title: props.title,
      scenarios: props.scenarios,
      themes: props.themes,
      tab: url.tab ?? "stream",
      scenario: validScenario,
      theme: validTheme,
      depth: url.depth,
      tps: url.tps,
      loop: url.loop,
      layout: url.layout,
      frameCap: url.frameCap,
      deadlineMode: url.deadlineMode,
      budgetUs: url.budgetUs,
      simLagUs: url.simLagUs,
      backdrop: url.backdrop % SCENES.length,
      sparks: url.sparks,
      optionsOpen: false,
      paused: false,
      cols: 84,
      rows: 26,
      sandboxBooted: false,
      sandboxBootId: 1,
      sandboxStatus: "Ready to boot Linux 7.x on demand",
      sandboxReady: false,
      openSelect: null,
      tuneOpen: false,
      paletteOpen: false,
      paletteQuery: "",
      flickerDrawerSide: null,
    };
  },

  subscriptions: ({ model }) => [globalKeysSubscription(), liveStreamSubscription(model)],

  update: ($, message) =>
    M.match(message, {
      SetTab: ({ tab }) => {
        if (tab === "sandbox") {
          preloadSandboxModule();
        }
        labRuntime.setTabVisible(tab === "stream");
        syncUrl({ ...$.model, tab });
        return $.evolve({ tab, openSelect: null, paletteOpen: false, tuneOpen: false });
      },
      SetScenario: ({ scenario }) => {
        syncUrl({ ...$.model, scenario });
        return $.evolve({
          scenario,
          paused: false,
          openSelect: null,
          paletteOpen: false,
          flickerDrawerSide: null,
        });
      },
      SetTheme: ({ theme }) => {
        stageLook.setTheme(theme);
        syncUrl({ ...$.model, theme });
        return $.evolve({
          theme,
          paused: false,
          openSelect: null,
          paletteOpen: false,
        });
      },
      SetDepth: ({ depth }) => {
        syncUrl({ ...$.model, depth });
        return $.evolve({
          depth,
          paused: false,
          openSelect: null,
          paletteOpen: false,
        });
      },
      SetTps: ({ tps }) => {
        const clamped = Math.max(10, Math.min(50_000, Math.round(tps)));
        syncUrl({ ...$.model, tps: clamped });
        return $.evolve({
          tps: clamped,
          paused: false,
          openSelect: null,
          paletteOpen: false,
        });
      },
      SetLoop: ({ loop }) => {
        labRuntime.updatePacing({ loop });
        syncUrl({ ...$.model, loop });
        return $.evolve({ loop });
      },
      SetLayout: ({ layout }) => {
        syncUrl({ ...$.model, layout });
        return $.evolve({ layout, openSelect: null, paletteOpen: false });
      },
      SetFrameCap: ({ frameCap }) => {
        labRuntime.updatePacing({ frameCap });
        syncUrl({ ...$.model, frameCap });
        return $.evolve({ frameCap, paletteOpen: false });
      },
      SetDeadlineMode: ({ deadlineMode }) => {
        labRuntime.updatePacing({ deadlineMode });
        syncUrl({ ...$.model, deadlineMode });
        return $.evolve({ deadlineMode, paletteOpen: false });
      },
      SetBudgetUs: ({ budgetUs }) => {
        labRuntime.updatePacing({ budgetUs });
        syncUrl({ ...$.model, budgetUs });
        return $.evolve({ budgetUs });
      },
      SetSimLagUs: ({ simLagUs }) => {
        labRuntime.updatePacing({ simLagUs });
        syncUrl({ ...$.model, simLagUs });
        return $.evolve({ simLagUs });
      },
      ToggleTune: () =>
        $.evolve({ tuneOpen: !$.model.tuneOpen, openSelect: null, paletteOpen: false }),
      CloseTune: () => $.evolve({ tuneOpen: false }),
      SetBackdrop: ({ backdrop: next }) => {
        const index = ((next % SCENES.length) + SCENES.length) % SCENES.length;
        backdrop.show(index);
        syncUrl({ ...$.model, backdrop: index });
        return $.evolve({ backdrop: index, paletteOpen: false });
      },
      SetSparks: ({ sparks }) => {
        setSparksOn(sparks === "fire");
        syncUrl({ ...$.model, sparks });
        return $.evolve({ sparks, paletteOpen: false });
      },
      ToggleOptions: () => $.evolve({ optionsOpen: !$.model.optionsOpen, paletteOpen: false }),
      RestartStream: () => {
        labRuntime.restart();
        return $.evolve({
          paused: false,
          paletteOpen: false,
          flickerDrawerSide: null,
        });
      },
      TogglePause: () => {
        if ($.model.paused) {
          labRuntime.play();
          return $.evolve({ paused: false, paletteOpen: false });
        }
        labRuntime.pause();
        return $.evolve({ paused: true, paletteOpen: false });
      },
      PlaybackEnded: () => $.evolve({ paused: true }),
      SeekMs: ({ targetMs }) => {
        labRuntime.seekMs(targetMs);
        return $.evolve({
          paletteOpen: false,
          flickerDrawerSide: null,
        });
      },
      StepMs: ({ deltaMs }) => (labRuntime.stepMs(deltaMs) ? $.evolve({ paused: true }) : $),
      ResizedStream: ({ cols, rows }) =>
        cols === $.model.cols && rows === $.model.rows
          ? $
          : $.evolve({ cols, rows, paused: false }),
      SetOpenSelect: ({ key }) => $.evolve({ openSelect: key }),
      OpenPalette: () =>
        $.evolve({ paletteOpen: true, paletteQuery: "", openSelect: null, tuneOpen: false }),
      ClosePalette: () => $.evolve({ paletteOpen: false }),
      SetPaletteQuery: ({ query }) => $.evolve({ paletteQuery: query }),
      OpenFlickerDrawer: ({ side }) => $.evolve({ flickerDrawerSide: side }),
      CloseFlickerDrawer: () => $.evolve({ flickerDrawerSide: null }),
      BootSandbox: () => {
        preloadSandboxModule();
        return $.evolve({
          sandboxBooted: true,
          sandboxStatus: "Booting Linux 7.x kernel…",
          sandboxReady: false,
        });
      },
      RestartSandbox: () =>
        $.evolve({
          sandboxBooted: true,
          sandboxBootId: (n) => n + 1,
          sandboxStatus: "Rebooting Linux 7.x…",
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

  view: (h, model) =>
    h.div.class("shell").children(
      h.div.key("bg").class("bg").onMount(MountBackdrop({})),
      h.div
        .class("page")
        .attr("data-tab", model.tab)
        .onMount(MountPageScroll({}))
        .children(
          StageHeader(h, model),
          StreamTab(h, model),
          h.section
            .key("tab-playground")
            .id("playground-host-shell")
            .class(model.tab === "playground" ? "tab tab-fill" : "hidden")
            .children(
              h.div
                .key("playground-inner")
                .class("panel glass")
                .onMount(MountPlayground({}).pipe(Mount.map(() => M.SetOpenSelect({ key: null })))),
            ),
          SandboxTab(h, model),
        ),
      TuneDialog(h, model),
      CommandPalette(h, {
        open: model.paletteOpen,
        query: model.paletteQuery,
        items: buildCommands(model),
        onQuery: (query) => M.SetPaletteQuery({ query }),
        onClose: M.ClosePalette(),
        onPick: (msg) => msg,
      }),
      FlickerInspector(h, {
        openSide: model.flickerDrawerSide,
        events: labRuntime.flickers,
        onClose: M.CloseFlickerDrawer(),
        onJumpMs: (targetMs) => M.SeekMs({ targetMs }),
      }),
    ),
});
