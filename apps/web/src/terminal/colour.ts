/** An sRGB colour as three 0 to 255 channels. */
export type Rgb = readonly [number, number, number];

export function hexRgb(hex: string): Rgb {
  const n = Number.parseInt(hex.slice(1, 7), 16);
  return [n >> 16, (n >> 8) & 255, n & 255];
}

export function rgbHex(c: Rgb): string {
  return `#${c
    .map((v) =>
      Math.max(0, Math.min(255, Math.round(v)))
        .toString(16)
        .padStart(2, "0"),
    )
    .join("")}`;
}

function linear(v: number): number {
  const x = v / 255;
  return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
}

function gamma(x: number): number {
  return (x <= 0.0031308 ? 12.92 * x : 1.055 * x ** (1 / 2.4) - 0.055) * 255;
}

/** An OKLCH colour: lightness 0 to 1, chroma, and hue in radians. */
type Oklch = readonly [number, number, number];

function toOklch(c: Rgb): Oklch {
  const r = linear(c[0]);
  const g = linear(c[1]);
  const b = linear(c[2]);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const L = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const A = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const B = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return [L, Math.hypot(A, B), Math.atan2(B, A)];
}

/** The linear sRGB channels of an OKLCH colour, which fall outside 0 to 1 when it is out of gamut. */
function oklchLinear(L: number, C: number, h: number): readonly [number, number, number] {
  const A = C * Math.cos(h);
  const B = C * Math.sin(h);
  const l = (L + 0.3963377774 * A + 0.2158037573 * B) ** 3;
  const m = (L - 0.1055613458 * A - 0.0638541728 * B) ** 3;
  const s = (L - 0.0894841775 * A - 1.291485548 * B) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
}

function inGamut(c: readonly [number, number, number]): boolean {
  return c.every((v) => v >= -1e-4 && v <= 1 + 1e-4);
}

/** The sRGB colour at this OKLCH lightness and hue, with the most chroma up to `C` that sRGB can show. */
function fromOklch(L: number, C: number, h: number): Rgb {
  let lo = 0;
  let hi = C;
  if (!inGamut(oklchLinear(L, hi, h))) {
    for (let i = 0; i < 16; i++) {
      const mid = (lo + hi) / 2;
      if (inGamut(oklchLinear(L, mid, h))) {
        lo = mid;
      } else {
        hi = mid;
      }
    }
    hi = lo;
  }
  const [r, g, b] = oklchLinear(L, hi, h);
  return [
    gamma(Math.min(1, Math.max(0, r))),
    gamma(Math.min(1, Math.max(0, g))),
    gamma(Math.min(1, Math.max(0, b))),
  ];
}

function channel(v: number): number {
  const x = v / 255;
  return x <= 3.928e-2 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
}

/** WCAG relative luminance. */
export function luminance(c: Rgb): number {
  return 0.2126 * channel(c[0]) + 0.7152 * channel(c[1]) + 0.0722 * channel(c[2]);
}

/** WCAG contrast ratio between two colours. */
export function contrast(a: Rgb, b: Rgb): number {
  const x = luminance(a);
  const y = luminance(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

/** Mixes `a` toward `b` by `k`, from 0 (all `a`) to 1 (all `b`). */
export function mix(a: Rgb, b: Rgb, k: number): Rgb {
  return [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
}

/** The luminance where white and black contrast equally with a colour. */
const MID_LUMINANCE = 0.18;

/** Whether dark text reads better than light text on this colour. */
export function isLight(c: Rgb): boolean {
  return luminance(c) > MID_LUMINANCE;
}

/** The contrast a lifted colour reaches on its ground: the WCAG minimum for large text and interface parts. */
const LIFT_CONTRAST = 3;

/** Raises or lowers a colour's OKLCH lightness until its contrast against `ground` reaches `minRatio`. */
export function ensureContrast(c: Rgb, ground: Rgb, minRatio = 4.5): Rgb {
  if (contrast(c, ground) >= minRatio) {
    return c;
  }
  const [start, chroma, hue] = toOklch(c);
  const step = isLight(ground) ? -0.015 : 0.015;
  let out = c;
  for (let L = start + step; step > 0 ? L <= 1 : L >= 0; L += step) {
    out = fromOklch(Math.max(0, Math.min(1, L)), chroma, hue);
    if (contrast(out, ground) >= minRatio) {
      return out;
    }
  }
  return out;
}

/**
 * Raises a colour's OKLCH lightness until it reads on `ground`.
 *
 * Hue and chroma stay, so a theme keeps its colour.
 * Chroma drops only where sRGB cannot show it at the new lightness.
 */
export function lift(c: Rgb, ground: Rgb): Rgb {
  return ensureContrast(c, ground, LIFT_CONTRAST);
}
