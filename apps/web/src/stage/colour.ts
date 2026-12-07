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

function toHsl(c: Rgb): readonly [number, number, number] {
  const r = c[0] / 255;
  const g = c[1] / 255;
  const b = c[2] / 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  if (max === min) {
    return [0, 0, l];
  }
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  const h =
    max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h / 6, s, l];
}

function fromHsl(h: number, s: number, l: number): Rgb {
  const f = (n: number): number => {
    const k = (n + h * 12) % 12;
    const a = s * Math.min(l, 1 - l);
    return Math.round((l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1))) * 255);
  };
  return [f(0), f(8), f(4)];
}

function channel(v: number): number {
  const x = v / 255;
  return x <= 0.039_28 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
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

/**
 * Raises a colour's HSL lightness until it reads on `ground`.
 *
 * Greys (chroma under 48) need 4.6:1, other colours 6:1.
 * Hue and saturation stay, so a theme keeps its character.
 */
export function lift(c: Rgb, ground: Rgb): Rgb {
  const grey = Math.max(...c) - Math.min(...c) < 48;
  const target = grey ? 4.6 : 6;
  if (contrast(c, ground) >= target) {
    return c;
  }
  const [h, s, start] = toHsl(c);
  let l = start;
  let out = c;
  while (l < 0.97) {
    l = Math.min(0.97, l + 0.01);
    out = fromHsl(h, s, l);
    if (contrast(out, ground) >= target) {
      break;
    }
  }
  return out;
}
