import type { View } from "@effect/ui";
import type { Html } from "@effect/ui/html";
import { Button as KitButton, Tooltip as KitTooltip } from "@effect/ui-kit";

/** The ARIA state a tooltip's button reports, beside its name. */
export interface TipButtonState {
  readonly pressed?: boolean;
  readonly expanded?: boolean;
  readonly controls?: string;
  /** Shows the second glyph of a two-glyph icon button. */
  readonly on?: boolean;
}

export interface FluidTooltipProps<Msg> {
  readonly key: string;
  /** The tooltip's words. An icon-only button repeats them in its `aria-label`. */
  readonly label: string;
  readonly open: boolean;
  readonly onOpen: Msg;
  readonly onClose: Msg;
  readonly onPress: Msg;
  readonly content: ReadonlyArray<View.Input<Msg>>;
  readonly className: string;
  readonly ariaLabel?: string;
  readonly state?: TipButtonState;
  readonly attrs?: Readonly<Record<string, string>>;
  readonly side?: "top" | "bottom";
}

export interface TipButtonAttrs {
  readonly "aria-pressed"?: "true" | "false";
  readonly "aria-expanded"?: "true" | "false";
  readonly "aria-controls"?: string;
  readonly "data-on"?: string;
}

interface MutableTipButtonAttrs {
  "aria-pressed"?: "true" | "false";
  "aria-expanded"?: "true" | "false";
  "aria-controls"?: string;
  "data-on"?: string;
}

function stateAttrs(state: TipButtonState | undefined): TipButtonAttrs {
  const attrs: MutableTipButtonAttrs = {};
  if (state?.pressed !== undefined) {
    attrs["aria-pressed"] = state.pressed ? "true" : "false";
  }
  if (state?.expanded !== undefined) {
    attrs["aria-expanded"] = state.expanded ? "true" : "false";
  }
  if (state?.controls !== undefined) {
    attrs["aria-controls"] = state.controls;
  }
  if (state?.on === true) {
    attrs["data-on"] = "";
  }
  return attrs;
}

/**
 * A button with a dark glass tooltip.
 *
 * The consumer owns `open` and answers `onOpen` and `onClose`.
 * Inside a `TooltipProvider`, the bubble moves between neighbours without waiting again.
 */
export function FluidTooltip<Msg>(h: Html.H<Msg>, props: FluidTooltipProps<Msg>) {
  const label = props.ariaLabel === undefined ? {} : { "aria-label": props.ariaLabel };
  return KitTooltip(h, {
    key: props.key,
    props: { open: props.open, side: props.side ?? "bottom", sideOffset: 6, delay: 500 },
    onEmit: { RequestedOpen: () => props.onOpen, RequestedClose: () => props.onClose },
    view: (tooltip) =>
      h.span.class("ff-tip-anchor").children(
        KitButton(h, {
          element: tooltip.trigger(h.button),
          props: { type: "button" },
          onPress: props.onPress,
        })
          .class(props.className)
          .attrs({ ...label, ...stateAttrs(props.state), ...props.attrs })
          .children(...props.content),
        tooltip
          .positioner(h.div.class("ff-tooltip-positioner"))
          .children(tooltip.popup(h.div.class("ff-tooltip")).children(props.label)),
      ),
  });
}

export interface FluidIconButtonProps<Msg> extends Omit<
  FluidTooltipProps<Msg>,
  "content" | "className" | "ariaLabel"
> {
  readonly icons: ReadonlyArray<string>;
  readonly className?: string;
}

/**
 * A 28 px icon-only button whose `aria-label` and tooltip carry the same words.
 *
 * Each icon class draws one glyph; two glyphs share one cell and cross-fade on `data-on`.
 */
export function FluidIconButton<Msg>(h: Html.H<Msg>, props: FluidIconButtonProps<Msg>) {
  return FluidTooltip(h, {
    ...props,
    ariaLabel: props.label,
    className: `nk-pg-icon ${props.className ?? ""}`.trim(),
    content: props.icons.map((icon) =>
      h.span.key(icon).class(`ic ${icon}`).attr("aria-hidden", "true"),
    ),
  });
}
