import type { View } from "@effect/ui";
import type { Html } from "@effect/ui/html";
import { Combobox as KitCombobox } from "@effect/ui-kit";
import { FluidHoverMount } from "@/lib/fluid-hover";

/** One option of a `FluidCombobox`. `swatches` draws colour dots before its label. */
export interface ComboboxOption {
  readonly value: string;
  readonly label: string;
  readonly group?: string;
  readonly hint?: string;
  readonly swatches?: ReadonlyArray<string>;
}

export interface FluidComboboxProps<Msg> {
  readonly key: string;
  /** The control's name, for its trigger and its popup. */
  readonly label: string;
  readonly value: string;
  readonly open: boolean;
  readonly query: string;
  readonly items: ReadonlyArray<ComboboxOption>;
  /** The options that match `query`, from the consumer's own filter. */
  readonly filtered: ReadonlyArray<ComboboxOption>;
  readonly placeholder: string;
  readonly emptyText: string;
  readonly onOpen: Msg;
  readonly onClose: Msg;
  readonly onQuery: (query: string) => Msg;
  readonly onPick: (value: string) => Msg;
  readonly widthClass?: string;
}

export function SwatchDots<Msg>(h: Html.H<Msg>, colors: ReadonlyArray<string>) {
  return h.span
    .class("ff-swatches")
    .attr("aria-hidden", "true")
    .children(
      ...colors.map((color, i) =>
        h.span.key(`dot-${i}`).class("ff-swatch").style({ backgroundColor: color }),
      ),
    );
}

function kitItems(options: ReadonlyArray<ComboboxOption>) {
  return options.map(({ value, label, group }) =>
    group === undefined ? { value, label } : { value, label, group },
  );
}

/**
 * A compact picker whose search field opens inside its popup.
 *
 * The trigger shows the current choice, such as `Auto ▾`.
 * The popup's field takes focus, typing filters at once, and Enter or a click picks and closes.
 * Escape closes it, and focus returns to the trigger.
 */
export function FluidCombobox<Msg>(h: Html.H<Msg>, props: FluidComboboxProps<Msg>) {
  const current = props.items.find((item) => item.value === props.value);
  const byValue = new Map(props.filtered.map((item) => [item.value, item]));

  return KitCombobox(h, {
    key: props.key,
    props: {
      open: props.open,
      inputValue: props.query,
      value: props.value,
      items: kitItems(props.items),
      filteredItems: kitItems(props.filtered),
      filter: "none",
      inputInPopup: true,
      modal: false,
      autoHighlight: true,
      highlightItemOnHover: true,
      side: "bottom",
      align: "start",
      sideOffset: 5,
      collisionPadding: 8,
    },
    onEmit: {
      RequestedOpen: () => props.onOpen,
      RequestedClose: () => props.onClose,
      RequestedInputValue: ({ inputValue }) => props.onQuery(inputValue),
      Picked: ({ value }) => (typeof value === "string" ? props.onPick(value) : undefined),
      Highlighted: () => undefined,
      Settled: () => undefined,
    },
    view: (combobox) => {
      const option = (value: string) => {
        const item = byValue.get(value);
        return combobox
          .item({
            value,
            element: h.div.key(value).class("ff-select-item").attr("data-fluid-hover-item", ""),
          })
          .children(
            item?.swatches ? SwatchDots(h, item.swatches) : null,
            h.span.class("truncate").children(item?.label ?? value),
            item?.hint ? h.span.class("ff-combobox-hint").children(item.hint) : null,
            combobox
              .itemIndicator({ value, element: h.span.class("ff-combobox-check") })
              ?.children("✔"),
          );
      };
      const rows: Array<View.Input<Msg>> = combobox.groups.flatMap((group) => {
        const items = group.items.map((item) => option(item.value));
        if (group.key === undefined) {
          return items;
        }
        return [
          combobox
            .group({ element: h.div.key(`group-${group.key}`), group: group.key })
            .children(
              combobox
                .groupLabel({ element: h.div.class("ff-select-group-label"), group: group.key })
                .children(group.key),
              ...items,
            ),
        ];
      });
      return h.div.class("ff-combobox").children(
        combobox.label(h.div.class("sr-only")).children(props.label),
        combobox
          .trigger(
            h.button
              .class(`ff-select-trigger ${props.widthClass ?? ""}`.trim())
              .attr("aria-label", props.label),
          )
          .children(
            current?.swatches ? SwatchDots(h, current.swatches) : null,
            h.span.class("truncate").children(current?.label ?? props.value),
            h.span.class("ff-select-caret").attr("aria-hidden", "true").children("▾"),
          ),
        combobox.positioner(h.div).children(
          combobox
            .popup(
              h.div
                .class("ff-popup ff-combobox-popup")
                .attr("data-fluid-hover-container", "")
                .onMount(FluidHoverMount({ scope: props.key })),
            )
            .children(
              combobox.input(
                h.input
                  .class("ff-combobox-input")
                  .attrs({ type: "text", placeholder: props.placeholder })
                  .attr("aria-label", `Search ${props.label.toLowerCase()}`),
              ),
              combobox.list(h.div.class("ff-combobox-list")).children(...rows),
              combobox.listEmpty
                ? combobox.empty(h.div.class("ff-combobox-empty")).children(props.emptyText)
                : null,
            ),
        ),
      );
    },
  });
}
