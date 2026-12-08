import { Mount } from "@effect/ui";
import type { Html } from "@effect/ui/html";
import type { WorkbenchModelType, WorkbenchMsgType } from "@/app/model";
import { WorkbenchMsg } from "@/app/model";
import { revealDelay, scenarioOptions, TPS_PRESETS } from "@/app/options";
import { MountGhosttyStream } from "@/app/stream-mount";
import { Hero } from "@/app/views/hero";
import { OptionsDock } from "@/app/views/options-dock";
import { FluidSelect } from "@/components/ui";
import { stageLook } from "@/stage/look";
import { MountSceneCaption } from "@/stage/scenes";
import { MountLaneMetrics, MountPlaybarScrubber, MountStreamMeter } from "@/stream/hud-mount";

const M = WorkbenchMsg;
type H = Html.H<WorkbenchMsgType>;

function Transport(h: H, model: WorkbenchModelType) {
  const preset = TPS_PRESETS.find((p) => p.value === model.tps);
  const nextPreset =
    TPS_PRESETS[(TPS_PRESETS.findIndex((p) => p.value === model.tps) + 1) % TPS_PRESETS.length];
  return h.div.class("foot").children(
    h.div.class("plays").children(
      h.button
        .class("play")
        .attrs({
          type: "button",
          "aria-label": model.paused ? "Play (Space)" : "Pause (Space)",
          title: model.paused ? "Play (Space)" : "Pause (Space)",
        })
        .on("click", () => M.TogglePause())
        .children(
          h.span.class(model.paused ? "ic ic-play" : "ic ic-pause").attr("aria-hidden", "true"),
        ),
      h.button
        .class("play")
        .attrs({ type: "button", "aria-label": "Restart (R)", title: "Restart (R)" })
        .on("click", () => M.RestartStream())
        .children(h.span.class("ic ic-restart").attr("aria-hidden", "true")),
    ),
    h.div.class("track").onMount(MountPlaybarScrubber({})),
    h.div.class("sep").attr("aria-hidden", "true"),
    h.button
      .class("speed")
      .attrs({ type: "button", title: "Change the speed" })
      .on("click", () => M.SetTps({ tps: nextPreset?.value ?? 150 }))
      .children(
        `${model.tps.toLocaleString("en-US")} tok/s`,
        h.span.children(preset ? ` · ${preset.label.split(" · ")[1] ?? ""}` : " · custom"),
      ),
  );
}

function LaneWindow(
  h: H,
  model: WorkbenchModelType,
  lane: "fast" | "zero",
  withTransport: boolean,
) {
  return h.section
    .key(`win-${lane}`)
    .class("win glass rv")
    .attr("style", revealDelay(460))
    .children(
      h.div.class("strip").children(
        h.div.class("dots").attr("aria-hidden", "true").children(h.i, h.i, h.i),
        h.div.class("path").children(
          FluidSelect(h, {
            key: `sel-scenario-${lane}`,
            label: "Scenario",
            hideLabel: true,
            value: model.scenario,
            open: model.openSelect === `scenario-${lane}`,
            items: scenarioOptions(model),
            onOpenChange: (open) => M.SetOpenSelect({ key: open ? `scenario-${lane}` : null }),
            onPick: (scenario) => M.SetScenario({ scenario }),
          }),
        ),
        h.b.class("lane").children(lane === "fast" ? "Stability::Fast" : "Stability::ZeroFlicker"),
        h.div
          .class("where")
          .onMount(
            MountLaneMetrics({ lane }).pipe(Mount.map(({ side }) => M.OpenFlickerDrawer({ side }))),
          ),
      ),
      h.div
        .class("view term-host")
        .onMount(
          MountGhosttyStream({ lane, theme: model.theme }).pipe(
            Mount.map((ev) => M.ResizedStream({ cols: ev.cols, rows: ev.rows })),
          ),
        ),
      withTransport ? Transport(h, model) : null,
    );
}

function ThemeRow(h: H, model: WorkbenchModelType) {
  return h.div.class("themes").children(
    ...stageLook.featuredThemes().map((t) =>
      h.button
        .key(t.name)
        .class("sw")
        .attrs({
          type: "button",
          title: t.name,
          "aria-label": `Theme ${t.name}`,
          "aria-pressed": t.name === model.theme ? "true" : "false",
          style: `background: linear-gradient(135deg, ${t.swatches[0]} 0 50%, ${t.swatches[1]} 50% 100%)`,
        })
        .on("click", () => M.SetTheme({ theme: t.name })),
    ),
  );
}

export function StreamTab(h: H, model: WorkbenchModelType) {
  const compare = model.layout === "split";
  const lanes: ReadonlyArray<"fast" | "zero"> =
    model.layout === "split" ? ["fast", "zero"] : [model.layout === "fast" ? "fast" : "zero"];
  return h.section
    .key("tab-stream")
    .class(model.tab === "stream" ? "tab scene" : "hidden")
    .children(
      h.div.class("frame").children(
        Hero(h),
        h.div
          .class("stage")
          .attr("data-compare", String(compare))
          .children(...lanes.map((lane) => LaneWindow(h, model, lane, !compare))),
        compare
          ? h.div
              .class("transport glass rv")
              .attr("style", revealDelay(860))
              .children(Transport(h, model))
          : null,
        h.footer
          .class("under rv")
          .attr("style", revealDelay(920))
          .children(
            h.div
              .class("slot")
              .children(
                h.span
                  .class("facts")
                  .children("Shiki-exact · nothing fetched at run time · MIT or Apache-2.0"),
                h.span
                  .class("live")
                  .children(
                    h.i.attr("aria-hidden", "true"),
                    h.span.class("meter").onMount(MountStreamMeter({})),
                  ),
              ),
            h.div.class("tools").children(
              ThemeRow(h, model),
              h.button
                .class("prog")
                .attrs({ type: "button", "aria-expanded": model.optionsOpen ? "true" : "false" })
                .on("click", () => M.ToggleOptions())
                .children("Options"),
              h.button
                .class("prog")
                .attrs({ type: "button", title: "Commands" })
                .on("click", () => M.OpenPalette())
                .children("⌘K"),
              h.span.class("caption").attr("data-on", "false").onMount(MountSceneCaption({})),
            ),
          ),
        model.optionsOpen ? OptionsDock(h, model) : null,
      ),
    );
}
