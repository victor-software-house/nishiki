import { Case } from "@effect/ui/testing";
import { Effect, Layer } from "effect";
import {
  ApplyStageVisuals,
  ControlSandbox,
  ControlStream,
  ExportCast,
  StepStream,
  SyncUrl,
} from "@/app/commands";
import type { WorkbenchCommandServices } from "@/app/commands";
import { WorkbenchMsg } from "@/app/model";
import type { WorkbenchProps } from "@/app/model";
import { StreamSessionHost } from "@/app/stream-mount";
import { Workbench } from "@/app/workbench";

export const sampleWorkbenchProps: WorkbenchProps = {
  title: "nishiki",
  scenarios: [
    { id: "agent-uv-docker", group: "corpus", label: "uv in Docker" },
    { id: "recolor-stress", group: "probe", label: "Recolor stress probe" },
  ],
  themes: ["github-dark-default", "catppuccin-mocha", "github-light-default"],
};

export interface RecordedCommand {
  readonly kind: string;
  readonly args: unknown;
}

export interface RecordedCommandLayer {
  readonly layer: Layer.Layer<WorkbenchCommandServices>;
  readonly recorded: Array<RecordedCommand>;
}

export function makeRecordedCommandLayer(stepPauses = true): RecordedCommandLayer {
  const recorded: Array<RecordedCommand> = [];
  const layer = Layer.mergeAll(
    SyncUrl.toLayer((args) =>
      Effect.sync(() => {
        recorded.push({ kind: "SyncUrl", args });
      }),
    ),
    ApplyStageVisuals.toLayer((args) =>
      Effect.sync(() => {
        recorded.push({ kind: "ApplyStageVisuals", args });
      }),
    ),
    ControlStream.toLayer((args) =>
      Effect.sync(() => {
        recorded.push({ kind: "ControlStream", args });
      }),
    ),
    StepStream.toLayer((args) =>
      Effect.sync(() => {
        recorded.push({ kind: "StepStream", args });
        return WorkbenchMsg.StepApplied({ paused: stepPauses });
      }),
    ),
    ControlSandbox.toLayer((args) =>
      Effect.sync(() => {
        recorded.push({ kind: "ControlSandbox", args });
      }),
    ),
    ExportCast.toLayer((args) =>
      Effect.sync(() => {
        recorded.push({ kind: "ExportCast", args });
      }),
    ),
    StreamSessionHost.silent,
  );
  return { layer, recorded };
}

export const WorkbenchCommandsSilent: Layer.Layer<WorkbenchCommandServices> =
  makeRecordedCommandLayer().layer;

export const WorkbenchCases = Case.make(Workbench, {
  streamDefault: {
    props: sampleWorkbenchProps,
    layer: WorkbenchCommandsSilent,
  },
  streamCompare: {
    props: sampleWorkbenchProps,
    messages: [WorkbenchMsg.SetLayout({ layout: "split" })],
    layer: WorkbenchCommandsSilent,
  },
  streamOptionsOpen: {
    props: sampleWorkbenchProps,
    messages: [WorkbenchMsg.ToggleOptions()],
    layer: WorkbenchCommandsSilent,
  },
  streamTuneOpen: {
    props: sampleWorkbenchProps,
    messages: [WorkbenchMsg.ToggleTune()],
    layer: WorkbenchCommandsSilent,
  },
  streamPaletteOpen: {
    props: sampleWorkbenchProps,
    messages: [WorkbenchMsg.OpenPalette()],
    layer: WorkbenchCommandsSilent,
  },
  playground: {
    props: sampleWorkbenchProps,
    messages: [WorkbenchMsg.SetTab({ tab: "playground" })],
    layer: WorkbenchCommandsSilent,
  },
  sandboxIntro: {
    props: sampleWorkbenchProps,
    messages: [WorkbenchMsg.SetTab({ tab: "sandbox" })],
    layer: WorkbenchCommandsSilent,
  },
  sandboxLive: {
    props: sampleWorkbenchProps,
    messages: [WorkbenchMsg.SetTab({ tab: "sandbox" }), WorkbenchMsg.BootSandbox()],
    layer: WorkbenchCommandsSilent,
  },
});
