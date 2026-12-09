import type { Html } from "@effect/ui/html";
import { Dialog as KitDialog } from "@effect/ui-kit";
import { KeyCap } from "@/components/ui";
import { FluidHoverMount } from "@/lib/fluid-hover";
import type { FlickerEntry } from "@/stream/store";

export function FlickerInspector<Msg>(
  h: Html.H<Msg>,
  props: {
    readonly openSide: string | null;
    readonly events: ReadonlyArray<FlickerEntry>;
    readonly onClose: Msg;
    readonly onJumpMs: (targetMs: number) => Msg;
  },
) {
  const side = props.openSide;
  const items = side ? props.events.filter((ev) => ev.side === side) : [];

  return KitDialog(h, {
    key: "flicker-inspector",
    props: { open: side !== null, modal: true },
    onEmit: {
      RequestedOpen: () => undefined,
      RequestedClose: () => props.onClose,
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
                  "flex items-center justify-between gap-2 border-b border-border px-3.5 py-2.5 bg-surface-2",
                )
                .children(
                  dialog
                    .title(h.h2.class("m-0 text-[13px] font-semibold text-[var(--warn)]"))
                    .children(`${side ?? ""} recolor flickers (${items.length} events)`),
                  dialog
                    .close(
                      h.button.class("ff-btn").attrs({ type: "button", "data-variant": "ghost" }),
                    )
                    .children("Close", KeyCap(h, "Esc")),
                ),
              h.div
                .class("px-3.5 py-2 text-[11.5px] text-muted-foreground border-b border-border")
                .children(
                  "Committed non-whitespace cells whose ANSI color changed as later bytes arrived. " +
                    "Click any event to pause and jump both panes to that chunk.",
                ),
              h.div
                .class("max-h-[340px] overflow-y-auto p-2 flex flex-col gap-1")
                .attr("data-fluid-hover-container", "")
                .onMount(FluidHoverMount({ scope: "flicker-inspector" }))
                .children(
                  items.length === 0
                    ? h.div
                        .class("px-3 py-6 text-center text-xs text-muted-foreground")
                        .children("No flicker events recorded.")
                    : items.map((ev, idx) =>
                        h.button
                          .key(`fl-${ev.chunk}-${ev.line}-${idx}`)
                          .class(
                            [
                              "flex w-full flex-col gap-0.5 rounded-md border border-border",
                              "bg-surface-1 px-2.5 py-1.5 text-left cursor-pointer",
                            ].join(" "),
                          )
                          .attrs({
                            type: "button",
                            "data-fluid-hover-item": "",
                          })
                          .on("click", props.onJumpMs(ev.targetMs))
                          .children(
                            h.div
                              .class(
                                "flex items-center justify-between gap-2 font-mono text-[11px]",
                              )
                              .children(
                                h.span
                                  .class("text-foreground font-medium")
                                  .children(`L${ev.line} · chunk ${ev.chunk} · "${ev.text}"`),
                                h.span.class("text-[var(--warn)]").children(`${ev.cells} cells`),
                              ),
                            h.div
                              .class("truncate font-mono text-[10.5px] text-muted-foreground")
                              .children(ev.preview),
                          ),
                      ),
                ),
            ),
          ),
        ),
      ),
  });
}
