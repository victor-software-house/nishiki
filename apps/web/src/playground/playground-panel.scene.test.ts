import { Component } from "@effect/ui";
import { HtmlLocator, HtmlScene } from "@effect/ui/html/testing";
import { Locator } from "@effect/ui/testing";
import { describe, it } from "@effect/vitest";
import { Effect } from "effect";
import { FluidHoverMount } from "@/lib/fluid-hover";
import { MountBottomSheet } from "@/playground/bottom-sheet-mount";
import { MountPlaygroundEditor } from "@/playground/editor-mount";
import { LoadPlaygroundState, SavePlaygroundState } from "@/playground/playground-commands";
import { PlaygroundPanelMessage as M } from "@/playground/playground-model";
import { INITIAL_PLAYGROUND, PlaygroundPanelNoDeps } from "@/playground/playground-panel";
import { MountSampleStripScroll } from "@/playground/sample-strip-mount";
import { MountInspectorSplitter } from "@/playground/splitter-mount";

type Steps = HtmlScene.Steps<typeof PlaygroundPanelNoDeps>;

/** The inspector sheet's mount while the inspector is open or closed. */
const inspectorSheet = (open: boolean) =>
  MountBottomSheet({ open, takesFocus: false, returnTo: "[data-inspector-toggle]" });

/** Acknowledges the popup hover mounts, the sheets, the splitter, and the editor after the load. */
function loadPanel(s: Steps): void {
  s.expectMount(
    MountBottomSheet({ open: false, takesFocus: true, returnTo: "[data-settings-toggle]" }),
  );
  s.expectMount(FluidHoverMount({ scope: "pg-language" }))
    .expectMount(FluidHoverMount({ scope: "pg-theme" }))
    .expectMount(FluidHoverMount({ scope: "pg-speed" }))
    .expectMount(FluidHoverMount({ scope: "pg-stability" }))
    .expectMount(MountSampleStripScroll({ sampleId: INITIAL_PLAYGROUND.sampleId }))
    .expectMount(inspectorSheet(true))
    .expectMount(MountInspectorSplitter({ open: true, width: 300 }));
  s.resolve(
    LoadPlaygroundState,
    M.CompletedLoadPlaygroundState({ saved: null, highlightApiSupported: false }),
  );
  s.expectMount(
    MountPlaygroundEditor({
      code: INITIAL_PLAYGROUND.code,
      language: "auto",
      theme: INITIAL_PLAYGROUND.theme,
      filename: INITIAL_PLAYGROUND.filename,
      renderMode: "html",
      stability: "zero-flicker",
      wrap: true,
      streaming: false,
      speedTps: 150,
      inspectorOpen: true,
    }),
  );
}

const buttonLabelled = (label: string | RegExp) =>
  Locator.and(Locator.tag("button"), Locator.attr("aria-label", label));

describe("PlaygroundPanel HtmlScene", () => {
  it.effect("draws compact comboboxes whose search sits inside the popup", () =>
    Effect.gen(function* () {
      const s = yield* HtmlScene.make(PlaygroundPanelNoDeps, {});
      loadPanel(s);

      s.expect(buttonLabelled("Language")).toHaveText(/^Auto/);
      s.expect(buttonLabelled("Theme")).toExist();
      s.expect(Locator.attr("aria-label", "Search language")).toExist();
      s.expect(Locator.attr("aria-label", "Search theme")).toExist();
      s.expect(buttonLabelled(/^Search/)).toBeAbsent();
    }),
  );

  it.effect("names every toolbar and editor button and marks wrap as pressed by default", () =>
    Effect.gen(function* () {
      const s = yield* HtmlScene.make(PlaygroundPanelNoDeps, {});
      loadPanel(s);

      s.expect(buttonLabelled("Stream code")).toExist();
      s.expect(buttonLabelled("CSS Custom Highlight API")).toHaveAttribute("aria-pressed", "false");
      s.expect(buttonLabelled("Import VS Code theme or TextMate grammar (.json)")).toExist();
      s.expect(buttonLabelled("Wrap lines")).toHaveAttribute("aria-pressed", "true");
      s.expect(HtmlLocator.role("separator", { name: "Resize token inspector" })).toExist();
    }),
  );

  it.effect("the inspector toggle sits beside Wrap lines, inert while the inspector is open", () =>
    Effect.gen(function* () {
      const s = yield* HtmlScene.make(PlaygroundPanelNoDeps, {});
      loadPanel(s);

      s.expect(
        Locator.inside(Locator.className("nk-pg-toolbar"), Locator.attr("data-inspector-toggle")),
      ).toBeAbsent();
      s.expect(
        Locator.inside(
          Locator.className("nk-pg-editor-actions"),
          Locator.attr("data-inspector-toggle"),
        ),
      ).toExist();
      s.expect(buttonLabelled("Show token inspector")).toHaveAttribute("aria-expanded", "true");
      s.expect(Locator.className("nk-pg-reveal")).toHaveAttribute("inert", "");
    }),
  );

  it.effect("the close button hides the inspector and reveals the toggle beside Wrap lines", () =>
    Effect.gen(function* () {
      const s = yield* HtmlScene.make(PlaygroundPanelNoDeps, {});
      loadPanel(s);

      s.click(buttonLabelled("Close token inspector"));
      s.resolve(SavePlaygroundState, Component.noop);
      s.expectMount(inspectorSheet(false));
      s.expectMount(MountInspectorSplitter({ open: false, width: 300 }));
      s.expect(buttonLabelled("Show token inspector")).toHaveAttribute("aria-expanded", "false");
      s.expect(Locator.className("nk-pg-reveal")).toHaveAttribute("inert", false);
      s.expect(Locator.attr("data-inspect", "false")).toExist();

      s.click(buttonLabelled("Show token inspector"));
      s.resolve(SavePlaygroundState, Component.noop);
      s.expectMount(inspectorSheet(true));
      s.expectMount(MountInspectorSplitter({ open: true, width: 300 }));
      s.expect(Locator.className("nk-pg-reveal")).toHaveAttribute("inert", "");
      s.expect(Locator.attr("data-inspect", "true")).toExist();
    }),
  );
});
