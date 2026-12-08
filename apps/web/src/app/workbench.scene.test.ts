import { Component } from "@effect/ui";
import { HtmlLocator, HtmlScene } from "@effect/ui/html/testing";
import { Locator } from "@effect/ui/testing";
import { assert, describe, it } from "@effect/vitest";
import { Effect } from "effect";
import {
  ApplyStageVisuals,
  ControlSandbox,
  ControlStream,
  ExportCast,
  SyncUrl,
} from "@/app/commands";
import { Workbench } from "@/app/workbench";
import { sampleWorkbenchProps as props } from "@/app/workbench.cases";

const tabNamed = (name: string) =>
  Locator.and(Locator.attr("role", "tab"), Locator.text(name, { exact: true }));

describe("Workbench HtmlScene", () => {
  it.effect("drives header tabs, backdrop button, and command palette through the view", () =>
    Effect.gen(function* () {
      const s = yield* HtmlScene.make(Workbench, props);
      s.resolve(ApplyStageVisuals, Component.noop);

      s.expect(tabNamed("Stream")).toHaveAttribute("aria-selected", "true");
      s.expect(Locator.tag("h1")).toExist();

      s.click(HtmlLocator.role("button", { name: "Change the photograph" }));
      s.resolve(ApplyStageVisuals, Component.noop);
      s.resolve(SyncUrl, Component.noop);
      assert.strictEqual(s.current.model.backdrop, 1);

      s.click(HtmlLocator.role("button", { name: "Open the command palette" }));
      assert.isTrue(s.current.model.paletteOpen);
      s.expect(Locator.attr("placeholder", /Search/)).toExist();

      s.click(tabNamed("Playground"));
      s.resolve(ControlStream, Component.noop);
      s.resolve(SyncUrl, Component.noop);
      assert.strictEqual(s.current.model.tab, "playground");
      assert.isFalse(s.current.model.paletteOpen);
      s.expect(tabNamed("Playground")).toHaveAttribute("aria-selected", "true");
    }),
  );

  it.effect("drives StreamTab transport, OptionsDock controls, and TuneDialog via clicks", () =>
    Effect.gen(function* () {
      const s = yield* HtmlScene.make(Workbench, props);
      s.resolve(ApplyStageVisuals, Component.noop);

      s.click(HtmlLocator.role("button", { name: "Pause (Space)" }));
      s.resolve(ControlStream, Component.noop);
      assert.isTrue(s.current.model.paused);
      s.expect(HtmlLocator.role("button", { name: "Play (Space)" })).toExist();

      s.click(HtmlLocator.role("button", { name: "Restart (R)" }));
      s.resolve(ControlStream, Component.noop);
      assert.isFalse(s.current.model.paused);

      s.click(Locator.text("Options", { exact: true }));
      assert.isTrue(s.current.model.optionsOpen);
      s.expect(Locator.attr("role", "toolbar")).toExist();

      s.click(Locator.text("Compare", { exact: true }));
      s.resolve(SyncUrl, Component.noop);
      assert.strictEqual(s.current.model.layout, "split");
      s.expect(Locator.text("Stability::Fast", { exact: true })).toExist();
      s.expect(Locator.text("Stability::ZeroFlicker", { exact: true })).toExist();

      s.click(Locator.text("Best-effort", { exact: true }));
      s.resolve(ControlStream, Component.noop);
      s.resolve(SyncUrl, Component.noop);
      assert.strictEqual(s.current.model.deadlineMode, "raw-delta");

      s.click(Locator.text(".cast", { exact: true }));
      s.resolve(ExportCast, Component.noop);

      s.click(Locator.text("Tune (1)", { exact: true }));
      assert.isTrue(s.current.model.tuneOpen);
      s.expect(Locator.text("Stream Pacing & Display", { exact: true })).toExist();
    }),
  );

  it.effect("drives SandboxTab boot and KitButton command controls", () =>
    Effect.gen(function* () {
      const s = yield* HtmlScene.make(Workbench, props);
      s.resolve(ApplyStageVisuals, Component.noop);

      s.click(tabNamed("Sandbox"));
      s.resolve(ControlStream, Component.noop);
      s.resolve(SyncUrl, Component.noop);
      s.resolve(ControlSandbox, Component.noop);
      s.expect(Locator.text("Boot Linux 7.x", { exact: true })).toExist();

      s.click(Locator.text("Boot Linux 7.x", { exact: true }));
      s.resolve(ControlSandbox, Component.noop);
      assert.isTrue(s.current.model.sandboxBooted);

      const reboot = Locator.and(Locator.tag("button"), Locator.attr("aria-label", "Reboot"));
      s.expect(reboot).toExist();
      s.click(reboot);
      assert.strictEqual(s.current.model.sandboxBootId, 1);
    }),
  );
});
