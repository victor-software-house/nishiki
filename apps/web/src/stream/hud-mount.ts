import { Component, Mount } from "@effect/ui";
import { Effect, Queue, Schema, Stream } from "effect";
import { formatThroughput } from "@/components/ui";
import type { HudSnapshot } from "@/stream/store";
import { labRuntime } from "@/stream/store";

/**
 * The lane's figures, most important first.
 *
 * The title bar drops figures from the end, whole, when it runs out of room.
 */
function formatLaneSummary(
  mibS: number,
  chunksS: number,
  p99Us: number,
  staleLines: number,
): ReadonlyArray<string> {
  const ch =
    chunksS >= 1000 ? `${(chunksS / 1000).toFixed(1)}k ch/s` : `${Math.round(chunksS)} ch/s`;
  const figures = [formatThroughput(mibS), `p99 ${p99Us.toFixed(1)} µs`];
  if (staleLines > 0) {
    figures.push(`${staleLines} stale`);
  }
  figures.push(ch);
  return figures;
}

/** Shows each figure in its own span, reusing the spans already there. */
function showFigures(host: HTMLElement, figures: ReadonlyArray<string>): void {
  while (host.children.length > figures.length) {
    host.lastElementChild?.remove();
  }
  figures.forEach((text, i) => {
    let span = host.children.item(i);
    if (!span) {
      span = document.createElement("span");
      host.append(span);
    }
    if (span.textContent !== text) {
      span.textContent = text;
    }
  });
}

/**
 * The playhead and the duration, such as "1.3 / 2.6 s".
 *
 * Figure spaces pad the playhead to the duration's width, so the text keeps one width for a whole stream.
 */
function formatTime(s: HudSnapshot): string {
  const total = (s.totalDurationMs / 1000).toFixed(1);
  const elapsed = (s.elapsedMs / 1000).toFixed(1).padStart(total.length, "\u2007");
  return `${elapsed} / ${total} s`;
}

function formatMeter(s: HudSnapshot): string {
  if (s.error !== null) {
    return `replay error: ${s.error}`;
  }
  if (s.totalDurationMs <= 0) {
    return "starting stream…";
  }
  const fpsPart = s.paused ? "paused" : `${s.fps} fps`;
  const kib = `${(s.bytes / 1024).toFixed(1)}/${(s.totalBytes / 1024).toFixed(1)} KiB`;
  const pct = s.totalBytes > 0 ? Math.round((s.bytes / s.totalBytes) * 100) : 0;
  const maxStale = Math.max(s.fastStaleLines, s.zeroStaleLines);
  const stalePart = maxStale > 0 ? ` · ${maxStale} stale` : "";
  const lexPart = s.frameLexUs > 0 ? ` · lex ${s.frameLexUs.toFixed(0)} µs` : "";
  return `${fpsPart} · pass ${s.pass} · ${kib} (${pct}%)${lexPart}${stalePart}`;
}

/**
 * Imperative lane telemetry and flicker badge mount.
 * Updates DOM text nodes directly at 120Hz with zero virtual-DOM churn.
 */
export const MountLaneMetrics = Mount.makeStream(
  "MountLaneMetrics",
  { args: { lane: Schema.Literals(["fast", "zero"]) } },
  (host: HTMLElement, args) =>
    Stream.callback<{ readonly _tag: "OpenFlicker"; readonly side: string }>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          const stats = document.createElement("span");
          stats.className = "stats font-mono text-[12px] text-foreground/80 tabular-nums";

          const badge = document.createElement("button");
          badge.type = "button";
          badge.className = "ff-badge";
          const dot = document.createElement("span");
          dot.className = "ff-dot";
          const badgeText = document.createElement("span");
          badge.append(dot, badgeText);

          let lastFlickers = -1;
          const side = args.lane === "fast" ? "fast" : "zero-flicker";

          badge.addEventListener("click", () => {
            if (lastFlickers > 0) {
              Queue.offerUnsafe(queue, { _tag: "OpenFlicker", side });
            }
          });

          host.replaceChildren(stats, badge);

          const unsub = labRuntime.subscribeHud((s) => {
            const isFast = args.lane === "fast";
            const mibS = isFast ? s.fastMibS : s.zeroMibS;
            const chunksS = isFast ? s.fastChunksS : s.zeroChunksS;
            const p99Us = isFast ? s.fastP99Us : s.zeroP99Us;
            const staleLines = isFast ? s.fastStaleLines : s.zeroStaleLines;
            const flickers = isFast ? s.fastFlickers : s.zeroFlickers;

            showFigures(
              stats,
              s.totalDurationMs > 0
                ? formatLaneSummary(mibS, chunksS, p99Us, staleLines)
                : ["ready"],
            );

            if (flickers !== lastFlickers) {
              lastFlickers = flickers;
              if (flickers > 0) {
                badge.dataset["tone"] = "warn";
                badge.className = "ff-badge ff-badge-btn";
                badge.title = "Inspect recolor flicker events";
                badgeText.textContent = `flicker ${flickers} ▾`;
              } else {
                badge.dataset["tone"] = "good";
                badge.className = "ff-badge";
                badge.title = "Zero committed recolor flickers";
                badgeText.textContent = "flicker 0";
              }
            }
          });

          return () => {
            unsub();
            host.replaceChildren();
          };
        }),
        (cleanup) => Effect.sync(cleanup),
      ),
    ),
);

/**
 * Imperative fixed-duration millisecond playbar scrubber and live FPS readout.
 * Supports smooth 120Hz click-and-drag scrubbing across `[0..totalDurationMs]`
 * with zero Effect UI re-renders.
 */
export const MountPlaybarScrubber = Mount.make(
  "MountPlaybarScrubber",
  { args: {} },
  (host: HTMLElement) =>
    Effect.acquireRelease(
      Effect.sync(() => {
        const scrubber = document.createElement("div");
        scrubber.className = "nk-scrubber";
        scrubber.setAttribute("role", "slider");
        scrubber.setAttribute("aria-label", "Timeline scrubber");
        scrubber.setAttribute("aria-valuemin", "0");
        scrubber.tabIndex = 0;

        const track = document.createElement("div");
        track.className = "nk-scrubber-track";
        const fill = document.createElement("div");
        fill.className = "nk-scrubber-fill";
        const thumb = document.createElement("div");
        thumb.className = "nk-scrubber-thumb";
        track.append(fill, thumb);
        scrubber.append(track);

        const readout = document.createElement("span");
        readout.className = "time";

        host.replaceChildren(scrubber, readout);

        let totalMs = 0;
        let dragging = false;

        const msFromClientX = (clientX: number): number => {
          const rect = track.getBoundingClientRect();
          if (rect.width <= 0 || totalMs <= 0) {
            return 0;
          }
          const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
          return ratio * totalMs;
        };

        const onPointerDown = (ev: PointerEvent) => {
          if (totalMs <= 0) {
            return;
          }
          dragging = true;
          scrubber.dataset["dragging"] = "true";
          scrubber.setPointerCapture(ev.pointerId);
          labRuntime.beginScrub(msFromClientX(ev.clientX));
        };

        const onPointerMove = (ev: PointerEvent) => {
          if (!dragging) {
            return;
          }
          labRuntime.scrubDrag(msFromClientX(ev.clientX));
        };

        const onPointerUp = (ev: PointerEvent) => {
          if (!dragging) {
            return;
          }
          dragging = false;
          delete scrubber.dataset["dragging"];
          if (scrubber.hasPointerCapture(ev.pointerId)) {
            scrubber.releasePointerCapture(ev.pointerId);
          }
          labRuntime.endScrub();
        };

        const onKeyDown = (ev: KeyboardEvent) => {
          if (ev.key === "ArrowLeft") {
            ev.preventDefault();
            labRuntime.stepMs(-150);
          } else if (ev.key === "ArrowRight") {
            ev.preventDefault();
            labRuntime.stepMs(150);
          } else if (ev.key === "Home") {
            ev.preventDefault();
            labRuntime.seekMs(0);
          } else if (ev.key === "End" && totalMs > 0) {
            ev.preventDefault();
            labRuntime.seekMs(totalMs);
          }
        };

        scrubber.addEventListener("pointerdown", onPointerDown);
        scrubber.addEventListener("pointermove", onPointerMove);
        scrubber.addEventListener("pointerup", onPointerUp);
        scrubber.addEventListener("pointercancel", onPointerUp);
        scrubber.addEventListener("keydown", onKeyDown);

        const unsub = labRuntime.subscribeHud((s) => {
          totalMs = s.totalDurationMs;
          const pct = totalMs > 0 ? Math.max(0, Math.min(100, (s.elapsedMs / totalMs) * 100)) : 0;
          const pctStr = `${pct.toFixed(2)}%`;
          fill.style.width = pctStr;
          thumb.style.left = pctStr;
          scrubber.setAttribute("aria-valuemax", String(Math.round(totalMs)));
          scrubber.setAttribute("aria-valuenow", String(Math.round(s.elapsedMs)));
          readout.textContent =
            s.error !== null ? "error" : s.totalDurationMs > 0 ? formatTime(s) : "";
          readout.title = s.error ?? "";
        });

        return () => {
          unsub();
          scrubber.removeEventListener("pointerdown", onPointerDown);
          scrubber.removeEventListener("pointermove", onPointerMove);
          scrubber.removeEventListener("pointerup", onPointerUp);
          scrubber.removeEventListener("pointercancel", onPointerUp);
          scrubber.removeEventListener("keydown", onKeyDown);
          host.replaceChildren();
        };
      }),
      (cleanup) => Effect.sync(cleanup),
    ).pipe(Effect.andThen(Effect.never), Effect.as(Component.noop)),
);

/**
 * The stream's live meter: play state, pass, bytes written, lex time and stale lines.
 * Updates one text node directly, with no virtual-DOM work.
 */
export const MountStreamMeter = Mount.make("MountStreamMeter", { args: {} }, (host: HTMLElement) =>
  Effect.acquireRelease(
    Effect.sync(() => {
      const unsub = labRuntime.subscribeHud((s) => {
        host.textContent = formatMeter(s);
      });
      return () => {
        unsub();
        host.replaceChildren();
      };
    }),
    (cleanup) => Effect.sync(cleanup),
  ).pipe(Effect.andThen(Effect.never), Effect.as(Component.noop)),
);
