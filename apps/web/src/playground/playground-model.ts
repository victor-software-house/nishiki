import { UiSchema } from "@effect/ui";
import { Schema } from "effect";
import { PersistedSchema, STREAM_SPEEDS } from "@/playground/persistence";
import { StatusFactsSchema } from "@/playground/status-bar";
import { LanguageEntrySchema, ThemeEntrySchema, TokenInfoSchema } from "@/wasm/nishiki-wasm";

export const RenderModeSchema = Schema.Literals(["html", "highlight-api"]);
export const StabilitySchema = Schema.Literals(["fast", "balanced", "zero-flicker"]);
export const StreamSpeedSchema = Schema.Literals(STREAM_SPEEDS);

/** The toolbar popups, of which at most one is open. */
export const PlaygroundControlSchema = Schema.Literals(["language", "theme", "speed", "stability"]);
export type PlaygroundControl = typeof PlaygroundControlSchema.Type;

/** The toolbar and status bar buttons that carry a tooltip. */
export const PlaygroundTipSchema = Schema.Literals([
  "stream",
  "render",
  "import",
  "inspector",
  "wrap",
  "close-inspector",
  "status-renderer",
]);
export type PlaygroundTip = typeof PlaygroundTipSchema.Type;

/** A token the inspector shows, with the theme facts its panel needs. */
export const InspectedTokenSchema = Schema.Struct({
  lineIdx: Schema.Number,
  text: Schema.String,
  token: TokenInfoSchema,
  themeBg: Schema.String,
  themeName: Schema.String,
  themeScheme: Schema.String,
});
export type InspectedToken = typeof InspectedTokenSchema.Type;

export const PlaygroundCatalogSchema = Schema.Struct({
  languages: Schema.Array(LanguageEntrySchema),
  themes: Schema.Array(ThemeEntrySchema),
});
export type PlaygroundCatalog = typeof PlaygroundCatalogSchema.Type;

export const PlaygroundPanelProps = Schema.Struct({});

export const PlaygroundPanelModel = Schema.Struct({
  restored: Schema.Boolean,
  sampleId: Schema.String,
  filename: Schema.String,
  language: Schema.String,
  theme: Schema.String,
  renderMode: RenderModeSchema,
  stability: StabilitySchema,
  code: Schema.String,
  wrap: Schema.Boolean,
  speedTps: StreamSpeedSchema,
  streaming: Schema.Boolean,
  inspectorOpen: Schema.Boolean,
  savedInspectorOpen: Schema.Boolean,
  inspectorWidth: Schema.Number,
  compact: Schema.Boolean,
  settingsOpen: Schema.Boolean,
  openControl: Schema.NullOr(PlaygroundControlSchema),
  languageQuery: Schema.String,
  themeQuery: Schema.String,
  tip: Schema.NullOr(PlaygroundTipSchema),
  caretToken: Schema.NullOr(InspectedTokenSchema),
  hoverToken: Schema.NullOr(InspectedTokenSchema),
  previewToken: Schema.NullOr(InspectedTokenSchema),
  catalog: Schema.NullOr(PlaygroundCatalogSchema),
  facts: Schema.NullOr(StatusFactsSchema),
  badge: Schema.String,
  notice: Schema.String,
  highlightApiSupported: Schema.Boolean,
});
export type PlaygroundPanelModel = typeof PlaygroundPanelModel.Type;

export const PlaygroundPanelMessage = UiSchema.TaggedEnum({
  CompletedLoadPlaygroundState: {
    saved: Schema.NullOr(PersistedSchema),
    highlightApiSupported: Schema.Boolean,
  },
  LoadedCatalog: { catalog: PlaygroundCatalogSchema },
  FailedLoadWasm: { reason: Schema.String },
  ClickedSample: { sampleId: Schema.String },
  RequestedOpenControl: { control: PlaygroundControlSchema },
  RequestedCloseControl: { control: PlaygroundControlSchema },
  ChangedLanguageQuery: { query: Schema.String },
  ChangedThemeQuery: { query: Schema.String },
  PickedLanguage: { language: Schema.String },
  PickedTheme: { theme: Schema.String },
  PickedSpeed: { speedTps: StreamSpeedSchema },
  PickedStability: { stability: StabilitySchema },
  RequestedOpenTooltip: { tip: PlaygroundTipSchema },
  RequestedCloseTooltip: { tip: PlaygroundTipSchema },
  ClickedStream: {},
  ClickedWrap: {},
  ClickedRenderMode: {},
  ClickedStatusRenderer: {},
  ClickedImport: {},
  ChoseImportFiles: { files: Schema.Array(Schema.instanceOf(File)) },
  DroppedImportFile: { file: Schema.instanceOf(File) },
  SucceededImportPlaygroundJson: {
    kind: Schema.Literals(["grammar", "theme"]),
    name: Schema.String,
    catalog: PlaygroundCatalogSchema,
  },
  FailedImportPlaygroundJson: { notice: Schema.String },
  ClickedSettings: {},
  ClosedSettings: {},
  ClickedToggleInspector: {},
  ClickedCloseInspector: {},
  PressedInspectorEscape: {},
  EditedCode: { code: Schema.String },
  SelectedEditorToken: { token: Schema.NullOr(InspectedTokenSchema) },
  MovedEditorCaret: { token: Schema.NullOr(InspectedTokenSchema) },
  HoveredEditorToken: { token: Schema.NullOr(InspectedTokenSchema) },
  CompletedHighlight: {
    facts: StatusFactsSchema,
    badge: Schema.String,
    preview: Schema.NullOr(InspectedTokenSchema),
  },
  FinishedStreaming: {},
  MovedSplitter: { width: Schema.Number },
  ResizedPlaygroundBody: { compact: Schema.Boolean },
});
export type PlaygroundPanelMessage = typeof PlaygroundPanelMessage.Type;
