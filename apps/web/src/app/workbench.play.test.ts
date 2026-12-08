import { Locator, Play, TestHost } from "@effect/ui/testing";
import { assert, describe, it } from "@effect/vitest";
import { Effect, Layer, Stream } from "effect";
import { WorkbenchMsg } from "@/app/model";
import { StreamSessionHost } from "@/app/stream-mount";
import { Workbench } from "@/app/workbench";
import {
  makeRecordedCommandLayer,
  sampleWorkbenchProps,
  WorkbenchCases,
} from "@/app/workbench.cases";
import { MountLinuxSandbox } from "@/sandbox/sandbox-mount";

const tabNamed = (name: string) =>
  Locator.and(Locator.attr("role", "tab"), Locator.text(name, { exact: true }));

const buttonNamed = (name: string) =>
  Locator.and(
    Locator.text(name, { exact: true }),
    Locator.not(Locator.attr("aria-hidden", "true")),
  );

describe("Workbench Play (TestHost)", () => {
  it.effect("drives playback pause, play, restart, and options dock via DOM clicks", () =>
    Effect.gen(function* () {
      const { layer, recorded } = makeRecordedCommandLayer();
      const play = yield* Play.make(Workbench, sampleWorkbenchProps).pipe(Effect.provide(layer));

      yield* play.expect(tabNamed("Stream")).toHaveAttribute("aria-selected", "true");
      assert.isTrue(recorded.some((r) => r.kind === "ApplyStageVisuals"));

      yield* play.click(Locator.attr("aria-label", "Pause (Space)"));
      assert.isTrue(play.root.model()?.paused);
      assert.isTrue(
        recorded.some(
          (r) =>
            r.kind === "ControlStream" &&
            typeof r.args === "object" &&
            r.args !== null &&
            "action" in r.args &&
            r.args.action === "pause",
        ),
      );

      yield* play.click(Locator.attr("aria-label", "Play (Space)"));
      assert.isFalse(play.root.model()?.paused);

      yield* play.click(Locator.attr("aria-label", "Restart (R)"));
      assert.isTrue(
        recorded.some(
          (r) =>
            r.kind === "ControlStream" &&
            typeof r.args === "object" &&
            r.args !== null &&
            "action" in r.args &&
            r.args.action === "restart",
        ),
      );

      yield* play.click(Locator.text("Options", { exact: true }));
      assert.isTrue(play.root.model()?.optionsOpen);
      yield* play.expect(Locator.attr("role", "toolbar")).toExist();
    }).pipe(Effect.scoped, Effect.provide(TestHost.layer())),
  );

  it.effect("boots sandbox, reflects MountLinuxSandbox status events, and reboots cleanly", () =>
    Effect.gen(function* () {
      const { layer, recorded } = makeRecordedCommandLayer();
      const play = yield* Play.make(Workbench, sampleWorkbenchProps).pipe(Effect.provide(layer));

      yield* play.click(tabNamed("Sandbox"));
      assert.strictEqual(play.root.model()?.tab, "sandbox");
      yield* play.expect(Locator.text("Boot Linux 7.x", { exact: true })).toExist();

      yield* play.click(Locator.text("Boot Linux 7.x", { exact: true }));
      assert.isTrue(play.root.model()?.sandboxBooted);
      assert.isTrue(
        recorded.some(
          (r) =>
            r.kind === "ControlSandbox" &&
            typeof r.args === "object" &&
            r.args !== null &&
            "action" in r.args &&
            r.args.action === "rememberAndPreload",
        ),
      );

      yield* play.mounted(MountLinuxSandbox, { status: "Linux 7.x ready", ready: true });
      assert.isTrue(play.root.model()?.sandboxReady);
      assert.strictEqual(play.root.model()?.sandboxStatus, "Linux 7.x ready");

      const firstBootId = play.root.model()?.sandboxBootId ?? 0;
      yield* play.click(buttonNamed("Reboot"));
      assert.strictEqual(play.root.model()?.sandboxBootId, firstBootId + 1);
      assert.isFalse(play.root.model()?.sandboxReady);
    }).pipe(Effect.scoped, Effect.provide(TestHost.layer())),
  );

  it.effect("stream subscription emitting PlaybackEnded pauses the workbench", () =>
    Effect.gen(function* () {
      const { layer } = makeRecordedCommandLayer();
      const endingHost = Layer.succeed(StreamSessionHost, {
        open: () => Stream.make(WorkbenchMsg.PlaybackEnded()),
      });
      const play = yield* Play.make(Workbench, sampleWorkbenchProps).pipe(
        Effect.provide(Layer.merge(layer, endingHost)),
      );
      assert.isTrue(play.root.model()?.paused);
    }).pipe(Effect.scoped, Effect.provide(TestHost.layer())),
  );

  it.effect("toggles loop playback inside TuneDialog and forwards ControlStream", () =>
    Effect.gen(function* () {
      const { layer, recorded } = makeRecordedCommandLayer();
      const play = yield* Play.make(Workbench, sampleWorkbenchProps).pipe(Effect.provide(layer));

      assert.isTrue(play.root.model()?.loop);
      yield* play.click(Locator.text("Options", { exact: true }));
      yield* play.click(Locator.attr("title", "Frame cap, budget, lag, depth and loop"));
      assert.isTrue(play.root.model()?.tuneOpen);

      yield* play.click(Locator.attr("role", "switch"));
      assert.isFalse(play.root.model()?.loop);
      assert.isTrue(
        recorded.some(
          (r) =>
            r.kind === "ControlStream" &&
            typeof r.args === "object" &&
            r.args !== null &&
            "action" in r.args &&
            r.args.action === "updatePacing" &&
            "loop" in r.args &&
            r.args.loop === false,
        ),
      );
    }).pipe(Effect.scoped, Effect.provide(TestHost.layer())),
  );

  it.effect("produces the exact same timeline under every TestHost flush order", () =>
    Effect.gen(function* () {
      const flushes: ReadonlyArray<TestHost.Flush> = ["queued", "first", "last", { seed: 42 }];
      const summaries: Array<string> = [];

      for (const flush of flushes) {
        const snapshot = yield* Effect.gen(function* () {
          const { layer, recorded } = makeRecordedCommandLayer();
          const play = yield* Play.make(Workbench, sampleWorkbenchProps).pipe(
            Effect.provide(layer),
          );
          yield* play.click(Locator.attr("aria-label", "Pause (Space)"));
          yield* play.click(Locator.attr("aria-label", "Restart (R)"));
          yield* play.click(Locator.text("Options", { exact: true }));
          yield* play.click(Locator.attr("title", "Frame cap, budget, lag, depth and loop"));
          yield* play.click(Locator.attr("role", "switch"));
          yield* play.click(tabNamed("Sandbox"));
          yield* play.click(Locator.text("Boot Linux 7.x", { exact: true }));
          yield* play.mounted(MountLinuxSandbox, { status: "Linux 7.x ready", ready: true });
          const model = play.root.model();
          return JSON.stringify({
            tab: model?.tab,
            paused: model?.paused,
            loop: model?.loop,
            sandboxReady: model?.sandboxReady,
            sandboxStatus: model?.sandboxStatus,
            commands: recorded.map((r) => r.kind),
          });
        }).pipe(Effect.scoped, Effect.provide(TestHost.layer({ flush })));
        summaries.push(snapshot);
      }

      for (const summary of summaries.slice(1)) {
        assert.strictEqual(summary, summaries[0]);
      }
    }),
  );

  it.effect("mounts named WorkbenchCases cleanly", () =>
    Effect.gen(function* () {
      const stream = yield* Play.fromCase(WorkbenchCases.streamDefault);
      yield* stream.expect(tabNamed("Stream")).toHaveAttribute("aria-selected", "true");

      const options = yield* Play.fromCase(WorkbenchCases.streamOptionsOpen);
      yield* options.expect(Locator.attr("role", "toolbar")).toExist();

      const sandbox = yield* Play.fromCase(WorkbenchCases.sandboxLive);
      yield* sandbox.expect(buttonNamed("Reboot")).toExist();
    }).pipe(Effect.scoped, Effect.provide(TestHost.layer())),
  );
});
