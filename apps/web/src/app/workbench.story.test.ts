import { Component } from "@effect/ui";
import { Story } from "@effect/ui/testing";
import { assert, describe, it } from "@effect/vitest";
import { Effect } from "effect";
import {
  ApplyStageVisuals,
  ControlSandbox,
  ControlStream,
  ExportCast,
  StepStream,
  SyncUrl,
  urlSyncArgs,
} from "@/app/commands";
import { WorkbenchMsg } from "@/app/model";
import { Workbench } from "@/app/workbench";
import { sampleWorkbenchProps as props } from "@/app/workbench.cases";

describe("Workbench Story", () => {
  it.effect("clamps speed to 10..50,000 tok/s, closes open menu, and issues SyncUrl", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(Workbench, props);
      s.resolve(ApplyStageVisuals, Component.noop);

      s.send(WorkbenchMsg.SetOpenSelect({ key: "tps" }));
      s.send(WorkbenchMsg.SetTps({ tps: 99_999 }));
      assert.strictEqual(s.model.tps, 50_000);
      assert.isNull(s.model.openSelect);
      s.expectExact(SyncUrl.make(urlSyncArgs(s.model))).resolve(SyncUrl, Component.noop);

      s.send(WorkbenchMsg.SetTps({ tps: 1 }));
      assert.strictEqual(s.model.tps, 10);
      s.expectExact(SyncUrl.make(urlSyncArgs(s.model))).resolve(SyncUrl, Component.noop);
    }),
  );

  it.effect(
    "tab switch closes palette/tune and issues ControlStream + SyncUrl (+ Sandbox preload)",
    () =>
      Effect.gen(function* () {
        const s = yield* Story.make(Workbench, props);
        s.resolve(ApplyStageVisuals, Component.noop);

        s.send(WorkbenchMsg.ToggleTune());
        assert.isTrue(s.model.tuneOpen);

        s.send(WorkbenchMsg.SetTab({ tab: "sandbox" }));
        assert.strictEqual(s.model.tab, "sandbox");
        assert.isFalse(s.model.tuneOpen);
        assert.isFalse(s.model.paletteOpen);
        s.resolve(ControlStream, Component.noop);
        s.resolve(SyncUrl, Component.noop);
        s.resolve(ControlSandbox, Component.noop);
      }),
  );

  it.effect("theme, backdrop, and sparks updates issue ApplyStageVisuals and SyncUrl", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(Workbench, props);
      s.resolve(ApplyStageVisuals, Component.noop);

      s.send(WorkbenchMsg.SetTheme({ theme: "catppuccin-mocha" }));
      assert.strictEqual(s.model.theme, "catppuccin-mocha");
      s.resolve(ApplyStageVisuals, Component.noop);
      s.resolve(SyncUrl, Component.noop);

      s.send(WorkbenchMsg.SetBackdrop({ backdrop: -1 }));
      assert.isAtLeast(s.model.backdrop, 0);
      s.resolve(ApplyStageVisuals, Component.noop);
      s.resolve(SyncUrl, Component.noop);

      s.send(WorkbenchMsg.SetSparks({ sparks: "off" }));
      assert.strictEqual(s.model.sparks, "off");
      s.resolve(ApplyStageVisuals, Component.noop);
      s.resolve(SyncUrl, Component.noop);
    }),
  );

  it.effect("playback, step, sandbox boot, and export issue their typed Commands", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(Workbench, props);
      s.resolve(ApplyStageVisuals, Component.noop);

      s.send(WorkbenchMsg.TogglePause());
      assert.isTrue(s.model.paused);
      s.expectExact(ControlStream.make({ action: "pause" })).resolve(ControlStream, Component.noop);

      s.send(WorkbenchMsg.TogglePause());
      assert.isFalse(s.model.paused);
      s.expectExact(ControlStream.make({ action: "play" })).resolve(ControlStream, Component.noop);

      s.send(WorkbenchMsg.StepMs({ deltaMs: -150 }));
      s.expectExact(StepStream.make({ deltaMs: -150 })).resolve(
        StepStream,
        WorkbenchMsg.StepApplied({ paused: true }),
      );
      assert.isTrue(s.model.paused);

      s.send(WorkbenchMsg.RestartStream());
      assert.isFalse(s.model.paused);
      s.expectExact(ControlStream.make({ action: "restart" })).resolve(
        ControlStream,
        Component.noop,
      );

      s.send(WorkbenchMsg.BootSandbox());
      assert.isTrue(s.model.sandboxBooted);
      s.expectExact(ControlSandbox.make({ action: "rememberAndPreload" })).resolve(
        ControlSandbox,
        Component.noop,
      );

      s.send(WorkbenchMsg.ExportCast());
      s.resolve(ExportCast, Component.noop);
    }),
  );

  it("palette and tune dialog are never open together across state exploration", () => {
    const explored = Story.explore(Workbench, props, {
      messages: [
        WorkbenchMsg.OpenPalette(),
        WorkbenchMsg.ClosePalette(),
        WorkbenchMsg.ToggleTune(),
        WorkbenchMsg.CloseTune(),
        WorkbenchMsg.SetTab({ tab: "playground" }),
      ],
      commands: [
        [ApplyStageVisuals, { success: [Component.noop] }],
        [ControlStream, { success: [Component.noop] }],
        [SyncUrl, { success: [Component.noop] }],
        [ControlSandbox, { success: [Component.noop] }],
      ],
      invariant: (story) => !(story.model.paletteOpen && story.model.tuneOpen),
      depth: 4,
    });
    assert.isAbove(explored.states, 1);
  });
});
