import { Component, Mount } from "@effect/ui";
import { Html } from "@effect/ui/html";
import {
  ApplyStageVisuals,
  ControlSandbox,
  ControlStream,
  ExportCast,
  StepStream,
  SyncUrl,
  urlSyncArgs,
  WorkbenchCommandsLive,
} from "@/app/commands";
import { WorkbenchModel, WorkbenchMsg, WorkbenchPropsSchema } from "@/app/model";
import { revealDelay } from "@/app/options";
import { buildCommands } from "@/app/palette-commands";
import {
  globalKeysSubscription,
  liveStreamSubscription,
  sandboxAccepted,
} from "@/app/stream-mount";
import { StageHeader } from "@/app/views/header";
import { SandboxTab } from "@/app/views/sandbox-tab";
import { StreamTab } from "@/app/views/stream-tab";
import { TuneDialog } from "@/app/views/tune-dialog";
import { CommandPalette } from "@/components/command-palette";
import { FlickerInspector } from "@/components/flicker-inspector";
import { clampTps } from "@/lib/tps";
import { readUrlState } from "@/lib/url-state";
import { MountPlayground } from "@/playground/playground-mount";
import { MountBackdrop, SCENES } from "@/stage/scenes";
import { MountStreamScene } from "@/stage/stream-scene";
import { labRuntime } from "@/stream/store";

const M = WorkbenchMsg;

export const Workbench = Html.component({
  name: "NishikiApp",
  props: WorkbenchPropsSchema,
  model: WorkbenchModel,
  message: WorkbenchMsg,
}).make({
  init: ($) => {
    const props = $.props;
    const url = readUrlState();
    const validScenario = props.scenarios.some((s) => s.id === url.scenario)
      ? url.scenario
      : (props.scenarios[0]?.id ?? "agent-uv-docker");
    const validTheme = props.themes.includes(url.theme) ? url.theme : "github-dark-default";
    const initialBackdrop = url.backdrop % SCENES.length;
    const bootSandbox = url.tab === "sandbox" && sandboxAccepted();

    return $.set({
      title: props.title,
      scenarios: props.scenarios,
      themes: props.themes,
      tab: url.tab ?? "stream",
      scenario: validScenario,
      theme: validTheme,
      depth: url.depth,
      tps: url.tps,
      loop: url.loop,
      layout: url.layout,
      frameCap: url.frameCap,
      deadlineMode: url.deadlineMode,
      budgetUs: url.budgetUs,
      simLagUs: url.simLagUs,
      backdrop: initialBackdrop,
      sparks: url.sparks,
      optionsOpen: false,
      paused: false,
      cols: 84,
      rows: 26,
      sandboxBooted: bootSandbox,
      sandboxBootId: 1,
      sandboxStatus: bootSandbox
        ? "Booting Linux 7.x kernel…"
        : "Ready to boot Linux 7.x on demand",
      sandboxReady: false,
      openSelect: null,
      tuneOpen: false,
      paletteOpen: false,
      paletteQuery: "",
      flickerDrawerSide: null,
    }).run(
      ApplyStageVisuals.make({
        theme: validTheme,
        initialBackdrop,
        sparks: url.sparks,
        applyRootPalette: true,
      }),
    );
  },

  subscriptions: ({ model }) => [globalKeysSubscription(), liveStreamSubscription(model)],

  update: ($, message) =>
    M.match(message, {
      SetTab: ({ tab }) => {
        const nextUrl = SyncUrl.make(urlSyncArgs({ ...$.model, tab }));
        const boot = tab === "sandbox" && !$.model.sandboxBooted && sandboxAccepted();
        const evolved = boot
          ? $.evolve({
              tab,
              openSelect: null,
              paletteOpen: false,
              tuneOpen: false,
              sandboxBooted: true,
              sandboxStatus: "Booting Linux 7.x kernel…",
              sandboxReady: false,
            })
          : $.evolve({
              tab,
              openSelect: null,
              paletteOpen: false,
              tuneOpen: false,
            });
        const base = evolved
          .run(ControlStream.make({ action: "setTabVisible", visible: tab === "stream" }))
          .run(nextUrl);
        return tab === "sandbox" ? base.run(ControlSandbox.make({ action: "preload" })) : base;
      },
      SetScenario: ({ scenario }) =>
        $.evolve({
          scenario,
          paused: false,
          openSelect: null,
          paletteOpen: false,
          flickerDrawerSide: null,
        }).run(SyncUrl.make(urlSyncArgs({ ...$.model, scenario }))),
      SetTheme: ({ theme }) =>
        $.evolve({
          theme,
          paused: false,
          openSelect: null,
          paletteOpen: false,
        })
          .run(ApplyStageVisuals.make({ theme }))
          .run(SyncUrl.make(urlSyncArgs({ ...$.model, theme }))),
      SetDepth: ({ depth }) =>
        $.evolve({
          depth,
          paused: false,
          openSelect: null,
          paletteOpen: false,
        }).run(SyncUrl.make(urlSyncArgs({ ...$.model, depth }))),
      SetTps: ({ tps }) => {
        const clamped = clampTps(tps);
        return $.evolve({
          tps: clamped,
          paused: false,
          openSelect: null,
          paletteOpen: false,
        }).run(SyncUrl.make(urlSyncArgs({ ...$.model, tps: clamped })));
      },
      SetLoop: ({ loop }) =>
        $.evolve({ loop })
          .run(ControlStream.make({ action: "updatePacing", loop }))
          .run(SyncUrl.make(urlSyncArgs({ ...$.model, loop }))),
      SetLayout: ({ layout }) =>
        $.evolve({ layout, openSelect: null, paletteOpen: false }).run(
          SyncUrl.make(urlSyncArgs({ ...$.model, layout })),
        ),
      SetFrameCap: ({ frameCap }) =>
        $.evolve({ frameCap, paletteOpen: false })
          .run(ControlStream.make({ action: "updatePacing", frameCap }))
          .run(SyncUrl.make(urlSyncArgs({ ...$.model, frameCap }))),
      SetDeadlineMode: ({ deadlineMode }) =>
        $.evolve({ deadlineMode, paletteOpen: false })
          .run(ControlStream.make({ action: "updatePacing", deadlineMode }))
          .run(SyncUrl.make(urlSyncArgs({ ...$.model, deadlineMode }))),
      SetBudgetUs: ({ budgetUs }) =>
        $.evolve({ budgetUs })
          .run(ControlStream.make({ action: "updatePacing", budgetUs }))
          .run(SyncUrl.make(urlSyncArgs({ ...$.model, budgetUs }))),
      SetSimLagUs: ({ simLagUs }) =>
        $.evolve({ simLagUs })
          .run(ControlStream.make({ action: "updatePacing", simLagUs }))
          .run(SyncUrl.make(urlSyncArgs({ ...$.model, simLagUs }))),
      ToggleTune: () =>
        $.evolve({ tuneOpen: !$.model.tuneOpen, openSelect: null, paletteOpen: false }),
      CloseTune: () => $.evolve({ tuneOpen: false }),
      SetBackdrop: ({ backdrop: next }) => {
        const index = ((next % SCENES.length) + SCENES.length) % SCENES.length;
        return $.evolve({ backdrop: index, paletteOpen: false })
          .run(ApplyStageVisuals.make({ backdrop: index }))
          .run(SyncUrl.make(urlSyncArgs({ ...$.model, backdrop: index })));
      },
      SetSparks: ({ sparks }) =>
        $.evolve({ sparks, paletteOpen: false })
          .run(ApplyStageVisuals.make({ sparks }))
          .run(SyncUrl.make(urlSyncArgs({ ...$.model, sparks }))),
      ToggleOptions: () => $.evolve({ optionsOpen: !$.model.optionsOpen, paletteOpen: false }),
      RestartStream: () =>
        $.evolve({
          paused: false,
          paletteOpen: false,
          flickerDrawerSide: null,
        }).run(ControlStream.make({ action: "restart" })),
      TogglePause: () => {
        if ($.model.paused) {
          return $.evolve({ paused: false, paletteOpen: false }).run(
            ControlStream.make({ action: "play" }),
          );
        }
        return $.evolve({ paused: true, paletteOpen: false }).run(
          ControlStream.make({ action: "pause" }),
        );
      },
      PlaybackEnded: () => $.evolve({ paused: true }),
      SeekMs: ({ targetMs }) =>
        $.evolve({
          paletteOpen: false,
          flickerDrawerSide: null,
        }).run(ControlStream.make({ action: "seekMs", targetMs })),
      StepMs: ({ deltaMs }) => $.run(StepStream.make({ deltaMs })),
      StepApplied: ({ paused }) => (paused ? $.evolve({ paused: true }) : $),
      ResizedStream: ({ cols, rows }) =>
        cols === $.model.cols && rows === $.model.rows
          ? $
          : $.evolve({ cols, rows, paused: false }),
      SetOpenSelect: ({ key }) => $.evolve({ openSelect: key }),
      OpenPalette: () =>
        $.evolve({ paletteOpen: true, paletteQuery: "", openSelect: null, tuneOpen: false }),
      ClosePalette: () => $.evolve({ paletteOpen: false }),
      SetPaletteQuery: ({ query }) => $.evolve({ paletteQuery: query }),
      OpenFlickerDrawer: ({ side }) => $.evolve({ flickerDrawerSide: side }),
      CloseFlickerDrawer: () => $.evolve({ flickerDrawerSide: null }),
      BootSandbox: () =>
        $.evolve({
          sandboxBooted: true,
          sandboxStatus: "Booting Linux 7.x kernel…",
          sandboxReady: false,
        }).run(ControlSandbox.make({ action: "rememberAndPreload" })),
      RestartSandbox: () =>
        $.evolve({
          sandboxBooted: true,
          sandboxBootId: (n) => n + 1,
          sandboxStatus: "Rebooting Linux 7.x…",
          sandboxReady: false,
        }),
      SandboxStatusUpdated: ({ status, ready }) =>
        $.evolve({ sandboxStatus: status, sandboxReady: ready }),
      RunSandboxCmd: ({ cmd }) => $.run(ControlSandbox.make({ action: "sendCommand", cmd })),
      ExportCast: () =>
        $.evolve({ paletteOpen: false }).run(
          ExportCast.make({
            scenario: $.model.scenario,
            theme: $.model.theme,
            depth: $.model.depth,
            tps: $.model.tps,
            cols: $.model.cols,
            rows: $.model.rows,
            useFast: $.model.layout === "fast",
          }),
        ),
    }),

  view: (h, model) =>
    h.div.class("shell").children(
      h.div.key("bg").class("bg").attr("aria-hidden", "true").onMount(MountBackdrop({})),
      h.div
        .class("page")
        .attr("data-tab", model.tab)
        .onMount(MountStreamScene({}))
        .children(
          StageHeader(h, model),
          h.main.class("flex min-h-0 flex-1 flex-col").children(
            StreamTab(h, model),
            h.section
              .key("tab-playground")
              .id("playground-host-shell")
              .class(model.tab === "playground" ? "tab tab-fill" : "hidden")
              .children(
                h.div
                  .key("playground-inner")
                  .class("panel glass cv")
                  .attr("style", revealDelay(0))
                  .onMount(
                    MountPlayground({}).pipe(Mount.map(() => M.SetOpenSelect({ key: null }))),
                  ),
              ),
            SandboxTab(h, model),
          ),
        ),
      TuneDialog(h, model),
      CommandPalette(h, {
        open: model.paletteOpen,
        query: model.paletteQuery,
        items: buildCommands(model, labRuntime.flickers),
        onQuery: (query) => M.SetPaletteQuery({ query }),
        onClose: M.ClosePalette(),
        onPick: (msg) => msg,
      }),
      FlickerInspector(h, {
        openSide: model.flickerDrawerSide,
        events: labRuntime.flickers,
        onClose: M.CloseFlickerDrawer(),
        onJumpMs: (targetMs) => M.SeekMs({ targetMs }),
      }),
    ),
});

export const WorkbenchLive = Workbench.pipe(Component.provide(WorkbenchCommandsLive));
