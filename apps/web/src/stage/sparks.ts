import type { Rgb } from "@/stage/colour";
import { hexRgb, mix } from "@/stage/colour";
import { requestFrame } from "@/stage/frame-clock";

/** Where the terminal's writing position is, in CSS pixels from the top left of the view. */
export interface CaretSample {
  readonly col: number;
  readonly row: number;
  readonly x: number;
  readonly y: number;
  readonly cellW: number;
  readonly cellH: number;
}

/** What the shower reads each frame. */
export interface SparkSource {
  caret(): CaretSample | null;
  /** True while the stream advances. */
  writing(): boolean;
  /** How many times the stream went back: on a restart, a loop or a seek. */
  seeks(): number;
}

/**
 * How the caret moved since the last frame.
 *
 * - `cells` counts the cells it advanced, on one row or onto the next.
 *   A column that goes back on the same row is a line the terminal rewrote, so it counts too.
 * - `rows` means it passed more than one row, as it does at high speeds.
 * - `cut` means it went back a row, or the stream went back on a restart, a loop or a seek.
 *   The shower then starts again where the caret is.
 *
 * A terminal rewritten in full keeps the caret where it was, so a rewrite is no cut.
 */
type Advance =
  | { readonly kind: "cells"; readonly n: number }
  | { readonly kind: "rows" }
  | { readonly kind: "cut" };

interface Spark {
  readonly ember: boolean;
  x: number;
  y: number;
  vx: number;
  vy: number;
  age: number;
  readonly life: number;
  readonly w: number;
}

/**
 * The shower's tuning.
 *
 * These are the values the hero page was tuned to, with its amount, speed, life and size multipliers applied.
 */
const T = {
  rate: 45 * 0.7 + 208 * 0.7,
  max: Math.round(400 * 0.7),
  spreadDeg: 143,
  rateNoise: 1,
  speedMin: 260,
  speedMax: 780,
  emberSpeedMin: 90,
  emberSpeedMax: 250,
  lifeMin: 0.22,
  lifeMax: 0.6,
  emberLifeMin: 0.7,
  emberLifeMax: 1.2,
  widthMin: 0.85,
  widthMax: 1.6 * 0.85,
  emberSize: 2 * 0.85,
  emberShare: 14,
  lengthS: 0.028,
  gravity: 1300,
  drag: 1.6,
  opacity: 0.75,
  fadeIn: 3,
  lagRestS: 0.05,
  lagFastS: 0.7,
  lagYS: 0.06,
  spinUpS: 0.9,
  fastSpinUp: 0.8,
} as const;

const RAMP_STEPS = 32;

const showers = new Set<SparkShower>();
let sparksOn = true;

/** Turns every shower on or off. */
export function setSparksOn(on: boolean): void {
  sparksOn = on;
  for (const shower of showers) {
    shower.setEnabled(on);
  }
}

/** The spark colours from white hot to coolest, built from the theme accent. */
function rampFrom(accent: string): ReadonlyArray<string> {
  const a = hexRgb(accent);
  const white: Rgb = [255, 255, 255];
  const black: Rgb = [0, 0, 0];
  const stops: ReadonlyArray<readonly [number, Rgb]> = [
    [1, mix(a, white, 0.78)],
    [0.78, mix(a, white, 0.36)],
    [0.5, a],
    [0.25, mix(a, black, 0.42)],
    [0, mix(a, black, 0.72)],
  ];
  return Array.from({ length: RAMP_STEPS + 1 }, (_, i) => {
    const h = i / RAMP_STEPS;
    for (let s = 1; s < stops.length; s++) {
      const hi = stops[s - 1];
      const lo = stops[s];
      if (hi && lo && h >= lo[0]) {
        const c = mix(lo[1], hi[1], (h - lo[0]) / (hi[0] - lo[0]));
        return `rgb(${Math.round(c[0])},${Math.round(c[1])},${Math.round(c[2])})`;
      }
    }
    return "rgb(0,0,0)";
  });
}

function sizeCanvas(
  canvas: HTMLCanvasElement,
  w: number,
  h: number,
): CanvasRenderingContext2D | null {
  const dpr = window.devicePixelRatio || 1;
  const pw = Math.max(1, Math.round(w * dpr));
  const ph = Math.max(1, Math.round(h * dpr));
  const ctx = canvas.getContext("2d");
  if (canvas.width !== pw || canvas.height !== ph) {
    canvas.width = pw;
    canvas.height = ph;
  }
  ctx?.setTransform(dpr, 0, 0, dpr, 0, 0);
  return ctx;
}

/**
 * A shower of sharp one-pixel streaks thrown from the writing position.
 *
 * Sparks fly forward and fall under gravity.
 * Inside the window they draw on the view's canvas.
 * Past the window's edges they draw on a page overlay, so they leak out of the glass.
 */
export class SparkShower {
  private readonly canvas: HTMLCanvasElement;
  private readonly overlay: HTMLCanvasElement;
  private sparks: Array<Spark> = [];
  private ramp: ReadonlyArray<string> = rampFrom("#e3b341");
  private cancelFrame: (() => void) | null = null;
  private readonly resize: ResizeObserver;
  private last = 0;
  private seed = 7;
  private owed = 0;
  private hot = 0;
  private spin = 0;
  private headX = 0;
  private headY = 0;
  private srcX = 0;
  private srcY = 0;
  private primed = false;
  private prev: CaretSample | null = null;
  private seeks = 0;
  private enabled = sparksOn;
  private readonly calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  private readonly view: HTMLElement;
  private readonly win: () => Element | null;
  private readonly source: SparkSource;
  private readonly ready: () => boolean;

  constructor(
    view: HTMLElement,
    win: () => Element | null,
    source: SparkSource,
    ready: () => boolean,
  ) {
    this.view = view;
    this.win = win;
    this.source = source;
    this.ready = ready;
    this.canvas = document.createElement("canvas");
    this.canvas.className = "fx";
    this.canvas.setAttribute("aria-hidden", "true");
    this.overlay = document.createElement("canvas");
    this.overlay.className = "fxo";
    this.overlay.setAttribute("aria-hidden", "true");
    view.append(this.canvas);
    document.body.append(this.overlay);
    showers.add(this);
    this.resize = new ResizeObserver(() => this.wake());
    this.resize.observe(view);
    this.wake();
  }

  setAccent(accent: string): void {
    this.ramp = rampFrom(accent);
  }

  setEnabled(on: boolean): void {
    this.enabled = on;
    this.sparks = [];
    this.owed = 0;
    this.wake();
  }

  dispose(): void {
    showers.delete(this);
    this.resize.disconnect();
    this.cancelFrame?.();
    this.cancelFrame = null;
    this.canvas.remove();
    this.overlay.remove();
  }

  private rnd(): number {
    this.seed = (this.seed * 1_664_525 + 1_013_904_223) >>> 0;
    return this.seed / 4_294_967_296;
  }

  private between(a: number, b: number): number {
    return a + this.rnd() * (b - a);
  }

  /** Starts the frame loop again if it stopped while the shower had nothing to draw. */
  private wake(): void {
    if (this.cancelFrame !== null || !showers.has(this)) {
      return;
    }
    this.cancelFrame = requestFrame("fx", this.onWake);
  }

  private readonly onWake = (now: number): void => {
    this.cancelFrame = null;
    this.last = now;
    this.frame(now);
  };

  private readonly onFrame = (now: number): void => {
    this.cancelFrame = null;
    this.frame(now);
  };

  /**
   * Draws one frame and schedules the next, in the frame clock's effects phase.
   *
   * The loop stops while sparks are off, motion is reduced or the view is hidden.
   * `setEnabled` and a resize of the view start it again.
   */
  private frame(now: number): void {
    const dt = Math.min(0.05, (now - this.last) / 1000) || 0;
    this.last = now;
    const box = this.view.getBoundingClientRect();
    const ctx = sizeCanvas(this.canvas, box.width, box.height);
    const octx = sizeCanvas(this.overlay, window.innerWidth, window.innerHeight);
    if (!ctx || !octx) {
      return;
    }
    ctx.clearRect(0, 0, box.width, box.height);
    octx.clearRect(0, 0, window.innerWidth, window.innerHeight);
    if (!this.enabled || this.calm || box.width === 0) {
      return;
    }
    this.cancelFrame = requestFrame("fx", this.onFrame);
    this.step(dt, box);
    this.draw(ctx);
    const win = this.win()?.getBoundingClientRect();
    if (win) {
      octx.save();
      octx.beginPath();
      octx.rect(0, 0, window.innerWidth, window.innerHeight);
      octx.rect(win.left, box.top, win.width, box.height);
      octx.clip("evenodd");
      octx.translate(box.left, box.top);
      this.draw(octx);
      octx.restore();
    }
  }

  /** How the caret moved since the last frame. */
  private advanced(c: CaretSample): Advance {
    const p = this.prev;
    this.prev = c;
    if (!p) {
      return { kind: "cut" };
    }
    if (c.row === p.row) {
      return { kind: "cells", n: c.col >= p.col ? c.col - p.col : c.col + 1 };
    }
    if (c.row === p.row + 1) {
      return { kind: "cells", n: c.col + 1 };
    }
    return c.row > p.row ? { kind: "rows" } : { kind: "cut" };
  }

  private step(dt: number, box: DOMRect): void {
    const c = this.source.caret();
    const ready = this.ready();
    const seeks = this.source.seeks();
    const sought = seeks !== this.seeks;
    this.seeks = seeks;
    const advance: Advance = c ? this.advanced(c) : { kind: "cut" };
    const moved: Advance = sought ? { kind: "cut" } : advance;
    const active = ready && this.source.writing() && c !== null;
    const pace = moved.kind === "rows" ? 1 : moved.kind === "cells" ? (moved.n - 2) / 6 : 0;
    this.hot +=
      ((active ? Math.max(0, Math.min(1, pace)) : 0) - this.hot) * (1 - Math.exp(-dt / 0.2));
    if (ready && this.spin < 1) {
      this.spin = Math.min(1, this.spin + dt / (T.spinUpS * (1 - T.fastSpinUp * this.hot)));
    }
    const cut = !this.primed || moved.kind === "cut";
    if (c) {
      const lagX = T.lagRestS + T.lagFastS * this.hot;
      this.headX += (c.x - this.headX) * (1 - Math.exp(-dt / lagX));
      this.headY += (c.y - this.headY) * (1 - Math.exp(-dt / T.lagYS));
      if (cut) {
        this.primed = true;
        this.headX = c.x;
        this.headY = c.y;
        this.sparks = [];
        this.owed = 0;
        this.spin = ready ? 0 : this.spin;
        this.srcX = c.x;
        this.srcY = c.y;
      }
      const sx = Math.max(0, Math.min(box.width - c.cellW, this.headX + c.cellW * 0.5));
      const sy = Math.max(
        c.cellH * 0.5,
        Math.min(box.height - c.cellH * 0.5, this.headY + c.cellH * 0.5),
      );
      const px0 = this.srcX;
      const py0 = this.srcY;
      const jump = cut || moved.kind === "rows" || Math.abs(sx - this.srcX) > box.width * 0.5;
      this.srcX = sx;
      this.srcY = sy;
      const inView = c.y > -c.cellH * 0.5 && c.y < box.height - c.cellH * 0.5;
      if (active && !cut && inView) {
        this.emit(dt, sx, sy, px0, py0, jump);
      }
    }
    const k = Math.exp(-dt * T.drag);
    for (const p of this.sparks) {
      p.vy += T.gravity * dt;
      p.vx *= k;
      p.vy *= k;
      p.x += p.vx * dt;
      p.y += p.vy * dt;
      p.age += dt;
    }
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    this.sparks = this.sparks.filter(
      (p) =>
        p.age < p.life &&
        p.y + box.top < vh + 24 &&
        p.y + box.top > -24 &&
        p.x + box.left > -24 &&
        p.x + box.left < vw + 24,
    );
  }

  private emit(dt: number, ox: number, oy: number, px0: number, py0: number, jump: boolean): void {
    const t = performance.now() / 1000;
    const flicker =
      1 +
      T.rateNoise *
        (0.55 * Math.sin(t * 2.3) +
          0.3 * Math.sin(t * 5.9 + 1.7) +
          0.15 * Math.sin(t * 13.1 + 0.4));
    this.owed += T.rate * Math.max(0, flicker) * dt * (1 - (1 - this.spin) ** 3);
    while (this.owed >= 1) {
      this.owed -= 1;
      if (this.sparks.length >= T.max) {
        this.sparks.shift();
      }
      const ember = this.rnd() * 100 < T.emberShare;
      const turn = ((this.rnd() - 0.5) * T.spreadDeg * Math.PI) / 180;
      const push = ember
        ? this.between(T.emberSpeedMin, T.emberSpeedMax)
        : this.between(T.speedMin, T.speedMax);
      const along = this.rnd();
      const lag = (1 - along) * dt;
      const vx = Math.cos(turn) * push;
      const vy = Math.sin(turn) * push;
      const bx = jump ? ox : px0 + (ox - px0) * along;
      const by = jump ? oy : py0 + (oy - py0) * along;
      this.sparks.push({
        ember,
        x: bx + vx * lag,
        y: by + vy * lag,
        vx,
        vy: vy + T.gravity * lag,
        age: lag,
        life: ember
          ? this.between(T.emberLifeMin, T.emberLifeMax)
          : this.between(T.lifeMin, T.lifeMax),
        w: this.between(T.widthMin, T.widthMax),
      });
    }
  }

  private draw(ctx: CanvasRenderingContext2D): void {
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "butt";
    const half = T.emberSize / 2;
    for (const p of this.sparks) {
      const heat = 1 - p.age / p.life;
      const colour = this.ramp[Math.round(heat * RAMP_STEPS)] ?? "rgb(0,0,0)";
      ctx.globalAlpha = Math.min(T.opacity, heat * T.fadeIn);
      if (p.ember) {
        ctx.fillStyle = colour;
        ctx.fillRect(Math.round(p.x - half), Math.round(p.y - half), T.emberSize, T.emberSize);
        continue;
      }
      ctx.strokeStyle = colour;
      ctx.lineWidth = p.w;
      ctx.beginPath();
      ctx.moveTo(p.x, p.y);
      ctx.lineTo(p.x - p.vx * T.lengthS, p.y - p.vy * T.lengthS);
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = "source-over";
  }
}
