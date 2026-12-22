import { Dialog as KitDialog } from "@effect/ui-kit";
import type { Html } from "@effect/ui/html";
import type { WorkbenchModelType, WorkbenchMsgType } from "@/app/model";
import { WorkbenchMsg } from "@/app/model";
import {
  BUDGET_OPTIONS,
  DEADLINE_OPTIONS,
  DEPTH_OPTIONS,
  FRAME_CAP_OPTIONS,
  LAYOUT_OPTIONS,
  SIM_LAG_OPTIONS,
  TPS_PRESETS,
} from "@/app/options";
import { FluidButton, FluidSwitch, KeyCap } from "@/components/ui";
import { parseTps, TPS_MAX, TPS_MIN } from "@/lib/tps";

const M = WorkbenchMsg;

function renderPillGroup<T extends string | number>(
  h: Html.H<WorkbenchMsgType>,
  label: string,
  options: ReadonlyArray<{ readonly value: T; readonly label: string }>,
  current: T,
  onPick: (value: T) => WorkbenchMsgType,
) {
  return h.div.class("flex flex-col gap-1.5").children(
    h.span
      .class("text-[11px] font-semibold uppercase tracking-wider text-muted-foreground")
      .children(label),
    h.div.class("flex flex-wrap gap-1.5").children(
      ...options.map((opt) =>
        FluidButton(h, {
          label: opt.label,
          variant: opt.value === current ? "primary" : "secondary",
          onPress: onPick(opt.value),
        }),
      ),
    ),
  );
}

export function TuneDialog(h: Html.H<WorkbenchMsgType>, model: WorkbenchModelType) {
  return KitDialog(h, {
    key: "tune-dialog",
    props: { open: model.tuneOpen, modal: true },
    onEmit: {
      RequestedOpen: () => undefined,
      RequestedClose: () => M.CloseTune(),
      Settled: () => undefined,
    },
    view: (dialog) =>
      h.div.class("contents").children(
        dialog.portal(h.div.class("ff-dialog-portal"))?.children(
          dialog.backdrop(h.div.class("ff-dialog-backdrop")),
          dialog.viewport(h.div.class("ff-dialog-viewport")).children(
            dialog.popup(h.div.class("ff-dialog-popup")).children(
              h.div
                .class(
                  "flex items-center justify-between gap-2 border-b border-border bg-surface-2 px-4 py-2.5",
                )
                .children(
                  dialog
                    .title(h.h2.class("m-0 text-[13.5px] font-semibold"))
                    .children("Stream Pacing & Display"),
                  dialog
                    .close(
                      h.button.class("ff-btn").attrs({ type: "button", "data-variant": "ghost" }),
                    )
                    .children("Close", KeyCap(h, "Esc")),
                ),
              h.div.class("flex max-h-[70vh] flex-col gap-4 overflow-y-auto p-4").children(
                h.div.class("flex items-center justify-between").children(
                  h.span
                    .class("text-[12.5px] font-medium text-foreground")
                    .children("Loop playback"),
                  FluidSwitch(h, {
                    key: "tune-loop-switch",
                    label: model.loop ? "On" : "Off",
                    checked: model.loop,
                    onToggle: (loop) => M.SetLoop({ loop }),
                  }),
                ),
                h.div.class("flex flex-col gap-1.5").children(
                  h.span
                    .class(
                      "text-[11px] font-semibold uppercase tracking-wider text-muted-foreground",
                    )
                    .children("Speed (tokens / sec)"),
                  h.div.class("flex flex-wrap items-center gap-1.5").children(
                    ...TPS_PRESETS.map((opt) =>
                      FluidButton(h, {
                        label: opt.short,
                        variant: opt.value === model.tps ? "primary" : "secondary",
                        onPress: M.SetTps({ tps: opt.value }),
                      }),
                    ),
                    h.div
                      .class(
                        "inline-flex items-center gap-1 rounded-md border border-border bg-surface-1 px-2 h-[31px]",
                      )
                      .children(
                        h.input
                          .class(
                            "w-[72px] bg-transparent font-mono text-[12px] text-foreground tabular-nums outline-none",
                          )
                          .value(String(model.tps))
                          .attrs({
                            type: "number",
                            min: String(TPS_MIN),
                            max: String(TPS_MAX),
                            step: "10",
                            "aria-label": "Custom speed in tokens per second",
                          })
                          .on("change", ({ value }) => {
                            const parsed = parseTps(value);
                            return parsed !== null ? M.SetTps({ tps: parsed }) : undefined;
                          }),
                        h.span
                          .class("font-mono text-[11px] text-muted-foreground")
                          .children("tok/s"),
                      ),
                  ),
                ),
                renderPillGroup(h, "Frame rate", FRAME_CAP_OPTIONS, model.frameCap, (frameCap) =>
                  M.SetFrameCap({ frameCap }),
                ),
                renderPillGroup(
                  h,
                  "Highlight mode",
                  DEADLINE_OPTIONS,
                  model.deadlineMode,
                  (deadlineMode) => M.SetDeadlineMode({ deadlineMode }),
                ),
                renderPillGroup(
                  h,
                  "Per-frame highlight budget",
                  BUDGET_OPTIONS,
                  model.budgetUs,
                  (budgetUs) => M.SetBudgetUs({ budgetUs }),
                ),
                renderPillGroup(
                  h,
                  "Simulated highlight lag (stress test)",
                  SIM_LAG_OPTIONS,
                  model.simLagUs,
                  (simLagUs) => M.SetSimLagUs({ simLagUs }),
                ),
                renderPillGroup(h, "Color depth", DEPTH_OPTIONS, model.depth, (depth) =>
                  M.SetDepth({ depth }),
                ),
                renderPillGroup(h, "Pane layout", LAYOUT_OPTIONS, model.layout, (layout) =>
                  M.SetLayout({ layout }),
                ),
              ),
            ),
          ),
        ),
      ),
  });
}
