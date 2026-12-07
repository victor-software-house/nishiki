import { Mount, Subscription } from "@effect/ui";
import { Html } from "@effect/ui/html";
import { Dialog as KitDialog } from "@effect/ui-kit";
import { Effect, Queue, Schema, Stream } from "effect";
import type {
  DeadlineMode,
  FrameCap,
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
import {
  FluidBadge,
  FluidButton,
  FluidSelect,
  FluidSwitch,
  FluidTabs,
  KeyCap,
} from "@/components/ui";
import { readUrlState, writeUrlState } from "@/lib/url-state";
import { MountPlayground } from "@/playground/playground-mount";
import { MountLinuxSandbox, sendSandboxCommand } from "@/sandbox/sandbox-mount";
import { MountLaneMetrics, MountPlaybarScrubber } from "@/stream/hud-mount";
import { labRuntime } from "@/stream/store";
import { ensureGhosttyReady, GhosttyViewport, resolvePalette } from "@/terminal/ghostty-viewport";
import { getNishikiWasmSync, loadNishikiWasm, preloadSandboxModule } from "@/wasm/nishiki-wasm";

const M = WorkbenchMsg;

const CARD_HEADER_CLS = [
  "flex flex-none flex-wrap items-center justify-between gap-2",
  "border-b border-border bg-surface-2 px-3 py-1.5",
].join(" ");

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
  { value: 80, label: "80 tok/s · Opus", short: "80 · Opus" },
  { value: 250, label: "250 tok/s · Sonnet", short: "250 · Sonnet" },
  { value: 600, label: "600 tok/s · Fast", short: "600 · Fast" },
  { value: 2000, label: "2,000 tok/s · Groq", short: "2k · Groq" },
  { value: 10_000, label: "10,000 tok/s · Firehose", short: "10k · Firehose" },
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
  { value: "split", label: "Split" },
  { value: "zero", label: "ZeroFlicker" },
  { value: "fast", label: "Fast" },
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
    tps: m.tps,
    loop: m.loop,
    layout: m.layout,
    frameCap: m.frameCap,
    deadlineMode: m.deadlineMode,
    budgetUs: m.budgetUs,
    simLagUs: m.simLagUs,
    uiMode: m.uiMode,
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
    const message = error_ instanceof Error ? error_.message : String(error_);
    labRuntime.setError(message);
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
          void ensureGhosttyReady().then(() => {
            if (disposed) {
              return;
            }
            const pal = resolvePalette(args.theme);
            vp = new GhosttyViewport(host, {
              scrollback: 5000,
              palette: pal,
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
      id: "act-uimode",
      group: "Interface",
      label: m.uiMode === "dark" ? "Switch chrome to light mode" : "Switch chrome to dark mode",
      msg: M.ToggleUiMode(),
    },
    {
      id: "act-tab-stream",
      group: "Views",
      label: "Stream Lab",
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
    applyUiMode(url.uiMode);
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
      uiMode: url.uiMode,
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
      ToggleUiMode: () => {
        const uiMode = $.model.uiMode === "dark" ? "light" : "dark";
        applyUiMode(uiMode);
        syncUrl({ ...$.model, uiMode });
        return $.evolve({ uiMode, paletteOpen: false });
      },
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

  view: (h, model) => {
    const scenarioOptions: Array<SelectOption> = model.scenarios.map((s) => ({
      value: s.id,
      label: s.label,
      group: s.group === "corpus" ? "Corpus" : "Probes",
    }));
    const themeOptions: Array<SelectOption> = model.themes.map((t) => ({ value: t, label: t }));
    const tuneCount = countActiveTuningOverrides(model);
    const tuneLabel = tuneCount > 0 ? `Tune (${tuneCount})` : "Tune";

    return h.div.class("flex h-dvh w-screen flex-col overflow-hidden bg-surface-1").children(
      // Calm 1-line header
      h.header
        .class(
          "flex flex-none items-center justify-between gap-3 border-b border-border bg-surface-2 px-3.5 py-2",
        )
        .children(
          h.div.class("flex flex-none items-center gap-3").children(
            h.div
              .class("flex items-center gap-2")
              .children(
                h.span
                  .class("inline-block h-2 w-2 rounded-full bg-[var(--fluid-accent)]")
                  .attr("aria-hidden", "true"),
                h.h1
                  .class("m-0 text-[15px] font-semibold tracking-tight whitespace-nowrap")
                  .children(model.title),
              ),
            FluidTabs(h, {
              key: "main-view-tabs",
              value: model.tab,
              label: "Views",
              items: [
                { value: "stream", label: "Stream Lab" },
                { value: "playground", label: "Playground" },
                { value: "sandbox", label: "Linux Sandbox" },
              ],
              onSelect: (value) => {
                const nextTab: TabKind =
                  value === "playground" || value === "sandbox" ? value : "stream";
                return M.SetTab({ tab: nextTab });
              },
            }),
          ),
          h.div.class("flex min-w-0 items-center gap-1.5").children(
            h.div
              .class(
                "hidden sm:flex items-center gap-2 rounded-md border border-border bg-surface-1 px-2 py-0.5",
              )
              .attr("title", "Live p99 latency: Fast (coral) vs ZeroFlicker (emerald)")
              .children(
                h.span
                  .class("font-mono text-[10px] text-muted-foreground select-none")
                  .children("p99"),
                h.canvas.class("block h-[18px] w-[88px]").onMount(SparklineMount({})),
              ),
            FluidButton(h, {
              label: "Command",
              variant: "ghost",
              shortcut: "⌘K",
              onPress: M.OpenPalette(),
            }),
            FluidButton(h, {
              label: ".cast",
              variant: "ghost",
              title: "Export asciinema v2 .cast recording",
              onPress: M.ExportCast(),
            }),
            h.a
              .class("ff-btn text-muted-foreground hover:text-foreground hover:bg-hover")
              .attr("href", "https://github.com/victor-software-house/nishiki")
              .attr("target", "_blank")
              .attr("rel", "noopener noreferrer")
              .children("GitHub"),
            FluidButton(h, {
              label: model.uiMode === "dark" ? "☀" : "☾",
              variant: "ghost",
              iconOnly: true,
              title: "Toggle light/dark chrome",
              onPress: M.ToggleUiMode(),
            }),
          ),
        ),

      // Panels stay mounted with distinct keys for instant tab switching.
      // 1. Stream Lab (default landing tab)
      h.section
        .key("tab-stream")
        .class(model.tab === "stream" ? "flex min-h-0 flex-1 flex-col overflow-hidden" : "hidden")
        .children(
          // Clutter-free single-row toolbar
          h.div
            .class(
              "flex flex-none items-center justify-between gap-2 border-b border-border bg-surface-1 px-3 py-1.5",
            )
            .attr("role", "toolbar")
            .children(
              h.div.class("flex min-w-0 flex-wrap items-center gap-2").children(
                FluidButton(h, {
                  label: model.paused ? "▶ Play" : "⏸ Pause",
                  variant: "primary",
                  shortcut: "Space",
                  onPress: M.TogglePause(),
                }),
                FluidButton(h, {
                  label: "Restart",
                  variant: "ghost",
                  shortcut: "R",
                  onPress: M.RestartStream(),
                }),
                h.span.class("mx-0.5 h-4 w-px bg-border").attr("aria-hidden", "true"),
                FluidSelect(h, {
                  key: "sel-scenario",
                  label: "Scenario",
                  value: model.scenario,
                  open: model.openSelect === "scenario",
                  items: scenarioOptions,
                  widthClass: "max-w-[260px]",
                  onOpenChange: (open) => M.SetOpenSelect({ key: open ? "scenario" : null }),
                  onPick: (scenario) => M.SetScenario({ scenario }),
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
              ),
              h.div.class("flex flex-none flex-wrap items-center gap-2").children(
                // Speed (tok/s): presets + inline custom input
                h.div
                  .class(
                    "inline-flex items-center gap-1 rounded-md border border-border bg-surface-2 px-1.5 h-[30px]",
                  )
                  .attr("title", "Streaming speed in tokens per second (1 token ≈ 4 bytes)")
                  .children(
                    FluidSelect(h, {
                      key: "sel-tps",
                      label: "Speed preset",
                      value: TPS_PRESETS.some((p) => p.value === model.tps)
                        ? String(model.tps)
                        : "custom",
                      open: model.openSelect === "tps",
                      items: [
                        ...TPS_PRESETS.map((p) => ({
                          value: String(p.value),
                          label: p.label,
                        })),
                        ...(TPS_PRESETS.some((p) => p.value === model.tps)
                          ? []
                          : [{ value: "custom", label: `Custom (${model.tps} tok/s)` }]),
                      ],
                      onOpenChange: (open) => M.SetOpenSelect({ key: open ? "tps" : null }),
                      onPick: (raw) => {
                        const parsed = parseCustomTps(raw);
                        return M.SetTps({ tps: parsed ?? model.tps });
                      },
                    }),
                    h.span.class("h-3.5 w-px bg-border").attr("aria-hidden", "true"),
                    h.input
                      .class(
                        "w-[58px] bg-transparent text-right font-mono text-[12px] text-foreground tabular-nums outline-none",
                      )
                      .value(String(model.tps))
                      .attrs({
                        type: "number",
                        min: "10",
                        max: "50000",
                        step: "10",
                        "aria-label": "Custom tokens per second",
                      })
                      .on("change", ({ value }) => {
                        const parsed = parseCustomTps(value);
                        return parsed !== null ? M.SetTps({ tps: parsed }) : undefined;
                      }),
                    h.span
                      .class("pr-1 font-mono text-[11px] text-muted-foreground select-none")
                      .children("tok/s"),
                  ),
                // Highlight mode: Hold until highlighted vs Best-effort raw delta
                h.div
                  .class(
                    "inline-flex items-center rounded-md border border-border bg-surface-2 p-0.5",
                  )
                  .attr("role", "group")
                  .attr("aria-label", "Highlight mode")
                  .children(
                    h.button
                      .class(
                        model.deadlineMode === "wait"
                          ? "h-[24px] rounded px-2 text-[12px] font-medium bg-surface-4 text-foreground cursor-pointer"
                          : "h-[24px] rounded px-2 text-[12px] font-medium text-muted-foreground hover:text-foreground cursor-pointer",
                      )
                      .attrs({
                        type: "button",
                        "aria-pressed": model.deadlineMode === "wait" ? "true" : "false",
                        title: "Hold each frame until full highlighting finishes",
                      })
                      .on("click", () => M.SetDeadlineMode({ deadlineMode: "wait" }))
                      .children("Hold highlight"),
                    h.button
                      .class(
                        model.deadlineMode === "raw-delta"
                          ? "h-[24px] rounded px-2 text-[12px] font-medium bg-surface-4 text-foreground cursor-pointer"
                          : "h-[24px] rounded px-2 text-[12px] font-medium text-muted-foreground hover:text-foreground cursor-pointer",
                      )
                      .attrs({
                        type: "button",
                        "aria-pressed": model.deadlineMode === "raw-delta" ? "true" : "false",
                        title:
                          "Stream raw unhighlighted delta first if highlight exceeds per-frame budget",
                      })
                      .on("click", () => M.SetDeadlineMode({ deadlineMode: "raw-delta" }))
                      .children("Best-effort"),
                  ),
                FluidButton(h, {
                  label: tuneLabel,
                  variant: tuneCount > 0 ? "secondary" : "ghost",
                  active: model.tuneOpen,
                  title: "Configure loop, frame cap, per-frame budget, lag stress test, and depth",
                  onPress: M.ToggleTune(),
                }),
              ),
            ),

          // Side-by-side Ghostty panes with imperative telemetry
          h.main
            .class("lab-stage")
            .attr("data-single", model.layout === "split" ? "false" : "true")
            .children(
              model.layout !== "zero"
                ? h.section
                    .key("card-fast")
                    .class("term-card")
                    .children(
                      h.div
                        .class(CARD_HEADER_CLS)
                        .children(
                          h.span
                            .class("text-[13px] font-semibold tracking-tight whitespace-nowrap")
                            .children("Stability::Fast"),
                          h.div
                            .class("flex min-w-0 items-center gap-2.5")
                            .onMount(
                              MountLaneMetrics({ lane: "fast" }).pipe(
                                Mount.map(({ side }) => M.OpenFlickerDrawer({ side })),
                              ),
                            ),
                        ),
                      h.div
                        .class("term-host")
                        .onMount(
                          MountGhosttyStream({ lane: "fast", theme: model.theme }).pipe(
                            Mount.map((ev) => M.ResizedStream({ cols: ev.cols, rows: ev.rows })),
                          ),
                        ),
                    )
                : null,

              model.layout !== "fast"
                ? h.section
                    .key("card-zero")
                    .class("term-card")
                    .children(
                      h.div
                        .class(CARD_HEADER_CLS)
                        .children(
                          h.span
                            .class("text-[13px] font-semibold tracking-tight whitespace-nowrap")
                            .children("Stability::ZeroFlicker"),
                          h.div
                            .class("flex min-w-0 items-center gap-2.5")
                            .onMount(
                              MountLaneMetrics({ lane: "zero" }).pipe(
                                Mount.map(({ side }) => M.OpenFlickerDrawer({ side })),
                              ),
                            ),
                        ),
                      h.div
                        .class("term-host")
                        .onMount(
                          MountGhosttyStream({ lane: "zero", theme: model.theme }).pipe(
                            Mount.map((ev) => M.ResizedStream({ cols: ev.cols, rows: ev.rows })),
                          ),
                        ),
                    )
                : null,
            ),

          // Fixed-duration playbar footer with live FPS meter
          h.footer
            .class(
              [
                "flex flex-none items-center gap-2.5 border-t border-border",
                "bg-surface-2 px-3 py-1.5 font-mono text-[12px]",
                "tabular-nums text-muted-foreground",
              ].join(" "),
            )
            .children(
              FluidButton(h, {
                label: model.paused ? "▶" : "⏸",
                iconOnly: true,
                variant: "primary",
                title: model.paused ? "Play (Space)" : "Pause (Space)",
                onPress: M.TogglePause(),
              }),
              FluidButton(h, {
                label: "◀",
                iconOnly: true,
                variant: "ghost",
                title: "Step back 150ms (Left arrow)",
                onPress: M.StepMs({ deltaMs: -150 }),
              }),
              FluidButton(h, {
                label: "▶",
                iconOnly: true,
                variant: "ghost",
                title: "Step forward 150ms (Right arrow)",
                onPress: M.StepMs({ deltaMs: 150 }),
              }),
              h.div
                .class("flex min-w-0 flex-1 items-center gap-3")
                .onMount(MountPlaybarScrubber({})),
            ),
        ),

      // 2. Playground & Scope Inspector (mounted warm for instant tab switch)
      h.section
        .key("tab-playground")
        .id("playground-host-shell")
        .class(
          model.tab === "playground" ? "flex min-h-0 flex-1 flex-col overflow-hidden" : "hidden",
        )
        .children(
          h.div
            .key("playground-inner")
            .class("flex min-h-0 flex-1 flex-col overflow-hidden")
            .onMount(
              MountPlayground({ uiMode: model.uiMode }).pipe(
                Mount.map(() => M.SetOpenSelect({ key: null })),
              ),
            ),
        ),

      // 3. Browser Linux 7.x Sandbox (stays alive across tab switches once booted)
      h.section
        .key("tab-sandbox")
        .id("sandbox-host-shell")
        .class(
          model.tab === "sandbox" ? "flex min-h-0 flex-1 flex-col overflow-hidden p-3" : "hidden",
        )
        .children(
          model.sandboxBooted
            ? h.div
                .key("sandbox-live")
                .class("term-card flex-1")
                .children(
                  h.div
                    .class(
                      "flex flex-none flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2 px-3 py-1.5",
                    )
                    .children(
                      h.div.class("flex items-center gap-2").children(
                        h.span
                          .class("text-[13px] font-semibold tracking-tight")
                          .children("Console — Linux 7.x on WebAssembly"),
                        FluidBadge(h, {
                          text: model.sandboxStatus,
                          tone: model.sandboxReady ? "good" : "neutral",
                          dot: true,
                        }),
                      ),
                      h.div.class("flex flex-wrap items-center gap-1").children(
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
                .class(
                  "mx-auto my-auto flex max-w-lg flex-col gap-4 rounded-xl border border-border bg-surface-2 p-6",
                )
                .children(
                  h.div
                    .class("flex flex-col gap-1.5")
                    .children(
                      h.h2
                        .class("m-0 text-[15px] font-semibold tracking-tight")
                        .children("Linux 7.x Sandbox"),
                      h.p
                        .class("m-0 text-[13px] leading-5 text-muted-foreground")
                        .children(SANDBOX_INTRO),
                    ),
                  h.div
                    .class(
                      "rounded-lg border border-border bg-surface-1 px-3 py-2 font-mono text-[11.5px] leading-4 text-muted-foreground",
                    )
                    .children(SANDBOX_NOTICE),
                  h.div.class("flex items-center gap-3").children(
                    FluidButton(h, {
                      label: "Boot Linux 7.x Sandbox",
                      variant: "primary",
                      onPress: M.BootSandbox(),
                    }),
                    h.a
                      .class("text-[12.5px] text-muted-foreground underline hover:text-foreground")
                      .attr("href", "https://github.com/pithings/unkernel")
                      .attr("target", "_blank")
                      .attr("rel", "noopener noreferrer")
                      .children("pithings/unkernel (GPL-2.0)"),
                  ),
                ),
        ),

      // Top-layer Tune Dialog
      TuneDialog(h, model),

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
        onJumpMs: (targetMs) => M.SeekMs({ targetMs }),
      }),
    );
  },
});
