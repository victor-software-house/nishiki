import type { View } from "@effect/ui";
import type { Html } from "@effect/ui/html";
import {
  Select as KitSelect,
  Slider as KitSlider,
  Switch as KitSwitch,
  Tabs as KitTabs,
} from "@effect/ui-kit";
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
  return h.button
    .class(`ff-btn ${props.className ?? ""}`.trim())
    .attrs({
      type: "button",
      "data-variant": variant,
      "data-active": props.active ? "true" : "false",
      "data-icon-only": props.iconOnly ? "true" : "false",
      title: props.title ?? props.label,
      "aria-label": props.title ?? props.label,
      disabled: props.disabled ? "" : undefined,
    })
    .on("click", props.onPress)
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
    return h.button
      .class("ff-badge ff-badge-btn")
      .attrs({
        type: "button",
        "data-tone": tone,
        title: props.title ?? props.text,
      })
      .on("click", props.onPress)
      .children(props.dot ? h.span.class("ff-dot").attr("aria-hidden", "true") : null, props.text);
  }
  return h.span
    .class("ff-badge")
    .attrs({ "data-tone": tone, title: props.title })
    .children(props.dot ? h.span.class("ff-dot").attr("aria-hidden", "true") : null, props.text);
}

export interface TabOption {
  readonly value: string;
  readonly label: string;
  readonly shortcut?: string;
}

export function FluidTabs<Msg>(
  h: Html.H<Msg>,
  props: {
    readonly key: string;
    readonly value: string;
    readonly label: string;
    readonly items: ReadonlyArray<TabOption>;
    readonly onSelect: (value: string) => Msg;
  },
) {
  return KitTabs(h, {
    key: props.key,
    props: {
      value: props.value,
      tabs: props.items.map(({ value }) => ({ value })),
      keepMounted: true,
    },
    onEmit: {
      Selected: ({ value }) => props.onSelect(value),
    },
    view: (tabs) =>
      tabs.root(h.div).children(
        tabs
          .list(
            h.div
              .class("ff-tabs-list")
              .attrs({ "aria-label": props.label, "data-fluid-hover-container": "" })
              .onMount(FluidHoverMount({})),
          )
          .children(
            tabs.indicator(h.div.class("ff-tabs-indicator")),
            ...props.items.map((item) =>
              tabs
                .tab({
                  value: item.value,
                  element: h.button
                    .key(item.value)
                    .class("ff-tab")
                    .attr("data-fluid-hover-item", ""),
                })
                .children(
                  GhostWeight(h, item.label),
                  item.shortcut ? KeyCap(h, item.shortcut) : null,
                ),
            ),
          ),
      ),
  });
}

export interface SelectOption {
  readonly value: string;
  readonly label: string;
  readonly group?: string;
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
          .class("text-[11px] font-medium text-muted-foreground select-none")
          .children(props.label),
        select
          .trigger(
            h.button
              .class(`ff-select-trigger ${props.widthClass ?? ""}`.trim())
              .attr("aria-label", props.label),
          )
          .children(
            h.span.class("truncate").children(current?.label ?? props.value),
            h.span
              .class("text-[10px] text-muted-foreground")
              .attr("aria-hidden", "true")
              .children("▾"),
          ),
        select.positioner(h.div)?.children(
          select
            .popup(
              h.div
                .class("ff-popup")
                .attr("data-fluid-hover-container", "")
                .onMount(FluidHoverMount({})),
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
                          h.span.class("truncate").children(item.label),
                          item.value === props.value
                            ? h.span.class("text-[11px] text-[var(--fluid-accent)]").children("✔")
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

export function FluidScrubber<Msg>(
  h: Html.H<Msg>,
  props: {
    readonly value: number;
    readonly max: number;
    readonly disabled?: boolean;
    readonly onScrub: (value: number) => Msg;
  },
) {
  const safeMax = Math.max(1, props.max);
  const clamped = Math.max(0, Math.min(safeMax, props.value));
  return KitSlider(h, {
    key: "lockstep-scrubber",
    props: {
      value: clamped,
      min: 0,
      max: safeMax,
      step: 1,
      disabled: props.disabled || props.max <= 0,
    },
    onEmit: {
      Moved: ({ value }) => props.onScrub(typeof value === "number" ? value : (value[0] ?? 0)),
      Committed: () => undefined,
    },
    view: (slider) =>
      slider.root(h.div.class("ff-slider-root")).children(
        slider.control(h.div.class("ff-slider-control")).children(
          slider.track(h.div.class("ff-slider-track")).children(
            slider.indicator(h.div.class("ff-slider-indicator")),
            slider.thumb({
              element: h.div.class("ff-slider-thumb"),
              input: h.input.attr("aria-label", "Lockstep frame scrubber"),
            }),
          ),
        ),
      ),
  });
}

export function formatThroughput(mibS: number): string {
  if (mibS >= 1) {
    return `${mibS.toFixed(1)} MiB/s`;
  }
  return `${(mibS * 1024).toFixed(1)} KiB/s`;
}
