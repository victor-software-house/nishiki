import { Mount } from "@effect/ui";
import { Effect, Queue, Schema, Stream } from "effect";
import {
  clampInspectorWidth,
  COMPACT_MAX_PX,
  inspectorMaxWidth,
  widthForKey,
} from "@/playground/inspector-dock";
import { DEFAULT_LAYOUT } from "@/playground/persistence";

export interface SplitterArgs {
  readonly open: boolean;
  /** The width the user chose; the inspector shows it clamped to the body. */
  readonly width: number;
}

/** Events the splitter reports to the panel: a chosen width, or a switch to or from the drawer. */
export type SplitterReport =
  | { readonly _tag: "Moved"; readonly width: number }
  | { readonly _tag: "Resized"; readonly compact: boolean };

export interface InspectorSplitter {
  readonly update: (args: SplitterArgs) => void;
  readonly dispose: () => void;
}

interface DragStart {
  readonly pointerId: number;
  readonly startX: number;
  readonly startWidth: number;
}

/**
 * Drives the splitter between the editor and the inspector inside `body`.
 *
 * Owns `--nk-inspector-w`, the separator's value attributes, and `data-resizing`.
 * Dragging updates the width on every move and reports once on release.
 * Key presses, double-click resets, and drawer transitions report immediately.
 * Closing returns focus to the inspector toggle when focus was inside the inspector,
 * once the toggle's slot becomes active.
 */
export function attachInspectorSplitter(
  body: HTMLElement,
  initial: SplitterArgs,
  report: (next: SplitterReport) => void,
): InspectorSplitter {
  const handle = body.querySelector<HTMLElement>(":scope > .nk-pg-splitter");
  const cell = body.querySelector<HTMLElement>(":scope > .nk-pg-inspector-cell");
  let open = initial.open;
  let width = initial.width;
  let drag: DragStart | null = null;
  let compact: boolean | null = null;
  let focusedInside = false;

  const bodyWidth = () => body.clientWidth || Number.POSITIVE_INFINITY;
  const shownWidth = () => clampInspectorWidth(width, bodyWidth());

  const applyWidth = () => {
    const shown = shownWidth();
    body.style.setProperty("--nk-inspector-w", `${shown}px`);
    handle?.setAttribute("aria-valuemax", String(inspectorMaxWidth(bodyWidth())));
    handle?.setAttribute("aria-valuenow", String(shown));
    handle?.setAttribute("aria-valuetext", `${shown} pixels wide`);
  };

  const choose = (next: number) => {
    width = next;
    applyWidth();
    report({ _tag: "Moved", width });
  };

  const onPointerDown = (ev: PointerEvent) => {
    if (ev.button !== 0 || !handle) {
      return;
    }
    ev.preventDefault();
    handle.setPointerCapture(ev.pointerId);
    drag = { pointerId: ev.pointerId, startX: ev.clientX, startWidth: shownWidth() };
    body.dataset["resizing"] = "true";
    handle.focus({ preventScroll: true });
  };
  const onPointerMove = (ev: PointerEvent) => {
    if (drag?.pointerId !== ev.pointerId) {
      return;
    }
    width = clampInspectorWidth(drag.startWidth + drag.startX - ev.clientX, bodyWidth());
    applyWidth();
  };
  const onPointerEnd = (ev: PointerEvent) => {
    if (drag?.pointerId !== ev.pointerId) {
      return;
    }
    drag = null;
    delete body.dataset["resizing"];
    report({ _tag: "Moved", width });
  };
  const onDoubleClick = () => {
    choose(DEFAULT_LAYOUT.inspectorWidth);
  };
  const onKeyDown = (ev: KeyboardEvent) => {
    const next = widthForKey(ev.key, ev.shiftKey, shownWidth(), bodyWidth());
    if (next === null) {
      return;
    }
    ev.preventDefault();
    choose(next);
  };
  const onFocusIn = () => {
    focusedInside = true;
  };
  const onFocusOut = () => {
    queueMicrotask(() => {
      if (!(cell?.matches(":focus-within") ?? false)) {
        focusedInside = false;
      }
    });
  };

  let focusFrame = 0;
  /**
   * Focuses the inspector toggle once its slot becomes active.
   *
   * A slot still inert gets one more try on the next frame.
   * The try is dropped when the inspector opened again or focus moved to another control.
   */
  const returnFocus = (retry: boolean) => {
    focusFrame = 0;
    const toggle = body
      .closest(".nk-pg-root")
      ?.querySelector<HTMLElement>("[data-inspector-toggle]");
    const active = document.activeElement;
    const focusLost =
      active === null || active === document.body || cell?.contains(active) === true;
    if (open || toggle === null || toggle === undefined || !focusLost) {
      return;
    }
    if (toggle.closest("[inert]") === null) {
      toggle.focus({ preventScroll: true });
    } else if (retry) {
      focusFrame = requestAnimationFrame(() => returnFocus(false));
    }
  };

  const measure = () => {
    applyWidth();
    const nextCompact = body.clientWidth > 0 && body.clientWidth < COMPACT_MAX_PX;
    if (body.clientWidth > 0 && nextCompact !== compact) {
      compact = nextCompact;
      report({ _tag: "Resized", compact });
    }
  };

  handle?.addEventListener("pointerdown", onPointerDown);
  handle?.addEventListener("pointermove", onPointerMove);
  handle?.addEventListener("pointerup", onPointerEnd);
  handle?.addEventListener("pointercancel", onPointerEnd);
  handle?.addEventListener("lostpointercapture", onPointerEnd);
  handle?.addEventListener("dblclick", onDoubleClick);
  handle?.addEventListener("keydown", onKeyDown);
  cell?.addEventListener("focusin", onFocusIn);
  cell?.addEventListener("focusout", onFocusOut);
  const resizeWatch = new ResizeObserver(measure);
  resizeWatch.observe(body);
  measure();

  return {
    update: (args) => {
      if (args.width !== width && drag === null) {
        width = args.width;
        applyWidth();
      }
      if (args.open !== open) {
        open = args.open;
        if (!open && focusedInside) {
          focusedInside = false;
          returnFocus(true);
        }
      }
    },
    dispose: () => {
      cancelAnimationFrame(focusFrame);
      resizeWatch.disconnect();
      handle?.removeEventListener("pointerdown", onPointerDown);
      handle?.removeEventListener("pointermove", onPointerMove);
      handle?.removeEventListener("pointerup", onPointerEnd);
      handle?.removeEventListener("pointercancel", onPointerEnd);
      handle?.removeEventListener("lostpointercapture", onPointerEnd);
      handle?.removeEventListener("dblclick", onDoubleClick);
      handle?.removeEventListener("keydown", onKeyDown);
      cell?.removeEventListener("focusin", onFocusIn);
      cell?.removeEventListener("focusout", onFocusOut);
    },
  };
}

/** Attaches the splitter to the playground body and reports what the user chose. */
export const MountInspectorSplitter = Mount.makeStream(
  "MountInspectorSplitter",
  { args: { open: Schema.Boolean, width: Schema.Number } },
  (body: HTMLElement, args, changes) =>
    Stream.callback<SplitterReport>(
      Effect.fnUntraced(function* (queue) {
        const splitter = yield* Effect.acquireRelease(
          Effect.sync(() =>
            attachInspectorSplitter(body, args, (next) => {
              Queue.offerUnsafe(queue, next);
            }),
          ),
          (attached) => Effect.sync(() => attached.dispose()),
        );
        yield* Stream.runForEach(changes, (next) => Effect.sync(() => splitter.update(next))).pipe(
          Effect.forkScoped,
        );
      }),
    ),
);
