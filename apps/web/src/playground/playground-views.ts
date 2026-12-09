import type { Html } from "@effect/ui/html";
import { TooltipProvider } from "@effect/ui-kit";
import type { ComboboxOption } from "@/components/fluid-combobox";
import { FluidCombobox } from "@/components/fluid-combobox";
import { FluidIconButton, FluidTooltip } from "@/components/fluid-tooltip";
import { FluidSelect } from "@/components/ui";
import { INSPECTOR_ID, shortSampleLabel } from "@/playground/inspector";
import { STREAM_SPEEDS } from "@/playground/persistence";
import { PlaygroundPanelMessage } from "@/playground/playground-model";
import type {
  PlaygroundCatalog,
  PlaygroundControl,
  PlaygroundPanelModel,
  PlaygroundTip,
} from "@/playground/playground-model";
import { MountSampleStripScroll } from "@/playground/sample-strip-mount";
import { PLAYGROUND_SAMPLES } from "@/playground/samples";
import { rendererIndicator, statusFactsText } from "@/playground/status-bar";
import {
  matchLanguages,
  matchThemes,
  speedFromValue,
  speedLabel,
  STABILITY_OPTIONS,
  stabilityFromValue,
} from "@/playground/toolbar";
import type { LanguageEntry, ThemeEntry } from "@/wasm/nishiki-wasm";

type H = Html.H<PlaygroundPanelMessage>;
const M = PlaygroundPanelMessage;

const AUTO_OPTION: ComboboxOption = { value: "auto", label: "Auto" };

function languageOption(language: LanguageEntry): ComboboxOption {
  return language.tier === "compiled"
    ? { value: language.id, label: language.id }
    : { value: language.id, label: language.id, hint: language.tier };
}

function themeOption(theme: ThemeEntry): ComboboxOption {
  return {
    value: theme.name,
    label: theme.name,
    group: theme.scheme === "dark" ? "Dark" : "Light",
    swatches: [theme.fg, ...theme.swatches],
  };
}

/** Every option of a combobox, and the ones that match its query. */
export interface ComboboxOptions {
  readonly items: ReadonlyArray<ComboboxOption>;
  readonly filtered: ReadonlyArray<ComboboxOption>;
}

/** The language options, all and filtered: Auto first, then each language by id. */
export function languageOptions(
  catalog: PlaygroundCatalog | null,
  current: string,
  query: string,
): ComboboxOptions {
  if (catalog === null) {
    const only =
      current === "auto" ? [AUTO_OPTION] : [AUTO_OPTION, { value: current, label: current }];
    return { items: only, filtered: only };
  }
  const q = query.trim().toLowerCase();
  const autoMatches = q === "" || "auto".includes(q);
  return {
    items: [AUTO_OPTION, ...catalog.languages.map(languageOption)],
    filtered: [
      ...(autoMatches ? [AUTO_OPTION] : []),
      ...matchLanguages(catalog.languages, query).map(languageOption),
    ],
  };
}

/** The theme options, all and filtered: the dark themes, then the light ones. */
export function themeOptions(
  catalog: PlaygroundCatalog | null,
  current: string,
  query: string,
): ComboboxOptions {
  if (catalog === null) {
    const only = [{ value: current, label: current }];
    return { items: only, filtered: only };
  }
  const ordered = [
    ...catalog.themes.filter((t) => t.scheme === "dark"),
    ...catalog.themes.filter((t) => t.scheme === "light"),
  ];
  return {
    items: ordered.map(themeOption),
    filtered: matchThemes(ordered, query).map(themeOption),
  };
}

function openChange(control: PlaygroundControl) {
  return (open: boolean) =>
    open ? M.RequestedOpenControl({ control }) : M.RequestedCloseControl({ control });
}

function tipProps(model: PlaygroundPanelModel, tip: PlaygroundTip) {
  return {
    key: `tip-${tip}`,
    open: model.tip === tip,
    onOpen: M.RequestedOpenTooltip({ tip }),
    onClose: M.RequestedCloseTooltip({ tip }),
  };
}

/**
 * The playground's one-row toolbar.
 *
 * The left group picks the language and the theme, each with its search inside its popup.
 * The right group contains the stream controls, renderer toggle, JSON import, and inspector toggle.
 */
export function Toolbar(h: H, model: PlaygroundPanelModel) {
  const languages = languageOptions(model.catalog, model.language, model.languageQuery);
  const themes = themeOptions(model.catalog, model.theme, model.themeQuery);
  return TooltipProvider(h, {
    key: "toolbar-tips",
    props: {},
    view: () =>
      h.div.class("nk-pg-toolbar cv").children(
        h.div.class("nk-pg-group").children(
          FluidCombobox(h, {
            key: "pg-language",
            label: "Language",
            value: model.language,
            open: model.openControl === "language",
            query: model.languageQuery,
            items: languages.items,
            filtered: languages.filtered,
            placeholder: "Search languages",
            emptyText: `No language matches “${model.languageQuery.trim()}”`,
            onOpen: M.RequestedOpenControl({ control: "language" }),
            onClose: M.RequestedCloseControl({ control: "language" }),
            onQuery: (query) => M.ChangedLanguageQuery({ query }),
            onPick: (language) => M.PickedLanguage({ language }),
          }),
          h.span.class("nk-pg-divider").attr("aria-hidden", "true"),
          FluidCombobox(h, {
            key: "pg-theme",
            label: "Theme",
            value: model.theme,
            open: model.openControl === "theme",
            query: model.themeQuery,
            items: themes.items,
            filtered: themes.filtered,
            placeholder: "Search themes",
            emptyText: `No theme matches “${model.themeQuery.trim()}”`,
            onOpen: M.RequestedOpenControl({ control: "theme" }),
            onClose: M.RequestedCloseControl({ control: "theme" }),
            onQuery: (query) => M.ChangedThemeQuery({ query }),
            onPick: (theme) => M.PickedTheme({ theme }),
          }),
        ),
        h.div.class("nk-pg-group").children(
          h.div.class("nk-pg-cluster").children(
            FluidIconButton(h, {
              ...tipProps(model, "stream"),
              label: model.streaming ? "Stop streaming" : "Stream code",
              icons: ["ic-play", "ic-stop"],
              className: "nk-pg-stream",
              state: { on: model.streaming },
              onPress: M.ClickedStream(),
            }),
            FluidSelect(h, {
              key: "pg-speed",
              label: "Stream speed",
              hideLabel: true,
              value: String(model.speedTps),
              open: model.openControl === "speed",
              items: STREAM_SPEEDS.map((tps) => ({ value: String(tps), label: speedLabel(tps) })),
              onOpenChange: openChange("speed"),
              onPick: (value) =>
                M.PickedSpeed({ speedTps: speedFromValue(value) ?? model.speedTps }),
            }),
            FluidSelect(h, {
              key: "pg-stability",
              label: "Streaming stability",
              hideLabel: true,
              value: model.stability,
              open: model.openControl === "stability",
              items: STABILITY_OPTIONS,
              onOpenChange: openChange("stability"),
              onPick: (value) =>
                M.PickedStability({ stability: stabilityFromValue(value) ?? model.stability }),
            }),
          ),
          h.span.class("nk-pg-divider").attr("aria-hidden", "true"),
          FluidIconButton(h, {
            ...tipProps(model, "render"),
            label: "CSS Custom Highlight API",
            icons: ["ic-highlight", "ic-tags"],
            state: { pressed: model.renderMode === "highlight-api" },
            onPress: M.ClickedRenderMode(),
          }),
          FluidIconButton(h, {
            ...tipProps(model, "import"),
            label: "Import VS Code theme or TextMate grammar (.json)",
            icons: ["ic-import"],
            onPress: M.ClickedImport(),
          }),
          FluidIconButton(h, {
            ...tipProps(model, "inspector"),
            label: model.inspectorOpen ? "Hide token inspector" : "Show token inspector",
            icons: ["ic-panel-right"],
            state: { expanded: model.inspectorOpen, controls: INSPECTOR_ID },
            attrs: { "data-inspector-toggle": "" },
            onPress: M.ClickedToggleInspector(),
          }),
        ),
      ),
  });
}

/** One tab per sample, with an underline under the active one. */
export function SampleStrip(h: H, model: PlaygroundPanelModel) {
  return h.div
    .class("nk-pg-samples cv")
    .onMount(MountSampleStripScroll({ sampleId: model.sampleId }))
    .children(
      ...PLAYGROUND_SAMPLES.map((sample) =>
        h.button
          .key(sample.id)
          .class("nk-sample-tab")
          .attrs({
            type: "button",
            title: sample.label,
            "aria-pressed": sample.id === model.sampleId ? "true" : "false",
            "data-active": sample.id === model.sampleId ? "true" : "false",
          })
          .on("click", M.ClickedSample({ sampleId: sample.id }))
          .children(shortSampleLabel(sample.label)),
      ),
    );
}

/** The 28 px status bar: the language and its engine, the timing, the counts and the renderer. */
export function StatusBar(h: H, model: PlaygroundPanelModel) {
  const facts = model.facts;
  if (facts === null) {
    return h.footer
      .class("nk-pg-status cv")
      .children(h.div.class("nk-pg-status-facts").children(h.span.children(model.badge)));
  }
  const text = statusFactsText(facts);
  const indicator = rendererIndicator(facts.renderer, facts.spanCount, model.highlightApiSupported);
  return h.footer.class("nk-pg-status cv").children(
    h.div
      .class("nk-pg-status-facts")
      .children(
        h.span.class("nk-pg-status-lang").children(text.language),
        h.span.class("nk-pg-status-value").children(text.timing),
        h.span.children(text.counts),
      ),
    FluidTooltip(h, {
      ...tipProps(model, "status-renderer"),
      label: indicator.title,
      side: "top",
      className: "nk-pg-status-mode",
      attrs: { "data-renderer": facts.renderer },
      onPress: M.ClickedStatusRenderer(),
      content: [
        h.span.class("nk-pg-status-dot").attr("aria-hidden", "true"),
        h.span.children(indicator.text),
      ],
    }),
  );
}
