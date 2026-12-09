import { Mount } from "@effect/ui";
import { Effect, Schema, Stream } from "effect";

/** Scrolls the strip so its active tab is in view, without moving the page. */
export function revealActiveSample(strip: HTMLElement): void {
  const active = strip.querySelector<HTMLElement>(':scope > [data-active="true"]');
  active?.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
}

/**
 * Keeps the active sample tab in view when the sample changes.
 *
 * The first args are the mount's own, so the strip keeps its scroll on load.
 */
export const MountSampleStripScroll = Mount.makeStream(
  "MountSampleStripScroll",
  { args: { sampleId: Schema.String } },
  (strip: HTMLElement, _args, changes) =>
    changes.pipe(
      Stream.drop(1),
      Stream.tap(() => Effect.sync(() => revealActiveSample(strip))),
      Stream.drain,
    ),
);
