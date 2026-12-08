import type { Html } from "@effect/ui/html";
import type { WorkbenchMsgType } from "@/app/model";
import { DOCS_URL, revealDelay } from "@/app/options";
import { MountCopyInstall } from "@/stage/install";

export function Hero(h: Html.H<WorkbenchMsgType>) {
  return h.section.class("hero").children(
    h.h1.children(
      h.span
        .class("ln1")
        .children(h.span.children("Perfect"), " ", h.span.class("hl").children("highlighting")),
      " ",
      h.span
        .class("ln2")
        .children(
          h.span.children("at"),
          " ",
          h.span.class("w").children("lightning"),
          " ",
          h.span.children("speed"),
          h.span.class("stop").children("."),
        ),
    ),
    h.p
      .class("lede rv")
      .attr("style", revealDelay(320))
      .children(
        "A syntax highlighter in Rust, written from scratch. Colours that match Shiki, built to keep up with streaming code.",
      ),
    h.div
      .class("row rv")
      .attr("style", revealDelay(400))
      .children(
        h.div
          .class("install glass")
          .children(
            h.b.children("$"),
            h.span.class("cmd").children("cargo add nishiki"),
            h.button
              .class("clip")
              .attrs({ type: "button", "aria-label": "Copy the install command", title: "Copy" })
              .onMount(MountCopyInstall({}))
              .children(h.span.class("ic ic-copy"), h.span.class("ic ic-check")),
          ),
        h.a
          .class("more")
          .attrs({ href: DOCS_URL, target: "_blank", rel: "noopener noreferrer" })
          .children("Read the docs ", h.u.children("→")),
      ),
  );
}
