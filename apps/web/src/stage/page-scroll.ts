import { Component, Mount } from "@effect/ui";
import { Effect } from "effect";
import type { VirtualScrollData } from "lenis";
import Lenis from "lenis";
import { requestFrame } from "@/stage/frame-clock";

/** The margin kept above the stream window when the page rests on it. */
export const FOCUS_MARGIN_PX = 16;

/**
 * The event the page sends in the frame where it scrolled, before the terminal paints.
 *
 * A native `scroll` event arrives one frame later.
 */
export const PAGE_SCROLL_EVENT = "pagescroll";

/** A pause in wheel events this long ends one gesture. */
const GESTURE_GAP_MS = 240;

/** A wheel step this much larger than the last one starts a new gesture, since momentum only decays. */
const GESTURE_RISE_PX = 8;

/** A page offset this close to the focus stop counts as resting on it. */
const STOP_SLACK_PX = 2;

/** A gesture starts to slow down this far before the focus stop. */
const BRAKE_PX = 360;

/** The slowest share of each wheel step that a braking gesture keeps. */
const BRAKE_FLOOR = 0.25;

/** One frame at 60 Hz, the first step of a glide that starts from rest. */
const FRAME_MS = 1000 / 60;

/** How long a wheel step glides, in seconds. */
const GLIDE_S = 1.4;

/** Starts fast and settles slowly, as an exponential ease-out does. */
function easeOut(t: number): number {
  return Math.min(1, 1.001 - 2 ** (-10 * t));
}

/** Whether a wheel event lands on a scroller the reader focused, such as the terminal's history. */
function onFocusedScroller(page: HTMLElement, event: WheelEvent | TouchEvent): boolean {
  const focused = document.activeElement;
  return (
    focused !== null &&
    focused !== page &&
    page.contains(focused) &&
    event.composedPath().includes(focused)
  );
}

/** The page offset at which the stream window fills the screen under its top margin. */
function focusStop(page: HTMLElement): number | null {
  const stage = page.querySelector<HTMLElement>(".stage");
  if (!stage) {
    return null;
  }
  const top = stage.getBoundingClientRect().top - page.getBoundingClientRect().top + page.scrollTop;
  const limit = page.scrollHeight - page.clientHeight;
  return Math.max(0, Math.min(limit, Math.round(top - FOCUS_MARGIN_PX)));
}

/** The heading fades out of reach once the page scrolled this far towards the focus stop. */
const FADED_FOCUS = 0.6;

/**
 * Sends `PAGE_SCROLL_EVENT`, then writes how far the page scrolled towards the focus stop.
 *
 * The heading reads it from `--focus`, from 0 to 1, and stops taking clicks once it has faded.
 * The listeners read the layout before this write, so the frame lays out once.
 */
function writeFocus(page: HTMLElement): void {
  const stop = focusStop(page);
  page.dispatchEvent(new Event(PAGE_SCROLL_EVENT));
  const hero = page.querySelector<HTMLElement>(".hero");
  if (!hero) {
    return;
  }
  const focus = stop ? Math.min(1, page.scrollTop / stop) : 0;
  hero.style.setProperty("--focus", focus.toFixed(4));
  hero.toggleAttribute("data-faded", focus > FADED_FOCUS);
}

/**
 * Smooth wheel scrolling for the page, with a stop where the stream window fills the screen.
 *
 * - A wheel step glides with Lenis.
 *   Keys, the scroll bar and touch scroll natively.
 * - Lenis moves in the stream phase of the stage's frame loop.
 *   So the terminal reads the new page offset in the same frame.
 * - A gesture slows down as it nears the focus stop, from either side, and ends there.
 *   The next gesture moves on past it, as does a push within the same gesture.
 * - The heading reads how far the page scrolled towards the stop, from 0 to 1, from `--focus`.
 * - The Playground and Sandbox tabs keep native scrolling, since their page does not scroll.
 * - The terminal takes the wheel for its history once the reader clicks into it.
 */
export const MountPageScroll = Mount.make("MountPageScroll", { args: {} }, (page: HTMLElement) =>
  Effect.acquireRelease(
    Effect.sync(() => {
      let lastWheel = 0;
      let lastStep = 0;
      let arrived = false;
      let lenis: Lenis | null = null;
      let ticking = false;
      const brake = (data: VirtualScrollData, glide: Lenis): boolean => {
        const now = performance.now();
        const step = Math.abs(data.deltaY);
        if (now - lastWheel > GESTURE_GAP_MS || step > lastStep + GESTURE_RISE_PX) {
          arrived = false;
        }
        lastWheel = now;
        lastStep = step;
        const stop = focusStop(page);
        if (stop === null || step === 0 || onFocusedScroller(page, data.event)) {
          return true;
        }
        if (arrived) {
          if (data.event.cancelable) {
            data.event.preventDefault();
          }
          return false;
        }
        const ahead = (stop - glide.targetScroll) * Math.sign(data.deltaY);
        if (ahead > STOP_SLACK_PX) {
          const kept = Math.max(BRAKE_FLOOR, Math.min(1, ahead / BRAKE_PX));
          const moved = Math.min(step * kept, ahead);
          arrived = moved === ahead;
          data.deltaY = Math.sign(data.deltaY) * moved;
        }
        return true;
      };
      const onScroll = writeFocus.bind(null, page);
      if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
        lenis = new Lenis({
          wrapper: page,
          content: page,
          duration: GLIDE_S,
          easing: easeOut,
          allowNestedScroll: true,
          naiveDimensions: true,
          virtualScroll: (data) => {
            if (page.dataset["tab"] !== "stream") {
              return false;
            }
            return lenis && data.event.type.includes("wheel") ? brake(data, lenis) : true;
          },
        });
        const glide = lenis;
        const tick = (now: number) => {
          glide.raf(now);
          if (glide.isScrolling === "smooth") {
            requestFrame("stream", tick);
          } else {
            ticking = false;
          }
        };
        glide.on("virtual-scroll", () => {
          if (!ticking) {
            ticking = true;
            glide.time = performance.now() - FRAME_MS;
            requestFrame("stream", tick);
          }
        });
        glide.on("scroll", onScroll);
      } else {
        page.addEventListener("scroll", onScroll, { passive: true });
      }
      onScroll();
      return () => {
        page.removeEventListener("scroll", onScroll);
        lenis?.destroy();
      };
    }),
    (cleanup) => Effect.sync(cleanup),
  ).pipe(Effect.andThen(Effect.never), Effect.as(Component.noop)),
);
