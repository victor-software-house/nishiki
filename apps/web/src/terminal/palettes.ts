import type { Rgb } from "@/terminal/colour";
import { ensureContrast, hexRgb, isLight, mix } from "@/terminal/colour";

export interface ThemePalette {
  readonly bg: string;
  readonly fg: string;
  readonly scheme?: "dark" | "light";
  readonly swatches?: readonly [string, string, string, string];
}

export interface CellMetrics {
  readonly width: number;
  readonly height: number;
  readonly ascent: number;
}

export interface GridSize {
  readonly cols: number;
  readonly rows: number;
}

/** The terminal's font size and line height, as a multiple of the font size. */
export interface CellStyle {
  readonly fontSize: number;
  readonly lineHeight: number;
}

export const THEME_PALETTES = {
  "github-dark-default": { bg: "#0d1117", fg: "#e6edf3", scheme: "dark" },
  "github-dark": { bg: "#24292e", fg: "#e1e4e8", scheme: "dark" },
  monokai: { bg: "#272822", fg: "#f8f8f2", scheme: "dark" },
  "tokyo-night": { bg: "#1a1b26", fg: "#c0caf5", scheme: "dark" },
  "catppuccin-mocha": { bg: "#1e1e2e", fg: "#cdd6f4", scheme: "dark" },
  "rose-pine": { bg: "#191724", fg: "#e0def4", scheme: "dark" },
  dracula: { bg: "#282a36", fg: "#f8f8f2", scheme: "dark" },
  nord: { bg: "#2e3440", fg: "#d8dee9", scheme: "dark" },
  "vitesse-dark": { bg: "#121212", fg: "#dbd7ca", scheme: "dark" },
} as const satisfies Record<string, ThemePalette>;

export const DEFAULT_CELL: CellStyle = { fontSize: 14, lineHeight: 1.35 };
export const CURSOR_HEX = "#e3b341";

const dynamicPalettes = new Map<string, ThemePalette>();

export interface RegisteredThemeInput {
  readonly name: string;
  readonly bg: string;
  readonly fg: string;
  readonly scheme?: "dark" | "light";
  readonly swatches?: readonly [string, string, string, string];
}

interface MutableThemePalette {
  bg: string;
  fg: string;
  scheme?: "dark" | "light";
  swatches?: readonly [string, string, string, string];
}

export function registerThemePalettes(themes: ReadonlyArray<RegisteredThemeInput>): void {
  for (const t of themes) {
    const entry: MutableThemePalette = { bg: t.bg, fg: t.fg };
    if (t.scheme !== undefined) {
      entry.scheme = t.scheme;
    }
    if (t.swatches !== undefined) {
      entry.swatches = t.swatches;
    }
    dynamicPalettes.set(t.name, entry);
  }
}

export function resolvePalette(name: string): ThemePalette {
  const dyn = dynamicPalettes.get(name);
  if (dyn) {
    return dyn;
  }
  const entry = Object.entries(THEME_PALETTES).find(([k]) => k === name);
  return entry ? entry[1] : THEME_PALETTES["github-dark-default"];
}

/** Modern Ghostty-calibrated base ANSI hues (indices 1..6: red, green, yellow, blue, magenta, cyan). */
const DARK_ANSI_BASES: readonly [Rgb, Rgb, Rgb, Rgb, Rgb, Rgb] = [
  [247, 118, 142],
  [126, 212, 145],
  [227, 179, 65],
  [122, 162, 247],
  [187, 154, 247],
  [115, 218, 202],
];

const LIGHT_ANSI_BASES: readonly [Rgb, Rgb, Rgb, Rgb, Rgb, Rgb] = [
  [196, 48, 70],
  [28, 128, 72],
  [154, 103, 0],
  [9, 105, 218],
  [130, 80, 223],
  [16, 122, 138],
];

const CUBE_LEVELS = [0, 95, 135, 175, 215, 255] as const;

function hueOf(c: Rgb): number {
  const [r, g, b] = c;
  const max = Math.max(r, g, b);
  const d = max - Math.min(r, g, b);
  if (d < 24) {
    return -1;
  }
  const h =
    max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return h * 60;
}

/** Maps a swatch hue angle into ANSI slot 0..5 (red, green, yellow, blue, magenta, cyan). */
function ansiSlotForHue(hue: number): number {
  if (hue < 25 || hue >= 335) {
    return 0;
  }
  if (hue < 75) {
    return 2;
  }
  if (hue < 160) {
    return 1;
  }
  if (hue < 205) {
    return 5;
  }
  if (hue < 265) {
    return 3;
  }
  return 4;
}

function writeRgb(buf: Uint8Array, index: number, rgb: Rgb): void {
  const off = index * 3;
  buf[off] = Math.max(0, Math.min(255, Math.round(rgb[0])));
  buf[off + 1] = Math.max(0, Math.min(255, Math.round(rgb[1])));
  buf[off + 2] = Math.max(0, Math.min(255, Math.round(rgb[2])));
}

/**
 * Builds a complete 256-entry RGB palette (768 bytes) for `libghostty-vt`
 * tuned to the active VS Code theme (`bg`, `fg`, `scheme`, and `swatches`).
 *
 * Slots 0..15 adapt to dark and light themes with guaranteed readable contrast
 * against `bg` so shell prompts, `ls --color`, and `ctl-core` tables harmonize
 * with whichever theme is selected.
 */
export function buildAnsi256Palette(palette: ThemePalette): Uint8Array {
  const out = new Uint8Array(256 * 3);
  const bg = hexRgb(palette.bg);
  const fg = hexRgb(palette.fg);
  const light = palette.scheme ? palette.scheme === "light" : isLight(bg);
  const bases = light ? LIGHT_ANSI_BASES : DARK_ANSI_BASES;

  const themed: Array<Rgb> = [...bases];
  if (palette.swatches) {
    for (const hex of palette.swatches) {
      const rgb = hexRgb(hex);
      const hue = hueOf(rgb);
      if (hue >= 0) {
        const slot = ansiSlotForHue(hue);
        const existing = themed[slot];
        if (existing) {
          themed[slot] = mix(existing, rgb, 0.72);
        }
      }
    }
  }

  const white = light
    ? ensureContrast(mix(bg, fg, 0.42), bg, 2.8)
    : ensureContrast(mix(fg, bg, 0.14), bg, 4.5);
  const black = light ? ensureContrast(mix(bg, fg, 0.96), white, 4.5) : mix(bg, fg, 0.14);
  const brightBlack = light
    ? ensureContrast(mix(bg, fg, 0.72), bg, 5.5)
    : ensureContrast(mix(bg, fg, 0.52), bg, 5.5);
  const brightWhite = light
    ? mix(bg, [255, 255, 255], 0.15)
    : ensureContrast(mix(fg, [255, 255, 255], 0.65), bg, 7.0);

  writeRgb(out, 0, black);
  writeRgb(out, 7, white);
  writeRgb(out, 8, brightBlack);
  writeRgb(out, 15, brightWhite);

  for (let i = 0; i < 6; i += 1) {
    const raw = themed[i] ?? bases[i];
    if (!raw) {
      continue;
    }
    const normal = ensureContrast(raw, bg, 4.5);
    const brightTarget: Rgb = light
      ? mix(normal, [0, 0, 0], 0.14)
      : mix(normal, [255, 255, 255], 0.18);
    const bright = ensureContrast(brightTarget, bg, 4.8);
    writeRgb(out, i + 1, normal);
    writeRgb(out, i + 9, bright);
  }

  let idx = 16;
  for (const r of CUBE_LEVELS) {
    for (const g of CUBE_LEVELS) {
      for (const b of CUBE_LEVELS) {
        writeRgb(out, idx, [r, g, b]);
        idx += 1;
      }
    }
  }
  for (let i = 0; i < 24; i += 1) {
    const level = 8 + i * 10;
    writeRgb(out, 232 + i, [level, level, level]);
  }
  return out;
}

export function getTermFont(): string {
  const raw = getComputedStyle(document.documentElement).getPropertyValue("--term-font").trim();
  return raw || '"Fira Lines", "Fira Code", ui-monospace, Menlo, monospace';
}

export function measureCell(style: CellStyle = DEFAULT_CELL): CellMetrics {
  const fontSize = style.fontSize;
  const ctx = document.createElement("canvas").getContext("2d");
  if (!ctx) {
    return { width: 8.4, height: Math.ceil(fontSize * style.lineHeight), ascent: fontSize };
  }
  ctx.font = `400 ${fontSize}px ${getTermFont()}`;
  const m = ctx.measureText("M");
  const avg = ctx.measureText("MMMMMMMMMM").width / 10;
  const width = Math.max(5, avg > 0 ? avg : m.width);
  const rawH =
    m.fontBoundingBoxAscent > 0 && m.fontBoundingBoxDescent >= 0
      ? m.fontBoundingBoxAscent + m.fontBoundingBoxDescent
      : fontSize * 1.25;
  const height = Math.max(fontSize + 4, Math.ceil(Math.max(rawH, fontSize * style.lineHeight)));
  const ascent = Math.round((height - rawH) * 0.5 + (m.fontBoundingBoxAscent || fontSize * 0.85));
  return { width, height, ascent };
}

export function rgbCss(r: number, g: number, b: number): string {
  return `rgb(${r} ${g} ${b})`;
}
