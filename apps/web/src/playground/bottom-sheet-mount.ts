import { Mount } from "@effect/ui";
import { Effect, Queue, Schema, Stream } from "effect";

/** The viewport where the settings and the inspector are bottom sheets, as in `stage.css`. */
export const PHONE_QUERY = "(max-width: 640px)";

/** A drag past this share of the sheet's height dismisses it, up to `DISMISS_MAX_PX`. */
const DISMISS_SHARE = 0.3;
const DISMISS_MAX_PX = 120;

/** A flick dismisses the sheet once it travels `FLICK_MIN_PX` faster than this, in px per ms. */
const FLICK_SPEED = 0.5;
const FLICK_MIN_PX = 24;

/** Whether a phone layout is showing, so the sheets take drags and focus. */
export function isPhone(): boolean {
  return typeof matchMedia === "function" && matchMedia(PHONE_QUERY).matches;
}

/**
 * Whether releasing a drag dismisses the sheet.
 *
 * `distance` is how far the sheet moved down, `speed` its last speed in px per ms,
 * and `height` the sheet's height.
 */
export function dragDismisses(distance: number, speed: number, height: number): boolean {
  const far = distance > Math.min(DISMISS_MAX_PX, height * DISMISS_SHARE);
  const flicked = distance > FLICK_MIN_PX && speed > FLICK_SPEED;
  return far || flicked;
}

/** Whether the event started inside one of `parts`. */
function startsIn(event: Event, parts: Iterable<Element> | undefined): boolean {
  const path = event.composedPath();
  return [...(parts ?? [])].some((part) => path.includes(part));
}

export interface BottomSheetArgs {
  readonly open: boolean;
  /**
   * Whether the sheet acts as a dialog on a phone:
   * opening moves focus into it, Escape or focus leaving dismisses it,
   * and closing returns focus to `returnTo`.
   */
  readonly takesFocus: boolean;
  /** A selector, inside the playground root, for the control that opened the sheet. */
  readonly returnTo: string;
}

/** The handle `attachBottomSheet` returns: new args for the sheet, and the cleanup. */
export interface BottomSheet {
  readonly update: (args: BottomSheetArgs) => void;
  readonly dispose: () => void;
}

interface Drag {
  readonly pointerId: number;
  readonly startY: number;
  lastY: number;
  lastAt: number;
  speed: number;
}

/**
 * Lets a phone user drag `sheet` down by its `[data-sheet-handle]` to dismiss it.
 *
 * The sheet follows the finger through an inline `translate`.
 * Release either dismisses it or lets the stylesheet transition bring it back.
 * A press on a button inside the handle stays a press.
 *
 * When `takesFocus` is set, opening focuses the sheet and Escape dismisses it.
 * Closing returns focus to `returnTo`.
 * Focus leaving the sheet also dismisses it, while Escape inside a popup closes only the popup.
 */
export function attachBottomSheet(
  sheet: HTMLElement,
  initial: BottomSheetArgs,
  dismiss: () => void,
): BottomSheet {
  const handle = sheet.querySelector<HTMLElement>("[data-sheet-handle]");
  let args = initial;
  let drag: Drag | null = null;
  let focusFrame = 0;

  const release = () => {
    drag = null;
    delete sheet.dataset["dragging"];
    sheet.style.removeProperty("translate");
  };

  const onPointerDown = (event: PointerEvent) => {
    const onButton = startsIn(event, handle?.querySelectorAll("button"));
    if (!args.open || !isPhone() || event.button !== 0 || onButton) {
      return;
    }
    drag = {
      pointerId: event.pointerId,
      startY: event.clientY,
      lastY: event.clientY,
      lastAt: event.timeStamp,
      speed: 0,
    };
    handle?.setPointerCapture(event.pointerId);
    sheet.dataset["dragging"] = "";
  };

  const onPointerMove = (event: PointerEvent) => {
    if (drag === null || event.pointerId !== drag.pointerId) {
      return;
    }
    const dt = Math.max(1, event.timeStamp - drag.lastAt);
    drag.speed = (event.clientY - drag.lastY) / dt;
    drag.lastY = event.clientY;
    drag.lastAt = event.timeStamp;
    const distance = Math.max(0, event.clientY - drag.startY);
    sheet.style.setProperty("translate", `0 ${distance}px`);
  };

  const onPointerEnd = (event: PointerEvent) => {
    if (drag === null || event.pointerId !== drag.pointerId) {
      return;
    }
    const distance = Math.max(0, drag.lastY - drag.startY);
    const dismissed = dragDismisses(distance, drag.speed, sheet.offsetHeight);
    release();
    if (dismissed) {
      dismiss();
    }
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const inPopup = startsIn(event, sheet.querySelectorAll(".ff-popup"));
    if (
      event.key === "Escape" &&
      args.open &&
      args.takesFocus &&
      isPhone() &&
      !inPopup &&
      !event.defaultPrevented
    ) {
      dismiss();
    }
  };

  const onFocusIn = (event: FocusEvent) => {
    const opener = sheet.closest(".nk-pg-root")?.querySelector(args.returnTo) ?? null;
    const path = event.composedPath();
    const left = !path.includes(sheet) && (opener === null || !path.includes(opener));
    if (left && args.open && args.takesFocus && isPhone()) {
      dismiss();
    }
  };

  const focusSheet = () => {
    focusFrame = 0;
    if (args.open && isPhone()) {
      sheet.focus({ preventScroll: true });
    }
  };

  const returnFocus = () => {
    const active = document.activeElement;
    if (active !== null && sheet.contains(active)) {
      sheet
        .closest(".nk-pg-root")
        ?.querySelector<HTMLElement>(args.returnTo)
        ?.focus({ preventScroll: true });
    }
  };

  sheet.addEventListener("keydown", onKeyDown);
  sheet.ownerDocument.addEventListener("focusin", onFocusIn);
  handle?.addEventListener("pointerdown", onPointerDown);
  handle?.addEventListener("pointermove", onPointerMove);
  handle?.addEventListener("pointerup", onPointerEnd);
  handle?.addEventListener("pointercancel", onPointerEnd);
  handle?.addEventListener("lostpointercapture", onPointerEnd);

  return {
    update: (next) => {
      const opened = next.open && !args.open;
      const closed = !next.open && args.open;
      args = next;
      if (closed) {
        release();
      }
      if (opened && args.takesFocus) {
        cancelAnimationFrame(focusFrame);
        focusFrame = requestAnimationFrame(focusSheet);
      }
      if (closed && args.takesFocus) {
        returnFocus();
      }
    },
    dispose: () => {
      cancelAnimationFrame(focusFrame);
      sheet.removeEventListener("keydown", onKeyDown);
      sheet.ownerDocument.removeEventListener("focusin", onFocusIn);
      handle?.removeEventListener("pointerdown", onPointerDown);
      handle?.removeEventListener("pointermove", onPointerMove);
      handle?.removeEventListener("pointerup", onPointerEnd);
      handle?.removeEventListener("pointercancel", onPointerEnd);
      handle?.removeEventListener("lostpointercapture", onPointerEnd);
    },
  };
}

/** Attaches the drag and focus behaviour of a phone bottom sheet, and reports a dismissal. */
export const MountBottomSheet = Mount.makeStream(
  "MountBottomSheet",
  {
    args: { open: Schema.Boolean, takesFocus: Schema.Boolean, returnTo: Schema.String },
  },
  (sheet: HTMLElement, args, changes) =>
    Stream.callback<void>(
      Effect.fnUntraced(function* (queue) {
        const attached = yield* Effect.acquireRelease(
          Effect.sync(() =>
            attachBottomSheet(sheet, args, () => {
              Queue.offerUnsafe(queue, undefined);
            }),
          ),
          (bottomSheet) => Effect.sync(() => bottomSheet.dispose()),
        );
        yield* Stream.runForEach(changes, (next) => Effect.sync(() => attached.update(next))).pipe(
          Effect.forkScoped,
        );
      }),
    ),
);
