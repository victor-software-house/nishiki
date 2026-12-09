import { UiSchema } from "@effect/ui";
import { Schema } from "effect";

export const ScenarioMetaSchema = Schema.Struct({
  id: Schema.String,
  group: Schema.Literals(["corpus", "probe"]),
  label: Schema.String,
});
export type ScenarioMeta = typeof ScenarioMetaSchema.Type;

export const TabKindSchema = Schema.Literals(["stream", "playground", "sandbox"]);
export type TabKind = typeof TabKindSchema.Type;

export const FrameCapSchema = Schema.Literals(["raf", "uncapped"]);
export type FrameCap = typeof FrameCapSchema.Type;

export const DeadlineModeSchema = Schema.Literals(["raw-delta", "wait"]);
export type DeadlineMode = typeof DeadlineModeSchema.Type;

export const SparksSchema = Schema.Literals(["fire", "off"]);
export type Sparks = typeof SparksSchema.Type;

export const GlassSchema = Schema.Literals(["frosted", "liquid", "clear"]);
export type Glass = typeof GlassSchema.Type;

export const WorkbenchPropsSchema = Schema.Struct({
  title: Schema.String,
  scenarios: Schema.Array(ScenarioMetaSchema),
  themes: Schema.Array(Schema.String),
});
export type WorkbenchProps = typeof WorkbenchPropsSchema.Type;

export const WorkbenchModel = Schema.Struct({
  title: Schema.String,
  scenarios: Schema.Array(ScenarioMetaSchema),
  themes: Schema.Array(Schema.String),
  tab: TabKindSchema,
  scenario: Schema.String,
  theme: Schema.String,
  depth: Schema.Literals(["truecolor", "256", "16"]),
  tps: Schema.Number,
  loop: Schema.Boolean,
  layout: Schema.Literals(["split", "zero", "fast"]),
  frameCap: FrameCapSchema,
  deadlineMode: DeadlineModeSchema,
  budgetUs: Schema.Number,
  simLagUs: Schema.Number,
  backdrop: Schema.Number,
  sparks: SparksSchema,
  glass: GlassSchema,
  optionsOpen: Schema.Boolean,
  paused: Schema.Boolean,
  cols: Schema.Number,
  rows: Schema.Number,
  sandboxBooted: Schema.Boolean,
  sandboxBootId: Schema.Number,
  sandboxStatus: Schema.String,
  sandboxReady: Schema.Boolean,
  openSelect: Schema.NullOr(Schema.String),
  tuneOpen: Schema.Boolean,
  paletteOpen: Schema.Boolean,
  paletteQuery: Schema.String,
  flickerDrawerSide: Schema.NullOr(Schema.String),
});
export type WorkbenchModelType = typeof WorkbenchModel.Type;

export const WorkbenchMsg = UiSchema.TaggedEnum({
  SetTab: { tab: TabKindSchema },
  SetScenario: { scenario: Schema.String },
  SetTheme: { theme: Schema.String },
  SetDepth: { depth: Schema.Literals(["truecolor", "256", "16"]) },
  SetTps: { tps: Schema.Number },
  SetLoop: { loop: Schema.Boolean },
  SetLayout: { layout: Schema.Literals(["split", "zero", "fast"]) },
  SetFrameCap: { frameCap: FrameCapSchema },
  SetDeadlineMode: { deadlineMode: DeadlineModeSchema },
  SetBudgetUs: { budgetUs: Schema.Number },
  SetSimLagUs: { simLagUs: Schema.Number },
  ToggleTune: {},
  CloseTune: {},
  SetBackdrop: { backdrop: Schema.Number },
  SetSparks: { sparks: SparksSchema },
  SetGlass: { glass: GlassSchema },
  ToggleOptions: {},
  RestartStream: {},
  TogglePause: {},
  PlaybackEnded: {},
  SeekMs: { targetMs: Schema.Number },
  StepMs: { deltaMs: Schema.Number },
  ResizedStream: { cols: Schema.Number, rows: Schema.Number },
  SetOpenSelect: { key: Schema.NullOr(Schema.String) },
  OpenPalette: {},
  ClosePalette: {},
  SetPaletteQuery: { query: Schema.String },
  OpenFlickerDrawer: { side: Schema.String },
  CloseFlickerDrawer: {},
  BootSandbox: {},
  RestartSandbox: {},
  SandboxStatusUpdated: { status: Schema.String, ready: Schema.Boolean },
  RunSandboxCmd: { cmd: Schema.String },
  ExportCast: {},
});
export type WorkbenchMsgType = typeof WorkbenchMsg.Type;
