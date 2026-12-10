import type { Html } from "@effect/ui/html";
import type { WorkbenchModelType, WorkbenchMsgType } from "@/app/model";
import { WorkbenchMsg } from "@/app/model";
import { DOCS_URL, GITHUB_URL, revealDelay, TABS, X_URL } from "@/app/options";

const M = WorkbenchMsg;

export function StageHeader(h: Html.H<WorkbenchMsgType>, model: WorkbenchModelType) {
  return h.header
    .class("top rv")
    .attr("style", revealDelay(0))
    .children(
      h.a
        .class("mark")
        .attrs({ href: GITHUB_URL, target: "_blank", rel: "noopener noreferrer" })
        .children(model.title, h.i.children("錦")),
      h.nav
        .class("nav")
        .attr("aria-label", "Primary")
        .children(
          h.div
            .class("tabs")
            .attr("role", "tablist")
            .attr("aria-label", "Views")
            .children(
              ...TABS.map((t) =>
                h.button
                  .key(t.value)
                  .attrs({
                    type: "button",
                    role: "tab",
                    "aria-selected": model.tab === t.value ? "true" : "false",
                  })
                  .on("click", () => M.SetTab({ tab: t.value }))
                  .children(
                    h.span.class(`ic ic-tab-${t.value}`).attr("aria-hidden", "true"),
                    t.label,
                  ),
              ),
            ),
        ),
      h.span.class("nav-sep").attr("aria-hidden", "true"),
      h.div.class("actions").children(
        h.a
          .class("round")
          .attrs({
            href: DOCS_URL,
            target: "_blank",
            rel: "noopener noreferrer",
            title: "Docs (docs.rs)",
            "aria-label": "Docs",
          })
          .children(h.span.class("ic ic-docs").attr("aria-hidden", "true")),
        h.a
          .class("round")
          .attrs({
            href: X_URL,
            target: "_blank",
            rel: "noopener noreferrer",
            title: "@verymuchvictor on X",
            "aria-label": "X (@verymuchvictor)",
          })
          .children(h.span.class("ic ic-x").attr("aria-hidden", "true")),
        h.a
          .class("round")
          .attrs({
            href: GITHUB_URL,
            target: "_blank",
            rel: "noopener noreferrer",
            title: "GitHub",
            "aria-label": "GitHub",
          })
          .children(h.span.class("ic ic-github").attr("aria-hidden", "true")),
        h.span.class("nav-sep").attr("aria-hidden", "true"),
        h.button
          .class("round")
          .attrs({
            type: "button",
            title: "Commands (⌘K)",
            "aria-label": "Open the command palette",
          })
          .on("click", () => M.OpenPalette())
          .children(h.span.class("ic ic-command").attr("aria-hidden", "true")),
        h.button
          .class("round")
          .attrs({
            type: "button",
            title: "Change the photograph (B)",
            "aria-label": "Change the photograph",
          })
          .on("click", () => M.SetBackdrop({ backdrop: model.backdrop + 1 }))
          .children(h.span.class("ic ic-photo").attr("aria-hidden", "true")),
      ),
    );
}
