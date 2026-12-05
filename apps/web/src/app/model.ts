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
  cadence: Schema.Literals(["llm", "steady", "firehose"]),
  durationS: Schema.Number,
  loop: Schema.Boolean,
  layout: Schema.Literals(["split", "zero", "fast"]),
  uiMode: Schema.Literals(["dark", "light"]),
  paused: Schema.Boolean,
  cols: Schema.Number,
  rows: Schema.Number,
  sandboxBooted: Schema.Boolean,
  sandboxBootId: Schema.Number,
  sandboxStatus: Schema.String,
  sandboxReady: Schema.Boolean,
  openSelect: Schema.NullOr(Schema.String),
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
  SetCadence: { cadence: Schema.Literals(["llm", "steady", "firehose"]) },
  SetDuration: { durationS: Schema.Number },
  SetLoop: { loop: Schema.Boolean },
  SetLayout: { layout: Schema.Literals(["split", "zero", "fast"]) },
  ToggleUiMode: {},
  RestartStream: {},
  TogglePause: {},
  PlaybackEnded: {},
  ScrubTo: { frameIdx: Schema.Number },
  StepFrame: { delta: Schema.Number },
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
