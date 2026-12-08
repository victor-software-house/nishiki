export interface ThemePalette {
  readonly bg: string;
  readonly fg: string;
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
  "github-dark-default": { bg: "#0d1117", fg: "#e6edf3" },
  "github-dark": { bg: "#24292e", fg: "#e1e4e8" },
  monokai: { bg: "#272822", fg: "#f8f8f2" },
  "tokyo-night": { bg: "#1a1b26", fg: "#c0caf5" },
  "catppuccin-mocha": { bg: "#1e1e2e", fg: "#cdd6f4" },
  "rose-pine": { bg: "#191724", fg: "#e0def4" },
  dracula: { bg: "#282a36", fg: "#f8f8f2" },
  nord: { bg: "#2e3440", fg: "#d8dee9" },
  "vitesse-dark": { bg: "#121212", fg: "#dbd7ca" },
} as const satisfies Record<string, ThemePalette>;

export const DEFAULT_CELL: CellStyle = { fontSize: 14, lineHeight: 1.42 };
export const CURSOR_HEX = "#e3b341";

const dynamicPalettes = new Map<string, ThemePalette>();

export function registerThemePalettes(
  themes: ReadonlyArray<{ readonly name: string; readonly bg: string; readonly fg: string }>,
): void {
  for (const t of themes) {
    dynamicPalettes.set(t.name, { bg: t.bg, fg: t.fg });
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

export function getTermFont(): string {
  const raw = getComputedStyle(document.documentElement).getPropertyValue("--term-font").trim();
  return raw || '"Geist Mono", ui-monospace, Menlo, monospace';
}

export function measureCell(style: CellStyle = DEFAULT_CELL): CellMetrics {
  const fontSize = style.fontSize;
  const dpr = window.devicePixelRatio || 1;
  const ctx = document.createElement("canvas").getContext("2d");
  if (!ctx) {
    return { width: 8.4, height: Math.ceil(fontSize * style.lineHeight), ascent: fontSize };
  }
  ctx.font = `400 ${fontSize}px ${getTermFont()}`;
  const m = ctx.measureText("M");
  const width = Math.max(5, Math.round(m.width * dpr) / dpr);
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
