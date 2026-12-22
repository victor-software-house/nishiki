import type { View } from "@effect/ui";
import { Button as KitButton, Select as KitSelect, Switch as KitSwitch } from "@effect/ui-kit";
import type { Html } from "@effect/ui/html";
import { SwatchDots } from "@/components/fluid-combobox";
import { FluidHoverMount } from "@/lib/fluid-hover";

export function KeyCap<Msg>(h: Html.H<Msg>, label: string) {
  return h.span.class("ff-keycap").attr("aria-hidden", "true").children(label);
}

export function GhostWeight<Msg>(h: Html.H<Msg>, text: string) {
  return h.span
    .class("ff-weight")
    .children(
      h.span.class("ff-ghost").attr("aria-hidden", "true").children(text),
      h.span.class("ff-label").children(text),
    );
}

export interface FluidButtonProps<Msg> {
  readonly label: string;
  readonly onPress: Msg;
  readonly variant?: "primary" | "secondary" | "ghost";
  readonly shortcut?: string;
  readonly iconOnly?: boolean;
  readonly title?: string;
  readonly active?: boolean;
  readonly disabled?: boolean;
  readonly className?: string;
}

export function FluidButton<Msg>(h: Html.H<Msg>, props: FluidButtonProps<Msg>) {
  const variant = props.variant ?? "secondary";
  return KitButton(h, {
    props: { disabled: props.disabled ?? false, type: "button" },
    onPress: props.onPress,
  })
    .class(`ff-btn ${props.className ?? ""}`.trim())
    .attrs({
      "data-variant": variant,
      "data-active": props.active ? "true" : "false",
      "data-icon-only": props.iconOnly ? "true" : "false",
      title: props.title ?? props.label,
      "aria-label": props.title ?? props.label,
    })
    .children(
      props.iconOnly ? props.label : GhostWeight(h, props.label),
      props.shortcut ? KeyCap(h, props.shortcut) : null,
    );
}

export interface FluidBadgeProps<Msg> {
  readonly text: string;
  readonly tone?: "neutral" | "good" | "warn";
  readonly dot?: boolean;
  readonly onPress?: Msg;
  readonly title?: string;
}

export function FluidBadge<Msg>(h: Html.H<Msg>, props: FluidBadgeProps<Msg>) {
  const tone = props.tone ?? "neutral";
  if (props.onPress !== undefined) {
    return KitButton(h, {
      props: { type: "button" },
      onPress: props.onPress,
    })
      .class("ff-badge ff-badge-btn")
      .attrs({
        "data-tone": tone,
        title: props.title ?? props.text,
      })
      .children(props.dot ? h.span.class("ff-dot").attr("aria-hidden", "true") : null, props.text);
  }
  return h.span
    .class("ff-badge")
    .attrs({ "data-tone": tone, title: props.title })
    .children(props.dot ? h.span.class("ff-dot").attr("aria-hidden", "true") : null, props.text);
}

export interface SelectOption {
  readonly value: string;
  readonly label: string;
  readonly group?: string;
  readonly swatches?: ReadonlyArray<string>;
}

export function FluidSelect<Msg>(
  h: Html.H<Msg>,
  props: {
    readonly key: string;
    readonly label: string;
    readonly value: string;
    readonly open: boolean;
    readonly items: ReadonlyArray<SelectOption>;
    readonly onOpenChange: (open: boolean) => Msg;
    readonly onPick: (value: string) => Msg;
    readonly widthClass?: string;
    readonly hideLabel?: boolean;
  },
) {
  const current = props.items.find((i) => i.value === props.value);
  const groups: Array<{ readonly title?: string; readonly items: Array<SelectOption> }> = [];
  for (const item of props.items) {
    const last = groups.at(-1);
    if (last && last.title === item.group) {
      last.items.push(item);
    } else {
      groups.push(
        item.group !== undefined ? { title: item.group, items: [item] } : { items: [item] },
      );
    }
  }

  return KitSelect(h, {
    key: props.key,
    props: {
      open: props.open,
      value: props.value,
      items: props.items.map(({ value, label }) => ({ value, label })),
      modal: false,
      alignItemWithTrigger: false,
      side: "bottom",
      align: "start",
      sideOffset: 5,
      collisionPadding: 8,
    },
    onEmit: {
      RequestedOpen: () => props.onOpenChange(true),
      RequestedClose: () => props.onOpenChange(false),
      Picked: ({ value }) => (typeof value === "string" ? props.onPick(value) : undefined),
      Settled: () => undefined,
    },
    view: (select) =>
      h.div.class("inline-flex items-center gap-1.5").children(
        h.span
          .class(
            props.hideLabel === true
              ? "sr-only"
              : "text-[11px] font-medium text-muted-foreground select-none",
          )
          .children(props.label),
        select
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
        select.positioner(h.div)?.children(
          select
            .popup(
              h.div
                .class("ff-popup")
                .attr("data-fluid-hover-container", "")
                .onMount(FluidHoverMount({ scope: props.key })),
            )
            .children(
              select.list(h.div).children(
                ...groups.flatMap((grp, gi) => {
                  const out: Array<View.Input<Msg>> = [];
                  if (grp.title) {
                    out.push(
                      h.div.key(`grp-${gi}`).class("ff-select-group-label").children(grp.title),
                    );
                  }
                  for (const item of grp.items) {
                    out.push(
                      select
                        .item({
                          value: item.value,
                          element: h.div
                            .key(item.value)
                            .class("ff-select-item")
                            .attr("data-fluid-hover-item", ""),
                        })
                        .children(
                          item.swatches ? SwatchDots(h, item.swatches) : null,
                          h.span.class("ff-select-item-label truncate").children(item.label),
                          item.value === props.value
                            ? h.span.class("ff-combobox-check").children("✔")
                            : null,
                        ),
                    );
                  }
                  return out;
                }),
              ),
            ),
        ),
      ),
  });
}

export function FluidSwitch<Msg>(
  h: Html.H<Msg>,
  props: {
    readonly key: string;
    readonly label: string;
    readonly checked: boolean;
    readonly onToggle: (checked: boolean) => Msg;
  },
) {
  return KitSwitch(h, {
    props: { checked: props.checked },
    onToggle: ({ checked }) => props.onToggle(checked),
    view: (parts) =>
      parts.root(h.button.key(props.key).class("ff-switch-row").attr("type", "button")).children(
        h.span
          .class("ff-switch-track")
          .attr("aria-hidden", "true")
          .children(parts.thumb(h.span.class("ff-switch-thumb"))),
        h.span.class("font-medium").children(props.label),
      ),
  });
}

export function formatThroughput(mibS: number): string {
  if (mibS >= 1) {
    return `${mibS.toFixed(1)} MiB/s`;
  }
  return `${(mibS * 1024).toFixed(1)} KiB/s`;
}
