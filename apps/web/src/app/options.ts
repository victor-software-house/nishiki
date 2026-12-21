import type { DeadlineMode, FrameCap, Sparks, TabKind, WorkbenchModelType } from "@/app/model";
import type { SelectOption } from "@/components/ui";
import { resolvePalette } from "@/terminal/palettes";

export const GITHUB_URL = "https://github.com/victor-software-house/nishiki";
export const DOCS_URL = "https://docs.rs/nishiki";
export const X_URL = "https://x.com/verymuchvictor";

/** The stream window's row height, the hero page's airy rows. */
export const STREAM_ROW_PX = 26;

/** Empty rows kept below the writing row in the stream window. */
export const STREAM_SPARE_ROWS = 1;

export const SANDBOX_ACCEPTED_KEY = "nishiki.sandbox.accepted";

export const TABS: ReadonlyArray<{ readonly value: TabKind; readonly label: string }> = [
  { value: "stream", label: "Stream" },
  { value: "playground", label: "Playground" },
  { value: "sandbox", label: "Sandbox" },
];

export const SANDBOX_INTRO = [
  "Boots a Linux 7.x kernel on WebAssembly using pithings/unkernel",
  "inside libghostty-vt with zero backend server.",
  "Sample files live under /work with a nishiki command backed by nishiki.wasm.",
].join(" ");

export const SANDBOX_NOTICE = [
  "Module preloads on idle (~10 MB Linux 7.x WASM kernel, GPL-2.0 source at github.com/pithings/unkernel).",
  "Requires WebAssembly JSPI (Chrome/Edge 137+, Firefox 153+, Safari 27+).",
].join(" ");

export const TPS_PRESETS: ReadonlyArray<{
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

export type DepthValue = "truecolor" | "256" | "16";

export const DEPTH_OPTIONS: ReadonlyArray<{ readonly value: DepthValue; readonly label: string }> =
  [
    { value: "truecolor", label: "TrueColor" },
    { value: "256", label: "ANSI 256" },
    { value: "16", label: "ANSI 16" },
  ];

export type LayoutValue = "split" | "zero" | "fast";

export const LAYOUT_OPTIONS: ReadonlyArray<{
  readonly value: LayoutValue;
  readonly label: string;
}> = [
  { value: "zero", label: "ZeroFlicker" },
  { value: "split", label: "Compare" },
  { value: "fast", label: "Fast" },
];

export const SPARK_OPTIONS: ReadonlyArray<{ readonly value: Sparks; readonly label: string }> = [
  { value: "fire", label: "Fire" },
  { value: "off", label: "Off" },
];

export const FRAME_CAP_OPTIONS: ReadonlyArray<{
  readonly value: FrameCap;
  readonly label: string;
}> = [
  { value: "raf", label: "Display (rAF)" },
  { value: "uncapped", label: "Uncapped" },
];

export const DEADLINE_OPTIONS: ReadonlyArray<{
  readonly value: DeadlineMode;
  readonly label: string;
}> = [
  { value: "wait", label: "Hold until highlighted" },
  { value: "raw-delta", label: "Best-effort (raw delta first)" },
];

export const BUDGET_OPTIONS: ReadonlyArray<{ readonly value: number; readonly label: string }> = [
  { value: 0, label: "Unlimited" },
  { value: 2000, label: "2 ms / frame" },
  { value: 400, label: "400 µs / frame" },
  { value: 100, label: "100 µs / frame" },
  { value: 25, label: "25 µs / frame" },
];

export const SIM_LAG_OPTIONS: ReadonlyArray<{ readonly value: number; readonly label: string }> = [
  { value: 0, label: "Off (real nishiki)" },
  { value: 500, label: "+500 µs / line" },
  { value: 2000, label: "+2 ms / line" },
  { value: 6000, label: "+6 ms / line" },
];

export function countActiveTuningOverrides(m: WorkbenchModelType): number {
  const overrides = [
    m.frameCap !== "raf",
    m.budgetUs > 0,
    m.simLagUs > 0,
    m.depth !== "truecolor",
    m.layout !== "split",
  ];
  return overrides.filter(Boolean).length;
}

/** The style attribute that sets a `.rv` element's reveal delay. */
export function revealDelay(ms: number): string {
  return `--d: ${ms}`;
}

/**
 * Short labels for the built-in scenarios, by id.
 *
 * `wasm/src/catalog.rs` carries the same labels.
 * This map covers a `nishiki.wasm` built before that file changed.
 */
const SCENARIO_LABELS = new Map<string, string>([
  ["agent-uv-docker", "uv in Docker · Polyglot MD"],
  ["agent-hono-workers", "Hono Workers · Polyglot MD"],
  ["polyglot-md", "Polyglot Markdown"],
  ["recolor-stress", "Rust · Recolor Stress"],
  ["rust-deep", "Rust · Deep Generics"],
]);

/** The label a scenario shows: its short label when it has one, else the catalog's. */
export function scenarioLabel(scenario: { readonly id: string; readonly label: string }): string {
  return SCENARIO_LABELS.get(scenario.id) ?? scenario.label;
}

export function scenarioOptions(model: WorkbenchModelType): Array<SelectOption> {
  return model.scenarios.map((s) => ({
    value: s.id,
    label: scenarioLabel(s),
    group: s.group === "corpus" ? "Corpus" : "Probes",
  }));
}

/** Theme options grouped Dark then Light, with each theme's colour dots. */
export function themeSelectOptions(themes: ReadonlyArray<string>): Array<SelectOption> {
  const dark: Array<SelectOption> = [];
  const light: Array<SelectOption> = [];
  for (const name of themes) {
    const pal = resolvePalette(name);
    const isLight = pal.scheme === "light";
    const opt: SelectOption = {
      value: name,
      label: name,
      group: isLight ? "Light" : "Dark",
      swatches: pal.swatches ? [pal.fg, ...pal.swatches] : [pal.fg, pal.bg],
    };
    (isLight ? light : dark).push(opt);
  }
  return [...dark, ...light];
}
