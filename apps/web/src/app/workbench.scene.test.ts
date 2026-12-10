import { Component } from "@effect/ui";
import { HtmlLocator, HtmlScene } from "@effect/ui/html/testing";
import { Locator } from "@effect/ui/testing";
import { describe, it } from "@effect/vitest";
import { Effect } from "effect";
import {
  ApplyStageVisuals,
  ControlSandbox,
  ControlStream,
  ExportCast,
  SyncUrl,
} from "@/app/commands";
import { MountGhosttyStream } from "@/app/stream-mount";
import { Workbench } from "@/app/workbench";
import { sampleWorkbenchProps as props } from "@/app/workbench.cases";
import { SparklineMount } from "@/components/sparkline";
import { FluidHoverMount } from "@/lib/fluid-hover";
import { MountLinuxSandbox } from "@/sandbox/sandbox-mount";
import { MountCopyInstall } from "@/stage/install";
import { MountBackdrop, MountSceneCaption } from "@/stage/scenes";
import { MountStreamScene } from "@/stage/stream-scene";
import { MountLaneMetrics, MountPlaybarScrubber, MountStreamMeter } from "@/stream/hud-mount";

const tabNamed = (name: string) =>
  Locator.and(Locator.attr("role", "tab"), Locator.text(name, { exact: true }));

function acknowledgeInitialMounts(s: HtmlScene.Steps<typeof Workbench>): void {
  s.expectMount(MountBackdrop({}))
    .expectMount(MountStreamScene({}))
    .expectMount(MountCopyInstall({}))
    .expectMount(FluidHoverMount({ scope: "sel-scenario-zero" }))
    .expectMount(MountLaneMetrics({ lane: "zero" }))
    .expectMount(MountGhosttyStream({ lane: "zero", theme: "github-dark-default" }))
    .expectMount(MountPlaybarScrubber({}))
    .expectMount(MountStreamMeter({}))
    .expectMount(MountSceneCaption({}));
}

describe("Workbench HtmlScene", () => {
  it.effect("drives header tabs, backdrop button, and command palette through the view", () =>
    Effect.gen(function* () {
      const s = yield* HtmlScene.make(Workbench, props);
      s.resolve(ApplyStageVisuals, Component.noop);
      acknowledgeInitialMounts(s);

      s.expect(tabNamed("Stream")).toHaveAttribute("aria-selected", "true");
      s.expect(Locator.tag("h1")).toExist();
      s.expect(Locator.and(Locator.tag("a"), Locator.attr("aria-label", "Docs"))).toHaveAttribute(
        "href",
        "https://docs.rs/nishiki",
      );
      s.expect(
        Locator.and(Locator.tag("a"), Locator.attr("aria-label", "X (@verymuchvictor)")),
      ).toHaveAttribute("href", "https://x.com/verymuchvictor");
      s.expect(Locator.and(Locator.tag("a"), Locator.attr("aria-label", "GitHub"))).toHaveAttribute(
        "href",
        "https://github.com/victor-software-house/nishiki",
      );

      s.click(HtmlLocator.role("button", { name: "Change the photograph" }));
      s.expectHas(ApplyStageVisuals.make({ backdrop: 1 }));
      s.resolve(ApplyStageVisuals, Component.noop);
      s.resolve(SyncUrl, Component.noop);

      s.click(HtmlLocator.role("button", { name: "Open the command palette" }));
      s.expectMount(FluidHoverMount({ scope: "command-palette" }));
      s.expect(Locator.attr("placeholder", /Search/)).toExist();

      s.click(tabNamed("Playground"));
      s.resolve(ControlStream, Component.noop);
      s.resolve(SyncUrl, Component.noop);
      s.expect(Locator.attr("placeholder", /Search/)).toBeAbsent();
      s.expect(tabNamed("Playground")).toHaveAttribute("aria-selected", "true");
    }),
  );

  it.effect("drives StreamTab transport, OptionsDock controls, and TuneDialog via clicks", () =>
    Effect.gen(function* () {
      const s = yield* HtmlScene.make(Workbench, props);
      s.resolve(ApplyStageVisuals, Component.noop);
      acknowledgeInitialMounts(s);

      s.click(HtmlLocator.role("button", { name: "Pause (Space)" }));
      s.resolve(ControlStream, Component.noop);
      s.expect(HtmlLocator.role("button", { name: "Play (Space)" })).toExist();

      s.click(HtmlLocator.role("button", { name: "Restart (R)" }));
      s.resolve(ControlStream, Component.noop);
      s.expect(HtmlLocator.role("button", { name: "Pause (Space)" })).toExist();

      s.click(Locator.text("Options", { exact: true }));
      s.expectMount(FluidHoverMount({ scope: "sel-theme" }));
      s.expectMount(SparklineMount({}));
      s.expect(Locator.attr("role", "toolbar")).toExist();

      s.click(Locator.text("Best-effort", { exact: true }));
      s.resolve(ControlStream, Component.noop);
      s.resolve(SyncUrl, Component.noop);
      s.expect(Locator.text("Best-effort", { exact: true })).toHaveAttribute(
        "aria-pressed",
        "true",
      );

      s.click(Locator.text(".cast", { exact: true }));
      s.resolve(ExportCast, Component.noop);

      s.click(Locator.attr("title", "Frame cap, budget, lag, depth and loop"));
      s.expect(Locator.text("Stream Pacing & Display", { exact: true })).toExist();
    }),
  );

  it.effect("drives SandboxTab boot and KitButton command controls", () =>
    Effect.gen(function* () {
      const s = yield* HtmlScene.make(Workbench, props);
      s.resolve(ApplyStageVisuals, Component.noop);
      acknowledgeInitialMounts(s);

      s.click(tabNamed("Sandbox"));
      s.resolve(ControlStream, Component.noop);
      s.resolve(SyncUrl, Component.noop);
      s.resolve(ControlSandbox, Component.noop);
      s.expect(Locator.text("Boot Linux 7.x", { exact: true })).toExist();

      s.click(Locator.text("Boot Linux 7.x", { exact: true }));
      s.resolve(ControlSandbox, Component.noop);
      s.expectMount(MountLinuxSandbox({ bootId: 1, theme: "github-dark-default" }));
      s.expectMount(FluidHoverMount({ scope: "sel-sandbox-theme" }));

      const reboot = Locator.and(Locator.tag("button"), Locator.attr("aria-label", "Reboot"));
      s.expect(reboot).toExist();
      s.click(reboot);
      s.expectMount(MountLinuxSandbox({ bootId: 2, theme: "github-dark-default" }));
      s.expect(Locator.text("Rebooting Linux 7.x…", { exact: true })).toExist();
    }),
  );
});
