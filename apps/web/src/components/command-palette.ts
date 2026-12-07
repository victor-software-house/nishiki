import type { Html } from "@effect/ui/html";
import { Dialog as KitDialog } from "@effect/ui-kit";
import { KeyCap } from "@/components/ui";
import { FluidHoverMount } from "@/lib/fluid-hover";

export interface CommandItem<Msg> {
  readonly id: string;
  readonly group: string;
  readonly label: string;
  readonly hint?: string;
  readonly shortcut?: string;
  readonly msg: Msg;
}

export function CommandPalette<Msg>(
  h: Html.H<Msg>,
  props: {
    readonly open: boolean;
    readonly query: string;
    readonly items: ReadonlyArray<CommandItem<Msg>>;
    readonly onQuery: (query: string) => Msg;
    readonly onClose: Msg;
    readonly onPick: (msg: Msg) => Msg;
  },
) {
  const needle = props.query.trim().toLowerCase();
  const filtered = needle
    ? props.items.filter(
        (it) =>
          it.label.toLowerCase().includes(needle) ||
          it.group.toLowerCase().includes(needle) ||
          (it.hint?.toLowerCase().includes(needle) ?? false),
      )
    : props.items;

  const grouped: Array<{ readonly group: string; readonly items: Array<CommandItem<Msg>> }> = [];
  for (const item of filtered.slice(0, 48)) {
    const last = grouped.at(-1);
    if (last && last.group === item.group) {
      last.items.push(item);
    } else {
      grouped.push({ group: item.group, items: [item] });
    }
  }

  return KitDialog(h, {
    key: "cmd-palette",
    props: { open: props.open, modal: true },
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
              dialog.title(h.h2.class("sr-only")).children("Command palette"),
              h.div
                .class("flex items-center gap-2 border-b border-border px-3 py-2.5 bg-surface-2")
                .children(
                  h.span.class("font-mono text-xs text-muted-foreground select-none").children(">"),
                  dialog.initialFocus(
                    h.input
                      .class(
                        "w-full bg-transparent text-[13px] text-foreground placeholder:text-muted-foreground outline-none",
                      )
                      .value(props.query)
                      .attrs({
                        type: "text",
                        placeholder:
                          "Jump to scenario, theme, speed (tok/s), depth, or flicker event...",
                        "aria-label": "Filter commands",
                      })
                      .on("input", ({ value }) => props.onQuery(value))
                      .on("keydown", ({ key }) => {
                        if (key === "Enter" && filtered[0]) {
                          return props.onPick(filtered[0].msg);
                        }
                        return undefined;
                      }),
                  ),
                  KeyCap(h, "Esc"),
                ),
              h.div
                .class("max-h-[340px] overflow-y-auto p-1.5")
                .attr("data-fluid-hover-container", "")
                .onMount(FluidHoverMount({}))
                .children(
                  grouped.length === 0
                    ? h.div
                        .class("px-3 py-6 text-center text-xs text-muted-foreground")
                        .children("No matching commands.")
                    : grouped.flatMap((grp) => [
                        h.div
                          .key(`cg-${grp.group}`)
                          .class("ff-select-group-label")
                          .children(grp.group),
                        ...grp.items.map((item) =>
                          h.button
                            .key(item.id)
                            .class("ff-select-item w-full border-0 bg-transparent text-left")
                            .attrs({
                              type: "button",
                              "data-fluid-hover-item": "",
                            })
                            .on("click", props.onPick(item.msg))
                            .children(
                              h.div
                                .class("flex min-w-0 items-center gap-2")
                                .children(
                                  h.span.class("truncate text-[12px]").children(item.label),
                                  item.hint
                                    ? h.span
                                        .class(
                                          "truncate font-mono text-[10.5px] text-muted-foreground",
                                        )
                                        .children(item.hint)
                                    : null,
                                ),
                              item.shortcut ? KeyCap(h, item.shortcut) : null,
                            ),
                        ),
                      ]),
                ),
            ),
          ),
        ),
      ),
  });
}
