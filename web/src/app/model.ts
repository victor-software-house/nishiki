import { UiSchema } from "@effect/ui";
import { Schema } from "effect";

export const ScenarioMetaSchema = Schema.Struct({
  id: Schema.String,
  group: Schema.Literals(["corpus", "probe"]),
  label: Schema.String,
});
export type ScenarioMeta = typeof ScenarioMetaSchema.Type;

export const TabKindSchema = Schema.Literals(["playground", "stream", "sandbox", "pty"]);
export type TabKind = typeof TabKindSchema.Type;

export const ServerConfigSchema = Schema.Struct({
  title: Schema.String,
  serverMode: Schema.Literals(["local", "static"]),
  hasPty: Schema.Boolean,
  ptyLabel: Schema.String,
  scenarios: Schema.Array(ScenarioMetaSchema),
  themes: Schema.Array(Schema.String),
});
export type ServerConfig = typeof ServerConfigSchema.Type;

export const HudModelSchema = Schema.Struct({
  pass: Schema.Number,
  frameIdx: Schema.Number,
  frameCount: Schema.Number,
  chunks: Schema.Number,
  totalChunks: Schema.Number,
  bytes: Schema.Number,
  totalBytes: Schema.Number,
  elapsedMs: Schema.Number,
  totalDurationMs: Schema.Number,
  fastMibS: Schema.Number,
  fastChunksS: Schema.Number,
  fastP99Us: Schema.Number,
  fastFlickers: Schema.Number,
  fastAnsiBytes: Schema.Number,
  zeroMibS: Schema.Number,
  zeroChunksS: Schema.Number,
  zeroP99Us: Schema.Number,
  zeroFlickers: Schema.Number,
  zeroAnsiBytes: Schema.Number,
});
export type HudModel = typeof HudModelSchema.Type;

export const WorkbenchModel = Schema.Struct({
  title: Schema.String,
  serverMode: Schema.Literals(["local", "static"]),
  hasPty: Schema.Boolean,
  ptyLabel: Schema.String,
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
  runId: Schema.Number,
  ptyRunId: Schema.Number,
  ptyAltScreen: Schema.Boolean,
  ptyMouseTracking: Schema.Boolean,
  sandboxBooted: Schema.Boolean,
  sandboxBootId: Schema.Number,
  sandboxStatus: Schema.String,
  sandboxReady: Schema.Boolean,
  openSelect: Schema.NullOr(Schema.String),
  paletteOpen: Schema.Boolean,
  paletteQuery: Schema.String,
  flickerDrawerSide: Schema.NullOr(Schema.String),
  hud: HudModelSchema,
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
  HudUpdated: { hud: HudModelSchema },
  ResizedStream: { cols: Schema.Number, rows: Schema.Number },
  SetOpenSelect: { key: Schema.NullOr(Schema.String) },
  OpenPalette: {},
  ClosePalette: {},
  SetPaletteQuery: { query: Schema.String },
  OpenFlickerDrawer: { side: Schema.String },
  CloseFlickerDrawer: {},
  RestartPty: {},
  PtyModeUpdated: { altScreen: Schema.Boolean, mouseTracking: Schema.Boolean },
  BootSandbox: {},
  RestartSandbox: {},
  SandboxStatusUpdated: { status: Schema.String, ready: Schema.Boolean },
  RunSandboxCmd: { cmd: Schema.String },
  ExportCast: {},
});
export type WorkbenchMsgType = typeof WorkbenchMsg.Type;

export const INITIAL_HUD: HudModel = {
  pass: 1,
  frameIdx: 0,
  frameCount: 0,
  chunks: 0,
  totalChunks: 0,
  bytes: 0,
  totalBytes: 0,
  elapsedMs: 0,
  totalDurationMs: 0,
  fastMibS: 0,
  fastChunksS: 0,
  fastP99Us: 0,
  fastFlickers: 0,
  fastAnsiBytes: 0,
  zeroMibS: 0,
  zeroChunksS: 0,
  zeroP99Us: 0,
  zeroFlickers: 0,
  zeroAnsiBytes: 0,
};
