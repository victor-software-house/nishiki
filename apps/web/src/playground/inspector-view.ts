import type { Html } from "@effect/ui/html";
import { FluidIconButton } from "@/components/fluid-tooltip";
import { editorSurfaceBg } from "@/playground/editor-paint";
import { INSPECTOR_HINT, INSPECTOR_ID, tokenSpanSummary } from "@/playground/inspector";
import { PlaygroundPanelMessage } from "@/playground/playground-model";
import type { InspectedToken, PlaygroundPanelModel } from "@/playground/playground-model";

type H = Html.H<PlaygroundPanelMessage>;
const M = PlaygroundPanelMessage;

const SECTION_TITLE = "text-[10px] font-semibold uppercase tracking-wider text-muted-foreground";
const SWATCH = "inline-block h-3 w-3 rounded-sm border border-border";
const MONO_ROW = "flex items-center gap-2 font-mono text-[11.5px]";

function TokenDetails(h: H, inspected: InspectedToken) {
  const { token } = inspected;
  return h.div.class("flex flex-col").children(
    h.div.class("flex flex-col items-start gap-1.5 border-b border-border px-3.5 py-2.5").children(
      h.code
        .class("rounded border border-border px-1.5 py-0.5 font-mono text-[12px] font-semibold")
        .style({ color: token.fg, backgroundColor: editorSurfaceBg(inspected.themeBg) })
        .children(JSON.stringify(inspected.text)),
      h.span
        .class("font-mono text-[11px] text-muted-foreground tabular-nums")
        .children(tokenSpanSummary(inspected)),
    ),
    h.div.class("flex flex-col gap-4 px-3.5 py-3").children(
      h.div.class("flex flex-col gap-1").children(
        h.div.class(SECTION_TITLE).children("TextMate Scope Stack"),
        h.ol.class("m-0 flex flex-col gap-0.5 pl-4 font-mono text-[11.5px]").children(
          ...token.scopes.map((scope, i) =>
            h.li
              .key(`scope-${i}`)
              .class(i === 0 ? "text-foreground font-semibold" : "text-muted-foreground")
              .children(scope),
          ),
        ),
      ),
      h.div
        .class("flex flex-col gap-1.5")
        .children(
          h.div.class(SECTION_TITLE).children("Theme::explain"),
          h.div
            .class(MONO_ROW)
            .children(
              h.span.class(SWATCH).style({ backgroundColor: token.fg }),
              h.span
                .class("text-foreground")
                .children(`${token.fg} ← ${token.fgSelector ?? "(theme default)"}`),
            ),
          token.bg === null
            ? null
            : h.div
                .class(MONO_ROW)
                .children(
                  h.span.class(SWATCH).style({ backgroundColor: token.bg }),
                  h.span
                    .class("text-muted-foreground")
                    .children(`bg ${token.bg} ← ${token.bgSelector ?? "(rule)"}`),
                ),
          token.font.length === 0
            ? null
            : h.div
                .class("font-mono text-[11.5px] text-muted-foreground")
                .children(`font: ${token.font.join(", ")} ← ${token.fontSelector ?? "(default)"}`),
          h.div
            .class("font-mono text-[11px] text-muted-foreground")
            .children(
              `style: nk-s-${token.styleId} · ${inspected.themeName} (${inspected.themeScheme})`,
            ),
        ),
    ),
  );
}

/** The token the inspector shows: the hovered one, else the caret's, else the first. */
export function shownToken(model: PlaygroundPanelModel): InspectedToken | null {
  return model.hoverToken ?? model.caretToken ?? model.previewToken;
}

/**
 * The token inspector at the right of the playground body, or a drawer over the code.
 *
 * Escape closes the drawer; `update` ignores it beside the code.
 */
export function InspectorPanel(h: H, model: PlaygroundPanelModel) {
  const shown = shownToken(model);
  return h.div
    .class("nk-pg-inspector-cell")
    .attr("inert", model.inspectorOpen ? undefined : "")
    .children(
      h.aside
        .id(INSPECTOR_ID)
        .class("nk-pg-inspector")
        .attr("aria-label", "Token scope inspector")
        .on("keydown", ({ key }) => (key === "Escape" ? M.PressedInspectorEscape() : undefined))
        .children(
          h.div.class("nk-pg-inspector-head").children(
            h.span.class("nk-pg-inspector-title").children("Token inspector"),
            FluidIconButton(h, {
              key: "tip-close-inspector",
              label: "Close token inspector",
              open: model.tip === "close-inspector",
              onOpen: M.RequestedOpenTooltip({ tip: "close-inspector" }),
              onClose: M.RequestedCloseTooltip({ tip: "close-inspector" }),
              onPress: M.ClickedCloseInspector(),
              icons: ["ic-close"],
            }),
          ),
          h.div
            .class("nk-pg-inspector-body")
            .attrs({ tabindex: "0", role: "region", "aria-label": "Token details" })
            .children(
              shown === null
                ? h.div
                    .class("text-[11.5px] text-muted-foreground px-3.5 py-2.5 leading-5")
                    .children(INSPECTOR_HINT)
                : TokenDetails(h, shown),
            ),
        ),
    );
}
