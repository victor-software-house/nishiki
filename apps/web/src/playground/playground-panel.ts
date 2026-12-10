import { Component, Mount } from "@effect/ui";
import { TooltipProvider } from "@effect/ui-kit";
import { Html, HtmlFiles } from "@effect/ui/html";
import { FluidIconButton } from "@/components/fluid-tooltip";
import { MountPlaygroundEditor } from "@/playground/editor-mount";
import { INSPECTOR_ID } from "@/playground/inspector";
import { INSPECTOR_MIN_PX } from "@/playground/inspector-dock";
import { InspectorPanel } from "@/playground/inspector-view";
import { DEFAULT_LAYOUT, layoutOf } from "@/playground/persistence";
import {
  ImportPlaygroundJson,
  LoadPlaygroundState,
  PlaygroundCommandsLive,
  persistedOf,
  SavePlaygroundState,
} from "@/playground/playground-commands";
import {
  PlaygroundPanelMessage,
  PlaygroundPanelModel,
  PlaygroundPanelProps,
} from "@/playground/playground-model";
import {
  QuickActions,
  SampleStrip,
  SheetScrim,
  StatusBar,
  Toolbar,
} from "@/playground/playground-views";
import { PLAYGROUND_SAMPLES } from "@/playground/samples";
import { MountInspectorSplitter } from "@/playground/splitter-mount";
import { statusFactsText } from "@/playground/status-bar";

const M = PlaygroundPanelMessage;
const DEFAULT_THEME = "github-dark-default";
const FIRST_SAMPLE = PLAYGROUND_SAMPLES[0];

/** The Model before the saved state loads: the first sample, Auto, and the default layout. */
export const INITIAL_PLAYGROUND: PlaygroundPanelModel = {
  restored: false,
  sampleId: FIRST_SAMPLE?.id ?? "markdown-llm",
  filename: FIRST_SAMPLE?.filename ?? "reply.md",
  language: "auto",
  theme: DEFAULT_THEME,
  renderMode: "highlight-api",
  stability: "zero-flicker",
  code: FIRST_SAMPLE?.code ?? "",
  wrap: DEFAULT_LAYOUT.wrap,
  speedTps: DEFAULT_LAYOUT.speedTps,
  streaming: false,
  inspectorOpen: DEFAULT_LAYOUT.inspectorOpen,
  savedInspectorOpen: DEFAULT_LAYOUT.inspectorOpen,
  inspectorWidth: DEFAULT_LAYOUT.inspectorWidth,
  compact: false,
  settingsOpen: false,
  openControl: null,
  languageQuery: "",
  themeQuery: "",
  tip: null,
  caretToken: null,
  hoverToken: null,
  previewToken: null,
  catalog: null,
  facts: null,
  badge: "Loading nishiki.wasm…",
  notice: "",
  highlightApiSupported: false,
};

const PlaygroundPanelDef = Html.component({
  name: "PlaygroundPanel",
  props: PlaygroundPanelProps,
  model: PlaygroundPanelModel,
  message: PlaygroundPanelMessage,
  restore: (model) => ({
    ...model,
    streaming: false,
    settingsOpen: false,
    openControl: null,
    tip: null,
    caretToken: null,
    hoverToken: null,
  }),
});

/**
 * The editor's header buttons: Wrap lines, then the inspector toggle at its right.
 *
 * The toggle's slot is inert while the inspector is open.
 * Its slot then collapses to nothing, so Wrap lines sits at the right edge.
 * Closing the inspector opens the slot and Wrap lines glides left to make room.
 */
function EditorActions(h: Html.H<PlaygroundPanelMessage>, model: PlaygroundPanelModel) {
  return TooltipProvider(h, {
    key: "editor-tips",
    props: {},
    view: () =>
      h.div.class("nk-pg-editor-actions").children(
        FluidIconButton(h, {
          key: "tip-wrap",
          label: "Wrap lines",
          open: model.tip === "wrap",
          onOpen: M.RequestedOpenTooltip({ tip: "wrap" }),
          onClose: M.RequestedCloseTooltip({ tip: "wrap" }),
          onPress: M.ClickedWrap(),
          icons: ["ic-wrap"],
          state: { pressed: model.wrap },
        }),
        h.span
          .class("nk-pg-reveal")
          .attr("inert", model.inspectorOpen ? "" : undefined)
          .children(
            FluidIconButton(h, {
              key: "tip-inspector",
              label: "Show token inspector",
              open: model.tip === "inspector" && !model.inspectorOpen,
              onOpen: M.RequestedOpenTooltip({ tip: "inspector" }),
              onClose: M.RequestedCloseTooltip({ tip: "inspector" }),
              onPress: M.ClickedToggleInspector(),
              icons: ["ic-panel-right"],
              state: { expanded: model.inspectorOpen, controls: INSPECTOR_ID },
              attrs: { "data-inspector-toggle": "" },
            }),
          ),
      ),
  });
}

function EditorCard(h: Html.H<PlaygroundPanelMessage>, model: PlaygroundPanelModel) {
  return h.section.class("nk-pg-editor").children(
    h.div
      .class("nk-pg-editor-head")
      .children(
        h.span.class("nk-pg-editor-badge").children(model.badge),
        h.span
          .class("nk-pg-editor-facts")
          .children(model.facts === null ? "" : statusFactsText(model.facts).timing),
        h.div
          .class("flex min-w-0 items-center gap-2")
          .children(
            h.span.class("nk-pg-editor-badge").attr("role", "status").children(model.notice),
            EditorActions(h, model),
          ),
      ),
    model.restored
      ? h.div
          .key("editor-host")
          .class("nk-pg-editor-host")
          .onMount(
            MountPlaygroundEditor({
              code: model.code,
              language: model.language,
              theme: model.theme,
              filename: model.filename,
              renderMode: model.renderMode,
              stability: model.stability,
              wrap: model.wrap,
              streaming: model.streaming,
              speedTps: model.speedTps,
              inspectorOpen: model.inspectorOpen,
            }),
          )
      : h.div.key("editor-pending").class("nk-pg-editor-host"),
  );
}

function PlaygroundBody(h: Html.H<PlaygroundPanelMessage>, model: PlaygroundPanelModel) {
  return h.div
    .class("nk-pg-body cv")
    .attr("data-inspect", String(model.inspectorOpen))
    .onMount(
      MountInspectorSplitter({ open: model.inspectorOpen, width: model.inspectorWidth }).pipe(
        Mount.map((report) =>
          report._tag === "Moved"
            ? M.MovedSplitter({ width: report.width })
            : M.ResizedPlaygroundBody({ compact: report.compact }),
        ),
      ),
    )
    .children(
      EditorCard(h, model),
      h.div.class("nk-pg-splitter").attrs({
        role: "separator",
        "aria-orientation": "vertical",
        "aria-label": "Resize token inspector",
        "aria-controls": INSPECTOR_ID,
        "aria-valuemin": String(INSPECTOR_MIN_PX),
        "aria-hidden": model.inspectorOpen ? "false" : "true",
        tabindex: model.inspectorOpen ? "0" : "-1",
        title: "Drag to resize, double-click to reset",
      }),
      InspectorPanel(h, model),
    );
}

/**
 * The playground: the toolbar, the sample strip, the editor beside the token inspector,
 * and the status bar.
 *
 * At 640 px and below the sample tabs share one row with the quick actions,
 * the toolbar becomes the settings sheet, and the inspector becomes a bottom sheet.
 *
 * The saved inspector state is the desktop one.
 * Opening or closing the compact drawer leaves it as it was.
 */
export const PlaygroundPanelNoDeps = PlaygroundPanelDef.make({
  init: ($) => $.set(INITIAL_PLAYGROUND).run(LoadPlaygroundState.make()),

  update: ($, message) => {
    const saved = (fields: Partial<PlaygroundPanelModel>) => {
      const next: PlaygroundPanelModel = { ...$.model, ...fields };
      return $.set(next).run(SavePlaygroundState.make({ state: persistedOf(next) }));
    };
    const tipWithInspector = (open: boolean) =>
      $.model.tip === (open ? "inspector" : "close-inspector") ? null : $.model.tip;
    const closeInspector = () =>
      saved({
        inspectorOpen: false,
        caretToken: null,
        hoverToken: null,
        tip: tipWithInspector(false),
        savedInspectorOpen: $.model.compact ? $.model.savedInspectorOpen : false,
      });
    const openInspector = (fields: Partial<PlaygroundPanelModel>) =>
      saved({
        ...fields,
        inspectorOpen: true,
        tip: tipWithInspector(true),
        savedInspectorOpen: $.model.compact ? $.model.savedInspectorOpen : true,
      });
    const switchRenderer = () =>
      $.model.renderMode === "html" && !$.model.highlightApiSupported
        ? $.evolve({ notice: "CSS Custom Highlight API unsupported in this browser" })
        : saved({
            renderMode: $.model.renderMode === "html" ? "highlight-api" : "html",
            notice: "",
          });

    return M.match(message, {
      CompletedLoadPlaygroundState: ({ saved: state, highlightApiSupported }) => {
        const layout = layoutOf(state);
        const sample = PLAYGROUND_SAMPLES.find((s) => s.id === state?.sampleId) ?? FIRST_SAMPLE;
        return $.evolve({
          restored: true,
          highlightApiSupported,
          sampleId: sample?.id ?? $.model.sampleId,
          filename: sample?.filename ?? $.model.filename,
          language: state?.language ?? $.model.language,
          theme: state?.theme ?? $.model.theme,
          renderMode: state?.renderMode ?? (highlightApiSupported ? "highlight-api" : "html"),
          stability: state?.stability ?? $.model.stability,
          code: state?.code ?? sample?.code ?? $.model.code,
          wrap: layout.wrap,
          speedTps: layout.speedTps,
          savedInspectorOpen: layout.inspectorOpen,
          inspectorOpen: $.model.compact ? false : layout.inspectorOpen,
          inspectorWidth: layout.inspectorWidth,
        });
      },
      LoadedCatalog: ({ catalog }) => $.evolve({ catalog }),
      FailedLoadWasm: ({ reason }) => $.evolve({ badge: `WASM load error: ${reason}` }),
      ClickedSample: ({ sampleId }) => {
        const sample = PLAYGROUND_SAMPLES.find((s) => s.id === sampleId);
        return sample === undefined
          ? $.model
          : saved({
              sampleId,
              filename: sample.filename,
              code: sample.code,
              streaming: false,
              caretToken: null,
              hoverToken: null,
            });
      },
      RequestedOpenControl: ({ control }) => $.evolve({ openControl: control, tip: null }),
      RequestedCloseControl: ({ control }) =>
        $.model.openControl === control ? $.evolve({ openControl: null }) : $.model,
      ChangedLanguageQuery: ({ query }) => $.evolve({ languageQuery: query }),
      ChangedThemeQuery: ({ query }) => $.evolve({ themeQuery: query }),
      PickedLanguage: ({ language }) =>
        saved({ language, openControl: null, streaming: false, caretToken: null }),
      PickedTheme: ({ theme }) => saved({ theme, openControl: null }),
      PickedSpeed: ({ speedTps }) => saved({ speedTps, openControl: null }),
      PickedStability: ({ stability }) => saved({ stability, openControl: null }),
      RequestedOpenTooltip: ({ tip }) =>
        (tip === "inspector" && $.model.inspectorOpen) ||
        (tip === "close-inspector" && !$.model.inspectorOpen)
          ? $.model
          : $.evolve({ tip }),
      RequestedCloseTooltip: ({ tip }) => ($.model.tip === tip ? $.evolve({ tip: null }) : $.model),
      ClickedStream: () => $.evolve({ streaming: !$.model.streaming }),
      ClickedWrap: () => saved({ wrap: !$.model.wrap }),
      ClickedRenderMode: switchRenderer,
      ClickedStatusRenderer: switchRenderer,
      ClickedImport: () =>
        $.run(
          HtmlFiles.pick(({ files }) => M.ChoseImportFiles({ files }), {
            accept: [".json", "application/json"],
          }),
        ),
      ChoseImportFiles: ({ files: [file] }) =>
        file === undefined ? $.model : $.run(ImportPlaygroundJson.make({ file })),
      DroppedImportFile: ({ file }) => $.run(ImportPlaygroundJson.make({ file })),
      SucceededImportPlaygroundJson: ({ kind, name, catalog }) =>
        kind === "grammar"
          ? saved({ language: name, catalog, notice: `Loaded grammar: ${name}` })
          : saved({ theme: name, catalog, notice: `Loaded theme: ${name}` }),
      FailedImportPlaygroundJson: ({ notice }) => $.evolve({ notice }),
      ClickedSettings: () =>
        $.evolve({ settingsOpen: !$.model.settingsOpen, openControl: null, tip: null }),
      ClosedSettings: () => $.evolve({ settingsOpen: false, openControl: null }),
      ClickedToggleInspector: () => ($.model.inspectorOpen ? closeInspector() : openInspector({})),
      ClickedCloseInspector: closeInspector,
      PressedInspectorEscape: () => ($.model.compact ? closeInspector() : $.model),
      EditedCode: ({ code }) => {
        const next: PlaygroundPanelModel = { ...$.model, code };
        return $.set(next).run(
          SavePlaygroundState.make({ state: persistedOf(next), debounceMs: 300 }),
        );
      },
      SelectedEditorToken: ({ token }) =>
        $.model.inspectorOpen
          ? $.evolve({ caretToken: token })
          : openInspector({ caretToken: token }),
      MovedEditorCaret: ({ token }) =>
        $.model.inspectorOpen ? $.evolve({ caretToken: token }) : $.model,
      HoveredEditorToken: ({ token }) =>
        $.model.inspectorOpen ? $.evolve({ hoverToken: token }) : $.model,
      CompletedHighlight: ({ facts, badge, preview }) =>
        $.evolve({ facts, badge, previewToken: preview, hoverToken: null }),
      FinishedStreaming: () => $.evolve({ streaming: false }),
      MovedSplitter: ({ width }) => saved({ inspectorWidth: width }),
      ResizedPlaygroundBody: ({ compact }) => {
        if (compact === $.model.compact) {
          return $.model;
        }
        return compact
          ? $.evolve({
              compact,
              inspectorOpen: false,
              caretToken: null,
              hoverToken: null,
              tip: tipWithInspector(false),
            })
          : $.evolve({
              compact,
              inspectorOpen: $.model.savedInspectorOpen,
              tip: tipWithInspector($.model.savedInspectorOpen),
            });
      },
    });
  },

  view: (h, model) =>
    h.div
      .class("nk-pg-root flex min-h-0 flex-1 flex-col overflow-hidden bg-surface-1")
      .children(
        Toolbar(h, model),
        SampleStrip(h, model),
        QuickActions(h, model),
        SheetScrim(h, model),
        PlaygroundBody(h, model),
        StatusBar(h, model),
      ),
});

export const PlaygroundPanel = PlaygroundPanelNoDeps.pipe(
  Component.provide(PlaygroundCommandsLive),
);
