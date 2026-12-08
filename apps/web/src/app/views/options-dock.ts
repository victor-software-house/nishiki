import type { Html } from "@effect/ui/html";
import type { WorkbenchModelType, WorkbenchMsgType } from "@/app/model";
import { WorkbenchMsg } from "@/app/model";
import {
  countActiveTuningOverrides,
  LAYOUT_OPTIONS,
  SPARK_OPTIONS,
  TPS_PRESETS,
} from "@/app/options";
import { SparklineMount } from "@/components/sparkline";
import type { SelectOption } from "@/components/ui";
import { FluidSelect } from "@/components/ui";
import { PLAIN_BACKDROP, SCENES } from "@/stage/scenes";

const M = WorkbenchMsg;
type H = Html.H<WorkbenchMsgType>;

export function Segmented<T extends string | number>(
  h: H,
  label: string,
  options: ReadonlyArray<{ readonly value: T; readonly label: string }>,
  current: T,
  onPick: (value: T) => WorkbenchMsgType,
) {
  return h.div.class("grp").children(
    h.span.class("lab").children(label),
    h.div
      .class("seg")
      .attr("role", "group")
      .attr("aria-label", label)
      .children(
        ...options.map((opt) =>
          h.button
            .key(String(opt.value))
            .attrs({ type: "button", "aria-pressed": opt.value === current ? "true" : "false" })
            .on("click", () => onPick(opt.value))
            .children(opt.label),
        ),
      ),
  );
}

export function OptionsDock(h: H, model: WorkbenchModelType) {
  const themeOptions: Array<SelectOption> = model.themes.map((t) => ({ value: t, label: t }));
  return h.div
    .key("dock")
    .class("dock")
    .attr("role", "toolbar")
    .attr("aria-label", "Options")
    .children(
      h.div.class("grp").children(
        h.span.class("lab").children("Scene"),
        h.div.class("thumbs").children(
          ...SCENES.map((s, i) =>
            h.button
              .key(String(i))
              .attrs({
                type: "button",
                title: s.caption || "No photograph",
                "aria-label": s.caption || "No photograph",
                "aria-pressed": i === model.backdrop ? "true" : "false",
                style: s.photo
                  ? `background-image: url(${s.photo.thumb})`
                  : `background: ${PLAIN_BACKDROP}`,
              })
              .on("click", () => M.SetBackdrop({ backdrop: i })),
          ),
        ),
      ),
      Segmented(h, "Layout", LAYOUT_OPTIONS, model.layout, (layout) => M.SetLayout({ layout })),
      Segmented(h, "Sparks", SPARK_OPTIONS, model.sparks, (sparks) => M.SetSparks({ sparks })),
      Segmented(
        h,
        "Speed",
        TPS_PRESETS.map((p) => ({ value: p.value, label: p.short })),
        model.tps,
        (tps) => M.SetTps({ tps }),
      ),
      Segmented(
        h,
        "Highlight",
        [
          { value: "wait", label: "Hold" },
          { value: "raw-delta", label: "Best-effort" },
        ] as const,
        model.deadlineMode,
        (deadlineMode) => M.SetDeadlineMode({ deadlineMode }),
      ),
      h.div.class("grp").children(
        h.span.class("lab").children("Theme"),
        FluidSelect(h, {
          key: "sel-theme",
          label: "Theme",
          hideLabel: true,
          value: model.theme,
          open: model.openSelect === "theme",
          items: themeOptions,
          onOpenChange: (open) => M.SetOpenSelect({ key: open ? "theme" : null }),
          onPick: (theme) => M.SetTheme({ theme }),
        }),
      ),
      h.div
        .class("grp p99")
        .attr("title", "Live p99 latency per frame: Fast and ZeroFlicker")
        .children(
          h.span.class("lab").children("p99"),
          h.canvas.class("spark").onMount(SparklineMount({})),
        ),
      h.div.class("grp").children(
        h.button
          .class("tunebtn")
          .attrs({ type: "button", title: "Frame cap, budget, lag, depth and loop" })
          .on("click", () => M.ToggleTune())
          .children(
            h.span.class("ic ic-tune").attr("aria-hidden", "true"),
            countActiveTuningOverrides(model) > 0
              ? `Tune (${countActiveTuningOverrides(model)})`
              : "Tune",
          ),
        h.button
          .class("tunebtn")
          .attrs({ type: "button", title: "Export an asciinema v2 recording" })
          .on("click", () => M.ExportCast())
          .children(".cast"),
      ),
    );
}
