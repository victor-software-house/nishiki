import { Mount } from "@effect/ui";
import { Effect, Schema, Stream } from "effect";
import { isPhone } from "@/playground/bottom-sheet-mount";

/** Scrolls the strip so its active tab is in view, without moving the page. */
export function revealActiveSample(strip: HTMLElement): void {
  const active = strip.querySelector<HTMLElement>(':scope > [data-active="true"]');
  active?.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
}

/**
 * On a phone, scrolls the strip so its focused tab is wholly in view.
 *
 * The browser's own focus scroll leaves a half-hidden tab where it is.
 */
export function revealFocusedSample(strip: HTMLElement): void {
  if (isPhone()) {
    const focused = strip.querySelector<HTMLElement>(":scope > :focus-visible");
    focused?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
}

/**
 * Keeps the active sample tab in view when the sample changes,
 * and on a phone the focused one too.
 *
 * The first args are the mount's own, so the strip keeps its scroll on load.
 */
export const MountSampleStripScroll = Mount.makeStream(
  "MountSampleStripScroll",
  { args: { sampleId: Schema.String } },
  (strip: HTMLElement, _args, changes) => {
    const onFocusIn = () => revealFocusedSample(strip);
    return Stream.callback<never>(
      Effect.fnUntraced(function* () {
        yield* Effect.acquireRelease(
          Effect.sync(() => strip.addEventListener("focusin", onFocusIn)),
          () => Effect.sync(() => strip.removeEventListener("focusin", onFocusIn)),
        );
        yield* changes.pipe(
          Stream.drop(1),
          Stream.runForEach(() => Effect.sync(() => revealActiveSample(strip))),
          Effect.forkScoped,
        );
      }),
    );
  },
);
