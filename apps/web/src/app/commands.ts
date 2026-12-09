import { Command } from "@effect/ui";
import { Effect, Layer, Schema } from "effect";
import {
  DeadlineModeSchema,
  FrameCapSchema,
  SparksSchema,
  TabKindSchema,
  WorkbenchMsg,
} from "@/app/model";
import type { WorkbenchModelType } from "@/app/model";
import { SANDBOX_ACCEPTED_KEY } from "@/app/options";
import { StreamSessionHost } from "@/app/stream-mount";
import { writeUrlState } from "@/lib/url-state";
import { sendSandboxCommand } from "@/sandbox/sandbox-mount";
import { stageLook } from "@/stage/look";
import { backdrop } from "@/stage/scenes";
import { setSparksOn } from "@/stage/sparks";
import { labRuntime } from "@/stream/store";
import { resolvePalette } from "@/terminal/ghostty-viewport";
import { getNishikiWasmSync, loadNishikiWasm, preloadSandboxModule } from "@/wasm/nishiki-wasm";

const DepthSchema = Schema.Literals(["truecolor", "256", "16"]);
const LayoutSchema = Schema.Literals(["split", "zero", "fast"]);

export const UrlSyncArgsSchema = Schema.Struct({
  tab: TabKindSchema,
  scenario: Schema.String,
  theme: Schema.String,
  depth: DepthSchema,
  tps: Schema.Number,
  loop: Schema.Boolean,
  layout: LayoutSchema,
  frameCap: FrameCapSchema,
  deadlineMode: DeadlineModeSchema,
  budgetUs: Schema.Number,
  simLagUs: Schema.Number,
  backdrop: Schema.Number,
  sparks: SparksSchema,
});
export type UrlSyncArgs = typeof UrlSyncArgsSchema.Type;

export function urlSyncArgs(m: WorkbenchModelType): UrlSyncArgs {
  return {
    tab: m.tab,
    scenario: m.scenario,
    theme: m.theme,
    depth: m.depth,
    tps: m.tps,
    loop: m.loop,
    layout: m.layout,
    frameCap: m.frameCap,
    deadlineMode: m.deadlineMode,
    budgetUs: m.budgetUs,
    simLagUs: m.simLagUs,
    backdrop: m.backdrop,
    sparks: m.sparks,
  };
}

export class SyncUrl extends Command.Service<SyncUrl>()("workbench/SyncUrl", {
  args: UrlSyncArgsSchema,
  mode: "switch",
}) {
  static readonly live = this.toLayer((args) =>
    Effect.sync(() => {
      writeUrlState(args);
    }),
  );
}

export class ApplyStageVisuals extends Command.Service<ApplyStageVisuals>()(
  "workbench/ApplyStageVisuals",
  {
    args: {
      theme: Schema.optional(Schema.String),
      initialBackdrop: Schema.optional(Schema.Number),
      backdrop: Schema.optional(Schema.Number),
      sparks: Schema.optional(SparksSchema),
      applyRootPalette: Schema.optional(Schema.Boolean),
    },
    mode: "queue",
  },
) {
  static readonly live = this.toLayer(
    ({ theme, initialBackdrop, backdrop: nextBackdrop, sparks, applyRootPalette }) =>
      Effect.sync(() => {
        if (theme !== undefined) {
          stageLook.setTheme(theme);
          if (applyRootPalette === true) {
            const pal = resolvePalette(theme);
            document.documentElement.style.setProperty("--term-bg", pal.bg);
            document.documentElement.style.setProperty("--term-fg", pal.fg);
          }
        }
        if (initialBackdrop !== undefined) {
          backdrop.index = initialBackdrop;
        }
        if (nextBackdrop !== undefined) {
          backdrop.show(nextBackdrop);
        }
        if (sparks !== undefined) {
          setSparksOn(sparks === "fire");
        }
      }),
  );
}

export class ControlStream extends Command.Service<ControlStream>()("workbench/ControlStream", {
  args: {
    action: Schema.Literals([
      "setTabVisible",
      "updatePacing",
      "restart",
      "play",
      "pause",
      "seekMs",
    ]),
    visible: Schema.optional(Schema.Boolean),
    loop: Schema.optional(Schema.Boolean),
    frameCap: Schema.optional(FrameCapSchema),
    deadlineMode: Schema.optional(DeadlineModeSchema),
    budgetUs: Schema.optional(Schema.Number),
    simLagUs: Schema.optional(Schema.Number),
    targetMs: Schema.optional(Schema.Number),
  },
  mode: "queue",
}) {
  static readonly live = this.toLayer((args) =>
    Effect.sync(() => {
      switch (args.action) {
        case "setTabVisible":
          labRuntime.setTabVisible(args.visible === true);
          break;
        case "updatePacing": {
          if (args.loop !== undefined) {
            labRuntime.updatePacing({ loop: args.loop });
          }
          if (args.frameCap !== undefined) {
            labRuntime.updatePacing({ frameCap: args.frameCap });
          }
          if (args.deadlineMode !== undefined) {
            labRuntime.updatePacing({ deadlineMode: args.deadlineMode });
          }
          if (args.budgetUs !== undefined) {
            labRuntime.updatePacing({ budgetUs: args.budgetUs });
          }
          if (args.simLagUs !== undefined) {
            labRuntime.updatePacing({ simLagUs: args.simLagUs });
          }
          break;
        }
        case "restart":
          labRuntime.restart();
          break;
        case "play":
          labRuntime.play();
          break;
        case "pause":
          labRuntime.pause();
          break;
        case "seekMs":
          if (args.targetMs !== undefined) {
            labRuntime.seekMs(args.targetMs);
          }
          break;
      }
    }),
  );
}

export class StepStream extends Command.Service<StepStream>()("workbench/StepStream", {
  args: { deltaMs: Schema.Number },
  success: WorkbenchMsg,
  mode: "queue",
}) {
  static readonly live = this.toLayer(({ deltaMs }) =>
    Effect.sync(() => WorkbenchMsg.StepApplied({ paused: labRuntime.stepMs(deltaMs) })),
  );
}

function rememberSandboxChoice(): void {
  try {
    globalThis.localStorage.setItem(SANDBOX_ACCEPTED_KEY, "1");
  } catch {
    return;
  }
}

export class ControlSandbox extends Command.Service<ControlSandbox>()("workbench/ControlSandbox", {
  args: {
    action: Schema.Literals(["preload", "rememberAndPreload", "sendCommand"]),
    cmd: Schema.optional(Schema.String),
  },
  mode: "queue",
}) {
  static readonly live = this.toLayer(({ action, cmd }) =>
    Effect.sync(() => {
      switch (action) {
        case "preload":
          preloadSandboxModule();
          break;
        case "rememberAndPreload":
          preloadSandboxModule();
          rememberSandboxChoice();
          break;
        case "sendCommand":
          if (cmd !== undefined) {
            sendSandboxCommand(cmd);
          }
          break;
      }
    }),
  );
}

export class ExportCast extends Command.Service<ExportCast>()("workbench/ExportCast", {
  args: {
    scenario: Schema.String,
    theme: Schema.String,
    depth: DepthSchema,
    tps: Schema.Number,
    cols: Schema.Number,
    rows: Schema.Number,
    useFast: Schema.Boolean,
  },
  mode: "queue",
}) {
  static readonly live = this.toLayer((args) =>
    Effect.tryPromise(async () => {
      const wasm = getNishikiWasmSync() ?? (await loadNishikiWasm());
      const frames = wasm.streamReplay({
        scenario: args.scenario,
        theme: args.theme,
        depth: args.depth,
        tps: args.tps,
        cols: args.cols,
        rows: args.rows,
      });
      const header = JSON.stringify({
        version: 2,
        width: args.cols,
        height: args.rows,
        title: `nishiki · ${args.scenario} (${args.theme})`,
      });
      const lines = [header];
      for (const f of frames) {
        const ansi = args.useFast ? f.fast.ansi : f.zero.ansi;
        lines.push(JSON.stringify([Number((f.t_ms / 1000).toFixed(4)), "o", ansi]));
      }
      const blob = new Blob([`${lines.join("\n")}\n`], { type: "text/plain" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = `${args.scenario}-${args.theme}.cast`;
      document.body.append(link);
      link.click();
      link.remove();
      URL.revokeObjectURL(url);
    }).pipe(
      Effect.catch((error_) =>
        Effect.sync(() => {
          reportError(error_);
        }),
      ),
    ),
  );
}

export type WorkbenchCommandServices =
  | SyncUrl
  | ApplyStageVisuals
  | ControlStream
  | StepStream
  | ControlSandbox
  | ExportCast
  | StreamSessionHost;

export const WorkbenchCommandsLive: Layer.Layer<WorkbenchCommandServices> = Layer.mergeAll(
  SyncUrl.live,
  ApplyStageVisuals.live,
  ControlStream.live,
  StepStream.live,
  ControlSandbox.live,
  ExportCast.live,
  StreamSessionHost.live,
);
