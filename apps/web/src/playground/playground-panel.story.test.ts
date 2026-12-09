import { Component } from "@effect/ui";
import { Story } from "@effect/ui/testing";
import { assert, describe, it } from "@effect/vitest";
import { Effect } from "effect";
import {
  ImportPlaygroundJson,
  LoadPlaygroundState,
  persistedOf,
  SavePlaygroundState,
} from "@/playground/playground-commands";
import { PlaygroundPanelMessage as M } from "@/playground/playground-model";
import { PlaygroundPanelNoDeps } from "@/playground/playground-panel";
import { PUB_TOKEN } from "@/playground/testdata/inspected-token";

const loaded = (highlightApiSupported: boolean) =>
  M.CompletedLoadPlaygroundState({ saved: null, highlightApiSupported });

describe("PlaygroundPanel Story", () => {
  it.effect("restores the defaults and picks the Highlight API when the browser has it", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(PlaygroundPanelNoDeps, {});
      assert.isFalse(s.model.restored);
      s.expectExact(LoadPlaygroundState.make()).resolve(LoadPlaygroundState, loaded(true));
      assert.isTrue(s.model.restored);
      assert.strictEqual(s.model.renderMode, "highlight-api");
      assert.isTrue(s.model.wrap);
      assert.isTrue(s.model.inspectorOpen);
      assert.strictEqual(s.model.inspectorWidth, 300);
    }),
  );

  it.effect("a pick closes its combobox and saves the state", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(PlaygroundPanelNoDeps, {});
      s.resolve(LoadPlaygroundState, loaded(false));

      s.send(M.RequestedOpenControl({ control: "theme" }));
      assert.strictEqual(s.model.openControl, "theme");
      s.send(M.ChangedThemeQuery({ query: "tokyo" }));
      assert.strictEqual(s.model.themeQuery, "tokyo");
      s.send(M.PickedTheme({ theme: "tokyo-night" }));
      assert.isNull(s.model.openControl);
      assert.strictEqual(s.model.theme, "tokyo-night");
      s.expectExact(SavePlaygroundState.make({ state: persistedOf(s.model) })).resolve(
        SavePlaygroundState,
        Component.noop,
      );
    }),
  );

  it.effect("closing the inspector clears the caret and hover tokens", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(PlaygroundPanelNoDeps, {});
      s.resolve(LoadPlaygroundState, loaded(false));

      s.send(M.MovedEditorCaret({ token: PUB_TOKEN }));
      s.send(M.HoveredEditorToken({ token: PUB_TOKEN }));
      assert.deepStrictEqual(s.model.caretToken, PUB_TOKEN);
      assert.deepStrictEqual(s.model.hoverToken, PUB_TOKEN);

      s.send(M.ClickedCloseInspector());
      s.resolve(SavePlaygroundState, Component.noop);
      assert.isFalse(s.model.inspectorOpen);
      assert.isFalse(s.model.savedInspectorOpen);
      assert.isNull(s.model.caretToken);
      assert.isNull(s.model.hoverToken);
    }),
  );

  it.effect("opening the inspector dismisses the toggle's tooltip and refuses a late open", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(PlaygroundPanelNoDeps, {});
      s.resolve(LoadPlaygroundState, loaded(false));
      s.send(M.ClickedCloseInspector());
      s.resolve(SavePlaygroundState, Component.noop);

      s.send(M.RequestedOpenTooltip({ tip: "inspector" }));
      assert.strictEqual(s.model.tip, "inspector");
      s.send(M.ClickedToggleInspector());
      s.resolve(SavePlaygroundState, Component.noop);
      assert.isTrue(s.model.inspectorOpen);
      assert.isNull(s.model.tip);

      s.send(M.RequestedOpenTooltip({ tip: "inspector" }));
      assert.isNull(s.model.tip);
      s.send(M.RequestedOpenTooltip({ tip: "wrap" }));
      assert.strictEqual(s.model.tip, "wrap");
    }),
  );

  it.effect(
    "closing the inspector dismisses its close button's tooltip and refuses a late open",
    () =>
      Effect.gen(function* () {
        const s = yield* Story.make(PlaygroundPanelNoDeps, {});
        s.resolve(LoadPlaygroundState, loaded(false));

        s.send(M.RequestedOpenTooltip({ tip: "close-inspector" }));
        assert.strictEqual(s.model.tip, "close-inspector");
        s.send(M.ClickedCloseInspector());
        s.resolve(SavePlaygroundState, Component.noop);
        assert.isFalse(s.model.inspectorOpen);
        assert.isNull(s.model.tip);

        s.send(M.RequestedOpenTooltip({ tip: "close-inspector" }));
        assert.isNull(s.model.tip);
      }),
  );

  it.effect("a switch to the drawer and back dismisses the tooltip of the hidden control", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(PlaygroundPanelNoDeps, {});
      s.resolve(LoadPlaygroundState, loaded(false));

      s.send(M.RequestedOpenTooltip({ tip: "close-inspector" }));
      s.send(M.ResizedPlaygroundBody({ compact: true }));
      assert.isFalse(s.model.inspectorOpen);
      assert.isNull(s.model.tip);

      s.send(M.RequestedOpenTooltip({ tip: "inspector" }));
      assert.strictEqual(s.model.tip, "inspector");
      s.send(M.ResizedPlaygroundBody({ compact: false }));
      assert.isTrue(s.model.inspectorOpen);
      assert.isNull(s.model.tip);
    }),
  );

  it.effect("a selection reopens a closed inspector, and a caret move or hover never does", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(PlaygroundPanelNoDeps, {});
      s.resolve(LoadPlaygroundState, loaded(false));
      s.send(M.ClickedToggleInspector());
      s.resolve(SavePlaygroundState, Component.noop);
      assert.isFalse(s.model.inspectorOpen);

      s.send(M.HoveredEditorToken({ token: PUB_TOKEN }));
      s.send(M.MovedEditorCaret({ token: PUB_TOKEN }));
      assert.isFalse(s.model.inspectorOpen);
      assert.isNull(s.model.caretToken);
      assert.isNull(s.model.hoverToken);

      s.send(M.SelectedEditorToken({ token: PUB_TOKEN }));
      s.resolve(SavePlaygroundState, Component.noop);
      assert.isTrue(s.model.inspectorOpen);
      assert.isTrue(s.model.savedInspectorOpen);
      assert.deepStrictEqual(s.model.caretToken, PUB_TOKEN);
    }),
  );

  it.effect("the compact drawer closes on Escape and leaves the saved state alone", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(PlaygroundPanelNoDeps, {});
      s.resolve(LoadPlaygroundState, loaded(false));

      s.send(M.PressedInspectorEscape());
      assert.isTrue(s.model.inspectorOpen);

      s.send(M.ResizedPlaygroundBody({ compact: true }));
      assert.isFalse(s.model.inspectorOpen);
      s.send(M.ClickedToggleInspector());
      s.resolve(SavePlaygroundState, Component.noop);
      assert.isTrue(s.model.inspectorOpen);

      s.send(M.PressedInspectorEscape());
      s.resolve(SavePlaygroundState, Component.noop);
      assert.isFalse(s.model.inspectorOpen);
      assert.isTrue(s.model.savedInspectorOpen);

      s.send(M.ResizedPlaygroundBody({ compact: false }));
      assert.isTrue(s.model.inspectorOpen);
    }),
  );

  it.effect("the renderer switch shows a notice when the Highlight API is missing", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(PlaygroundPanelNoDeps, {});
      s.resolve(LoadPlaygroundState, loaded(false));
      assert.strictEqual(s.model.renderMode, "html");

      s.send(M.ClickedRenderMode());
      assert.strictEqual(s.model.renderMode, "html");
      assert.strictEqual(s.model.notice, "CSS Custom Highlight API unsupported in this browser");
    }),
  );

  it.effect("an imported grammar becomes the language and an error becomes the notice", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(PlaygroundPanelNoDeps, {});
      s.resolve(LoadPlaygroundState, loaded(false));
      const file = new File(["{}"], "lox.json", { type: "application/json" });

      s.send(M.ChoseImportFiles({ files: [file] }));
      s.expectExact(ImportPlaygroundJson.make({ file })).resolve(
        ImportPlaygroundJson,
        M.SucceededImportPlaygroundJson({
          kind: "grammar",
          name: "lox",
          catalog: { languages: [], themes: [] },
        }),
      );
      s.resolve(SavePlaygroundState, Component.noop);
      assert.strictEqual(s.model.language, "lox");
      assert.strictEqual(s.model.notice, "Loaded grammar: lox");

      s.send(M.DroppedImportFile({ file }));
      s.resolve(
        ImportPlaygroundJson,
        M.FailedImportPlaygroundJson({ notice: "Invalid JSON: lox.json" }),
      );
      assert.strictEqual(s.model.notice, "Invalid JSON: lox.json");
    }),
  );

  it.effect("a splitter move saves the width", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(PlaygroundPanelNoDeps, {});
      s.resolve(LoadPlaygroundState, loaded(false));

      s.send(M.MovedSplitter({ width: 364 }));
      assert.strictEqual(s.model.inspectorWidth, 364);
      s.expectExact(SavePlaygroundState.make({ state: persistedOf(s.model) })).resolve(
        SavePlaygroundState,
        Component.noop,
      );
    }),
  );
});
