import type { Cloth } from "@/engine/protocol";

/** Width of one bar and the gap beside it, in CSS pixels. */
const BAR = 2;
const GAP = 1.5;

/**
 * Draws a document as a wave: each bar stands for the lines written in that moment, as tall as they
 * are long and in the colour that is most of them.
 */
export function drawWave(canvas: HTMLCanvasElement, cloth: Cloth): void {
  const { clientWidth: width, clientHeight: height } = canvas;
  if (!width || !height) {
    return;
  }
  const dpr = Math.min(3, devicePixelRatio || 1);
  canvas.width = Math.round(width * dpr);
  canvas.height = Math.round(height * dpr);
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    return;
  }
  ctx.scale(dpr, dpr);
  const { threads, starts, plain } = cloth;
  const count = Math.floor((width + GAP) / (BAR + GAP));
  const pitch = (width - BAR) / Math.max(1, count - 1);
  let line = 0;
  let before = 0;
  for (let i = 0; i < count; i++) {
    const until = (i + 1) / count;
    const shares = new Map<string, number>();
    let reach = 0;
    let lines = 0;
    for (; line < threads.length; line++) {
      const start = starts[line];
      const thread = threads[line];
      if (start === undefined || thread === undefined) {
        break;
      }
      if (start >= until && (lines > 0 || before > 0)) {
        break;
      }
      if (!thread.length) {
        continue;
      }
      lines++;
      const last = thread.at(-1);
      if (last) {
        reach += last[1];
      }
      for (const [from, to, colour] of thread) {
        if (colour !== null && colour !== "") {
          shares.set(colour, (shares.get(colour) ?? 0) + to - from);
        }
      }
    }
    const tall = lines ? reach / lines : before * 0.5;
    before = tall;
    const colour = [...shares].sort((a, b) => b[1] - a[1])[0]?.[0];
    ctx.fillStyle = colour ?? plain;
    ctx.globalAlpha = colour !== undefined && colour !== "" ? 1 : 0.55;
    const h = Math.max(BAR, Math.sqrt(tall) * height);
    ctx.beginPath();
    ctx.roundRect(i * pitch, (height - h) / 2, BAR, h, BAR / 2);
    ctx.fill();
  }
}
