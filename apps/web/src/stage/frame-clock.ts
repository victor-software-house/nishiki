/**
 * One animation frame loop for the whole stage.
 *
 * The stream writes text first, the terminal then scrolls and paints, and the effects paint last.
 * Each frame runs the phases in that order.
 * So the sparks read the caret that the terminal painted in the same frame.
 *
 * A callback that throws does not stop the others.
 * Its error is thrown again from a microtask, so it still reaches the console.
 */
export type FramePhase = "stream" | "scroll" | "fx";

export type FrameCallback = (now: number) => void;

const PHASES: ReadonlyArray<FramePhase> = ["stream", "scroll", "fx"];

const queued: Record<FramePhase, Set<FrameCallback>> = {
  stream: new Set(),
  scroll: new Set(),
  fx: new Set(),
};

let raf: number | null = null;

function run(now: number): void {
  raf = null;
  for (const phase of PHASES) {
    const due = [...queued[phase]];
    queued[phase].clear();
    for (const callback of due) {
      try {
        callback(now);
      } catch (error) {
        queueMicrotask(() => {
          throw error;
        });
      }
    }
  }
}

/**
 * Runs `callback` once in `phase` of the next frame.
 *
 * A request made during an earlier phase of a frame runs in that same frame.
 * Requesting the same callback twice before it runs queues it once.
 * The returned function cancels the request.
 */
export function requestFrame(phase: FramePhase, callback: FrameCallback): () => void {
  queued[phase].add(callback);
  raf ??= requestAnimationFrame(run);
  return () => {
    queued[phase].delete(callback);
  };
}
