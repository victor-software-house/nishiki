import { Component, Mount } from "@effect/ui";
import { Effect } from "effect";
import { labRuntime } from "@/stream/store";

/**
 * Effect UI Mount rendering a crisp 60fps HiDPI latency sparkline
 * comparing Stability::Fast (coral) vs Stability::ZeroFlicker (mint).
 */
export const SparklineMount = Mount.make(
  "SparklineMount",
  { args: {} },
  (canvas: HTMLCanvasElement) =>
    Effect.acquireRelease(
      Effect.sync(() => mountSparkline(canvas)),
      (cleanup) => Effect.sync(cleanup),
    ).pipe(Effect.andThen(Effect.never), Effect.as(Component.noop)),
);

function mountSparkline(canvas: HTMLCanvasElement): () => void {
  let rafId: number | null = null;

  const paint = () => {
    rafId = null;
    const dpr = window.devicePixelRatio || 1;
    const w = canvas.clientWidth || 120;
    const h = canvas.clientHeight || 22;
    const targetW = Math.round(w * dpr);
    const targetH = Math.round(h * dpr);
    if (canvas.width !== targetW || canvas.height !== targetH) {
      canvas.width = targetW;
      canvas.height = targetH;
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) {
      return;
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);

    const fast = labRuntime.fastLatency;
    const zero = labRuntime.zeroLatency;
    if (fast.length < 2 && zero.length < 2) {
      return;
    }

    let maxVal = 10;
    for (const v of fast) {
      if (v > maxVal) {
        maxVal = v;
      }
    }
    for (const v of zero) {
      if (v > maxVal) {
        maxVal = v;
      }
    }

    const drawSeries = (vals: ReadonlyArray<number>, stroke: string, fill: string) => {
      if (vals.length < 2) {
        return;
      }
      ctx.beginPath();
      const stepX = w / Math.max(1, vals.length - 1);
      for (let i = 0; i < vals.length; i++) {
        const val = vals[i] ?? 0;
        const x = i * stepX;
        const y = h - 2 - (val / maxVal) * (h - 4);
        if (i === 0) {
          ctx.moveTo(x, y);
        } else {
          ctx.lineTo(x, y);
        }
      }
      ctx.strokeStyle = stroke;
      ctx.lineWidth = 1.4;
      ctx.lineJoin = "round";
      ctx.stroke();

      ctx.lineTo(w, h);
      ctx.lineTo(0, h);
      ctx.closePath();
      ctx.fillStyle = fill;
      ctx.fill();
    };

    drawSeries(fast, "#f7768e", "rgba(247, 118, 142, 0.14)");
    drawSeries(zero, "#73daca", "rgba(115, 218, 202, 0.14)");
  };

  const schedule = () => {
    if (rafId !== null) {
      return;
    }
    rafId = requestAnimationFrame(paint);
  };

  labRuntime.registerSparkline(schedule);
  schedule();

  return () => {
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
    }
    labRuntime.registerSparkline(null);
  };
}
