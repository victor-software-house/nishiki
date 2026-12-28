/** Moves by `dt` seconds and paints. Returns whether it still has somewhere to go. */
type Tick = (now: number, dt: number) => boolean;

const order: Array<Tick> = [];
const awake = new Set<Tick>();
let last = 0;
let asked = false;

/** Milliseconds of work in each recent frame, for measuring. */
export const costs: Array<number> = [];

function run(now: number): void {
  const began = performance.now();
  const dt = last ? Math.min(0.1, Math.max(0, (now - last) / 1000)) : 0;
  last = now;
  asked = false;
  for (const tick of order) {
    if (awake.has(tick) && !tick(now, dt)) {
      awake.delete(tick);
    }
  }
  if (awake.size) {
    ask();
  } else {
    last = 0;
  }
  if (costs.push(performance.now() - began) > 600) {
    costs.shift();
  }
}
function ask(): void {
  if (asked) {
    return;
  }
  asked = true;
  requestAnimationFrame(run);
}

/**
 * The page's one animation loop. Everything that moves joins it, in the order it joined, so a frame
 * is made of one instant. It stops when nothing moves; the function returned here wakes it.
 */
export function join(tick: Tick): () => void {
  order.push(tick);
  return () => {
    awake.add(tick);
    ask();
  };
}
