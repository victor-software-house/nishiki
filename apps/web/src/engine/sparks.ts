/** Where the torch is this frame, in viewport pixels, and how it moved. */
export interface Head {
  readonly x: number;
  readonly y: number;
  /** How far down its window the torch is, from 0 to 1. */
  readonly depth: number;
  /** How fast the writing runs along the line, in pixels a second. */
  readonly pace: number;
}

interface Spark {
  readonly ember: boolean;
  /** In front of the glass: it passes the controls and falls to the ground. */
  near: boolean;
  x: number;
  y: number;
  vx: number;
  vy: number;
  age: number;
  life: number;
  readonly width: number;
  /** How deep in the ground's slope it lands, from 0 to 1. */
  readonly depth: number;
  bounces: number;
  /** Seconds since it last touched something. Its streak never reaches back through what it hit. */
  free: number;
  lying: boolean;
}
export interface Box {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

/**
 * The approved shower: a steady stream from one source.
 *
 * Up to 60 tokens per second, the source follows the caret.
 * Above that speed, the source sweeps at the 60 tok/s pace and jumps to the caret.
 */
const T = {
  rate: 0.85 * (45 + 208),
  max: 420,
  spread: 143,
  speed: [260, 780],
  emberSpeed: [90, 250],
  life: [0.22, 0.6],
  emberLife: [0.7, 1.2],
  width: [0.9, 1.5],
  emberSize: 1.8,
  emberShare: 0.16,
  length: 0.028,
  gravity: 1300,
  drag: 1.6,
  opacity: 0.9,
  hold: 3,
  lagX: 0.05,
  lagY: 0.06,
  /** The writing's pace, in pixels a second along the line, above which the source sweeps and jumps. */
  leap: 3000,
  /** Seconds of one sweep, and how far off the caret must be for a jump to show. */
  burn: 0.2,
  gap: 130,
  /** Sparks added per jump above the steady rate. */
  kick: 5,
  lagLight: 0.05,
  strikeUp: 0.8,
  /** Share of sparks drawn over the glass. */
  near: 0.42,
  bounce: { rock: 0.34, control: 0.46, glass: 0.4 },
} as const;
const LIGHTS = 12;
/** How the source moves between its jumps, in pixels a second. */
export const HOSES = { sweep: 1900, spot: 450 } as const;
export type Hose = keyof typeof HOSES;

const STEPS = 32;
type Rgb = readonly [number, number, number];
const rgb = (hex: string): Rgb => {
  const n = Number.parseInt(hex.slice(1, 7), 16);
  return [n >> 16, (n >> 8) & 255, n & 255];
};
const mix = (a: Rgb, b: Rgb, k: number): Rgb => [
  a[0] + (b[0] - a[0]) * k,
  a[1] + (b[1] - a[1]) * k,
  a[2] + (b[2] - a[2]) * k,
];

/** Colours from white hot to cold. On a light ground the hot end is the deep one, or it would vanish. */
function ramp(accent: string, light: boolean): Array<string> {
  const a = rgb(accent);
  const white: Rgb = [255, 250, 238];
  const black: Rgb = [0, 0, 0];
  const stops: ReadonlyArray<readonly [number, Rgb]> = light
    ? [
        [1, mix(a, black, 0.12)],
        [0.6, a],
        [0, mix(a, white, 0.45)],
      ]
    : [
        [1, mix(a, white, 0.78)],
        [0.78, mix(a, white, 0.36)],
        [0.5, a],
        [0.25, mix(a, black, 0.42)],
        [0, mix(a, black, 0.72)],
      ];
  return Array.from({ length: STEPS + 1 }, (_, i) => {
    const heat = i / STEPS;
    const at = Math.max(
      1,
      stops.findIndex(([h]) => heat >= h),
    );
    const upper = stops[at - 1];
    const lower = stops[at];
    if (!upper || !lower) {
      return "rgb(0 0 0)";
    }
    const [hi, hot] = upper;
    const [lo, cold] = lower;
    const c = mix(cold, hot, (heat - lo) / (hi - lo));
    return `rgb(${c.map(Math.round).join(" ")})`;
  });
}

const between = ([a, b]: readonly [number, number]) => a + Math.random() * (b - a);

/**
 * Sharp streaks thrown from the caret, that fall, strike what stands under them and light it.
 *
 * The sparks behind the glass's front face bounce off the controls and the rim. The others fall past
 * them to the ground, bounce once or twice and go out where they lie.
 */
export class Sparks {
  private list: Array<Spark> = [];
  private colours = ramp("#ffb454", false);
  private light = false;
  private owed = 0;
  private heat = 0;
  private source = { x: 0, y: 0, lit: false, since: 0, burn: T.burn as number, reach: 0 };
  private glow = { x: 0, y: 0 };
  private clock = 0;
  private drawn: readonly [number, number, number, number] | null = null;
  hose: Hose = "sweep";
  /** Where a hand rests on the ground, which warms it a little. */
  hand: { readonly x: number; readonly y: number } | null = null;
  /** `x, y, power, reach` for the torch, the hand, and then the latest strikes. */
  readonly lights = new Float32Array(LIGHTS * 4);
  solids: ReadonlyArray<Box> = [];
  pane: Box | null = null;
  ground: (x: number) => number = () => Infinity;

  get alive(): boolean {
    return this.list.length > 0 || this.drawn !== null;
  }
  get glowing(): boolean {
    return (
      this.alive ||
      this.lights.some((v, i) => i % 4 === 2 && i !== 6 && v > 0.004) ||
      Math.abs((this.lights[6] ?? 0) - (this.hand ? 0.34 : 0)) > 0.004
    );
  }
  /** How strongly the torch burns now, from 0 to about 1. */
  get power(): number {
    return this.lights[2] ?? 0;
  }

  setAccent(accent: string, light: boolean): void {
    this.colours = ramp(accent, light);
    this.light = light;
  }
  /** Puts the torch out: a seek, a restart or a new document. What already flies goes on. */
  douse(): void {
    this.owed = 0;
    this.heat = 0;
    this.source.lit = false;
  }

  step(
    dt: number,
    head: Head | null,
    view: { readonly width: number; readonly height: number },
  ): void {
    this.clock += dt;
    for (let i = 2; i < LIGHTS; i++) {
      const power = this.lights[i * 4 + 2] ?? 0;
      const reach = this.lights[i * 4 + 3] ?? 0;
      this.lights[i * 4 + 2] = power * Math.exp(-dt / (reach > 100 ? 0.28 : 0.1));
    }
    const { hand } = this;
    const handPower = this.lights[6] ?? 0;
    this.lights[6] = handPower + ((hand ? 0.34 : 0) - handPower) * (1 - Math.exp(-dt / 0.14));
    if (hand) {
      this.lights[4] = hand.x;
      this.lights[5] = hand.y;
      this.lights[7] = 150;
    }
    if (head && dt) {
      this.emit(dt, head);
    } else if (!head) {
      this.heat = Math.max(0, this.heat - dt / 0.5);
      this.source.lit = false;
      this.lights[2] = (this.lights[2] ?? 0) * Math.exp(-dt / 0.12);
    }
    const k = Math.exp(-dt * T.drag);
    for (const p of this.list) {
      p.age += dt;
      p.free += dt;
      if (p.lying) {
        continue;
      }
      const [x, y] = [p.x, p.y];
      p.vy = (p.vy + T.gravity * dt) * k;
      p.vx *= k;
      p.x += p.vx * dt;
      p.y += p.vy * dt;
      if (p.near) {
        this.fall(p, view.height);
      } else {
        this.knock(p, x, y);
      }
    }
    this.list = this.list.filter(
      (p) => p.age < p.life && p.y < view.height + 24 && p.x > -24 && p.x < view.width + 24,
    );
  }

  /** The ground slopes toward the viewer, so each spark lands somewhere between its top and the foot of the page. */
  private fall(p: Spark, bottom: number): void {
    const top = this.ground(p.x);
    if (top >= bottom) {
      return;
    }
    let at = top + (bottom - 6 - top) * p.depth;
    const { pane } = this;
    // Behind the pane the ground is hidden. A spark in front of it lands below the pane's foot.
    if (pane && p.x > pane.left - 4 && p.x < pane.right + 4) {
      at = Math.max(at, pane.bottom + 5 + (bottom - pane.bottom - 10) * p.depth);
    }
    if (p.y < at || p.vy <= 0) {
      return;
    }
    p.y = at;
    this.hit(p);
    p.vy *= -T.bounce.rock;
    p.vx = p.vx * 0.6 + (Math.random() - 0.5) * 90;
    if (p.bounces > 1 || -p.vy < 60) {
      p.lying = true;
      p.life = p.age + 0.35 + Math.random() * 0.9;
    } else {
      p.life = Math.max(p.life, p.age + 0.45);
    }
  }

  private knock(p: Spark, x: number, y: number): void {
    for (const box of this.solids) {
      if (p.x < box.left || p.x > box.right || p.y < box.top || p.y > box.bottom) {
        continue;
      }
      if (x >= box.left && x <= box.right && y >= box.top && y <= box.bottom) {
        return;
      }
      this.hit(p);
      if (y < box.top || y > box.bottom) {
        p.y = y < box.top ? box.top - 0.5 : box.bottom + 0.5;
        p.vy *= -T.bounce.control;
        p.vx = p.vx * 0.85 + (Math.random() - 0.5) * 120;
      } else {
        p.x = x < box.left ? box.left - 0.5 : box.right + 0.5;
        p.vx *= -T.bounce.control;
      }
      p.life = Math.max(p.life, p.age + 0.22);
      return;
    }
    const { pane } = this;
    if (!pane) {
      return;
    }
    const side = p.x < pane.left + 1 ? pane.left + 1 : p.x > pane.right - 1 ? pane.right - 1 : null;
    if (side !== null && x > pane.left && x < pane.right) {
      this.hit(p);
      p.x = side;
      p.vx *= -T.bounce.glass;
    }
    if (p.y > pane.bottom - 1 && y <= pane.bottom && p.vy > 0) {
      this.hit(p);
      p.y = pane.bottom - 1;
      p.vy *= -T.bounce.glass;
      p.vx = p.vx * 0.8 + (Math.random() - 0.5) * 110;
      p.life = Math.max(p.life, p.age + 0.35);
      // After its first bounce it clears the rim and falls to the ground.
      p.near = true;
    }
  }

  private hit(p: Spark): void {
    const speed = Math.hypot(p.vx, p.vy);
    p.bounces++;
    p.free = 0;
    this.flash(p.x, p.y, Math.min(1, speed / 620) * (p.ember ? 1 : 0.75), 74);
  }
  private flash(x: number, y: number, power: number, reach: number): void {
    // The weakest light makes room for the new one.
    let slot = 2;
    for (let i = 3; i < LIGHTS; i++) {
      if ((this.lights[i * 4 + 2] ?? 0) < (this.lights[slot * 4 + 2] ?? 0)) {
        slot = i;
      }
    }
    if ((this.lights[slot * 4 + 2] ?? 0) < power) {
      this.lights.set([x, y, power, reach], slot * 4);
    }
  }

  /** Struck by hand: a short fan of sparks from one point, away from `turn`, in degrees. */
  burst(x: number, y: number, count: number, turn = -90, near = true): void {
    for (let i = 0; i < count; i++) {
      this.throw(x, y, turn, 120, 0, near, 0.62);
    }
    this.flash(x, y, Math.min(1.1, 0.25 + count / 20), 190);
  }

  private throw(
    x: number,
    y: number,
    turn: number,
    spread: number,
    age: number,
    near: boolean,
    force = 1,
  ): void {
    if (this.list.length >= T.max) {
      this.list.shift();
    }
    const ember = Math.random() < T.emberShare * (near ? 1.8 : 1);
    const angle = ((turn + (Math.random() - 0.5) * spread) * Math.PI) / 180;
    const push = between(ember ? T.emberSpeed : T.speed) * force;
    const vx = Math.cos(angle) * push;
    const vy = Math.sin(angle) * push;
    this.list.push({
      ember,
      near,
      vx,
      vy: vy + T.gravity * age,
      age,
      x: x + vx * age,
      y: y + vy * age,
      life: between(ember ? T.emberLife : T.life) * (near ? 1.35 : 1),
      width: between(T.width),
      depth: Math.random() ** 1.4,
      bounces: 0,
      free: age,
      lying: false,
    });
  }

  private emit(dt: number, head: Head): void {
    this.heat = Math.min(1, this.heat + dt / T.strikeUp);
    const { source } = this;
    if (!source.lit) {
      Object.assign(source, { x: head.x, y: head.y, lit: true, since: 0, reach: head.x });
      Object.assign(this.glow, { x: head.x, y: head.y });
    }
    let [x0, y0] = [source.x, source.y];
    source.y += (head.y - source.y) * (1 - Math.exp(-dt / T.lagY));
    const away = head.x - source.x;
    source.since += dt;
    // How far right the text has lately reached, where a sweep ends.
    source.reach = Math.max(head.x, source.reach - 500 * dt);
    if (head.pace < T.leap) {
      source.x += away * (1 - Math.exp(-dt / T.lagX));
    } else if (source.since >= source.burn && Math.abs(away) > T.gap) {
      source.x = x0 = head.x;
      y0 = source.y;
      source.since = 0;
      source.burn = T.burn * (0.75 + Math.random() * 0.5);
      this.owed += T.kick * this.heat;
    } else {
      source.x = Math.max(source.x, Math.min(source.reach, source.x + HOSES[this.hose] * dt));
    }
    // The light follows at its own pace, so a jump moves it and never makes it blink.
    const near = 1 - Math.exp(-dt / T.lagLight);
    this.glow.x += (source.x - this.glow.x) * near;
    this.glow.y += (source.y - this.glow.y) * near;
    const t = this.clock;
    const flicker = Math.max(
      0.08,
      1 +
        0.55 * Math.sin(t * 2.3) +
        0.3 * Math.sin(t * 5.9 + 1.7) +
        0.15 * Math.sin(t * 13.1 + 0.4),
    );
    const up = 1 - (1 - this.heat) ** 3;
    this.owed += T.rate * flicker * up * dt;
    this.lights.set([this.glow.x, this.glow.y, up * (0.5 + 0.5 * flicker), 300]);
    for (; this.owed >= 1; this.owed--) {
      const along = Math.random();
      this.throw(
        x0 + (source.x - x0) * along,
        y0 + (source.y - y0) * along,
        6,
        T.spread * (0.4 + 0.6 * up),
        (1 - along) * dt,
        Math.random() < T.near,
        0.55 + 0.45 * up,
      );
    }
  }

  draw(ctx: CanvasRenderingContext2D): void {
    if (this.drawn) {
      ctx.clearRect(...this.drawn);
    }
    this.drawn = null;
    if (!this.list.length) {
      return;
    }
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    ctx.globalCompositeOperation = this.light ? "source-over" : "lighter";
    const half = T.emberSize / 2;
    for (const p of this.list) {
      const heat = Math.max(0, 1 - p.age / p.life);
      ctx.globalAlpha = Math.min(T.opacity, heat * T.hold);
      const colour =
        this.colours[Math.round(heat * STEPS)] ?? this.colours[0] ?? "rgb(255 255 255)";
      const dot = p.ember || p.lying;
      const back = Math.min(T.length, p.free);
      const tx = dot ? p.x : p.x - p.vx * back;
      const ty = dot ? p.y : p.y - p.vy * back;
      if (dot) {
        ctx.fillStyle = colour;
        ctx.beginPath();
        ctx.arc(p.x, p.y, half, 0, 6.2832);
        ctx.fill();
      } else {
        ctx.strokeStyle = colour;
        ctx.lineWidth = p.width;
        ctx.beginPath();
        ctx.moveTo(p.x, p.y);
        ctx.lineTo(tx, ty);
        ctx.stroke();
      }
      x0 = Math.min(x0, p.x, tx);
      y0 = Math.min(y0, p.y, ty);
      x1 = Math.max(x1, p.x, tx);
      y1 = Math.max(y1, p.y, ty);
    }
    ctx.globalAlpha = 1;
    this.drawn = [x0 - 4, y0 - 4, x1 - x0 + 8, y1 - y0 + 8];
  }
}
