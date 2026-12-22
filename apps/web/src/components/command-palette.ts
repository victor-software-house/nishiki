import { Dialog as KitDialog } from "@effect/ui-kit";
import type { Html } from "@effect/ui/html";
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

  const byGroup = new Map<string, Array<CommandItem<Msg>>>();
  for (const item of filtered.slice(0, 48)) {
    const items = byGroup.get(item.group);
    if (items) {
      items.push(item);
    } else {
      byGroup.set(item.group, [item]);
    }
  }
  const grouped = [...byGroup].map(([group, items]) => ({ group, items }));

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
            dialog.popup(h.div.class("ff-dialog-popup palette")).children(
              dialog.title(h.h2.class("sr-only")).children("Command palette"),
              h.div.class("palette-query").children(
                h.span.class("palette-prompt").children(">"),
                dialog.initialFocus(
                  h.input
                    .class("palette-input")
                    .value(props.query)
                    .attrs({
                      type: "text",
                      placeholder: "Search commands, scenarios and themes…",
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
                .class("palette-list")
                .attr("data-fluid-hover-container", "")
                .onMount(FluidHoverMount({ scope: "command-palette" }))
                .children(
                  grouped.length === 0
                    ? h.div.class("palette-empty").children("No matching commands.")
                    : grouped.flatMap((grp) => [
                        h.div
                          .key(`cg-${grp.group}`)
                          .class("ff-select-group-label")
                          .children(grp.group),
                        ...grp.items.map((item) =>
                          h.button
                            .key(item.id)
                            .class("ff-select-item")
                            .attrs({
                              type: "button",
                              "data-fluid-hover-item": "",
                            })
                            .on("click", props.onPick(item.msg))
                            .children(
                              h.div
                                .class("palette-label")
                                .children(
                                  h.span.class("truncate").children(item.label),
                                  item.hint
                                    ? h.span.class("palette-hint truncate").children(item.hint)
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
