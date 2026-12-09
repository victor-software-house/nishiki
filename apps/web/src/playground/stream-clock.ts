/** Characters per streamed token: a model's token of code averages about four characters. */
export const CHARS_PER_TOKEN = 4;

/** How many characters a stream at `tps` tokens per second has written after `elapsedMs`. */
export function streamPosAt(elapsedMs: number, tps: number, length: number): number {
  const written = Math.floor((Math.max(0, elapsedMs) * tps * CHARS_PER_TOKEN) / 1000);
  return Math.min(length, written);
}

/**
 * Streams `length` characters at a constant `tps`, whatever the frame rate.
 *
 * Each animation frame reads the clock and calls `onFrame` once the position has moved.
 * The stream resumes from `from`, so a speed change keeps its place.
 * The returned function stops the stream.
 */
export function startStreamClock(options: {
  readonly from: number;
  readonly length: number;
  readonly tps: number;
  readonly onFrame: (pos: number, done: boolean) => void;
}): () => void {
  const { from, length, tps, onFrame } = options;
  const charsPerMs = (tps * CHARS_PER_TOKEN) / 1000;
  const startedAt = performance.now() - from / charsPerMs;
  let last = from;
  let frame = 0;
  const tick = (now: number) => {
    const pos = streamPosAt(now - startedAt, tps, length);
    const done = pos >= length;
    if (pos > last || done) {
      last = pos;
      onFrame(pos, done);
    }
    if (!done) {
      frame = requestAnimationFrame(tick);
    }
  };
  frame = requestAnimationFrame(tick);
  return () => cancelAnimationFrame(frame);
}
