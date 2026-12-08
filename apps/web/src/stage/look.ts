import type { Rgb } from "@/stage/colour";
import { hexRgb, isLight, lift, mix, rgbHex } from "@/stage/colour";
import type { ThemeEntry } from "@/wasm/nishiki-wasm";

/** Turns a terminal cell colour into the CSS colour that reads on the glass. */
export interface ColourLift {
  css(r: number, g: number, b: number): string;
}

/** The accent picked by hand for the themes the stage shows first. */
const ACCENTS = new Map<string, string>([
  ["github-dark-default", "#e3b341"],
  ["monokai", "#e6db74"],
  ["vesper", "#ffc799"],
  ["rose-pine", "#f6c177"],
  ["nord", "#ebcb8b"],
  ["kanagawa-dragon", "#c4b28a"],
  ["tokyo-night", "#e0af68"],
  ["everforest-dark", "#dbbc7f"],
  ["catppuccin-mocha", "#f9e2af"],
]);

const FALLBACK_ACCENT = "#e3b341";

/** How much of the theme background tints the glass, from 0 to 1, as `--glass-tint` in `stage.css`. */
const GLASS_TINT = 0.06;

/** The tint of a light theme's glass, as `--glass-tint` in the light tone of `fluid.css`. */
const LIGHT_GLASS_TINT = 0.72;

/** The ground under the glass when no photograph is shown. */
const PLAIN_GROUND: Rgb = [30, 38, 47];

function hueDegrees(c: Rgb): number {
  const [r, g, b] = c;
  const max = Math.max(r, g, b);
  const d = max - Math.min(r, g, b);
  if (d === 0) {
    return 0;
  }
  const h =
    max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return h * 60;
}

/** The most saturated warm swatch of a theme, or the shared gold. */
function warmAccent(theme: ThemeEntry): string {
  let best = FALLBACK_ACCENT;
  let bestChroma = 60;
  for (const hex of theme.swatches) {
    const c = hexRgb(hex);
    const chroma = Math.max(...c) - Math.min(...c);
    const hue = hueDegrees(c);
    if (hue >= 20 && hue <= 70 && chroma > bestChroma) {
      best = hex;
      bestChroma = chroma;
    }
  }
  return best;
}

/**
 * The stage's colours: the theme accent, the glass tint and the token lift.
 *
 * The lift raises each token colour until it reads on the photograph behind the glass.
 * It changes when the theme or the photograph changes.
 */
class StageLook implements ColourLift {
  accent = FALLBACK_ACCENT;
  private readonly themes = new Map<string, ThemeEntry>();
  private theme: ThemeEntry | null = null;
  private photo: Rgb = PLAIN_GROUND;
  private ground: Rgb = PLAIN_GROUND;
  private readonly lifted = new Map<number, string>();
  private readonly listeners = new Set<() => void>();

  registerThemes(themes: ReadonlyArray<ThemeEntry>): void {
    for (const t of themes) {
      this.themes.set(t.name, t);
    }
  }

  /** The themes the swatch row offers: those with a hand-picked accent, in that order. */
  featuredThemes(): ReadonlyArray<ThemeEntry> {
    return [...ACCENTS.keys()].flatMap((name) => {
      const t = this.themes.get(name);
      return t ? [t] : [];
    });
  }

  setTheme(name: string): void {
    this.theme = this.themes.get(name) ?? null;
    this.accent = this.theme
      ? (ACCENTS.get(this.theme.name) ?? warmAccent(this.theme))
      : FALLBACK_ACCENT;
    this.refresh();
  }

  setPhoto(sample: Rgb | null): void {
    this.photo = sample ?? PLAIN_GROUND;
    this.refresh();
  }

  css(r: number, g: number, b: number): string {
    const key = (r << 16) | (g << 8) | b;
    const hit = this.lifted.get(key);
    if (hit !== undefined) {
      return hit;
    }
    const out = rgbHex(lift([r, g, b], this.ground));
    this.lifted.set(key, out);
    return out;
  }

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  private refresh(): void {
    const bg: Rgb = this.theme ? hexRgb(this.theme.bg) : PLAIN_GROUND;
    const light = isLight(bg);
    this.ground = mix(this.photo, bg, light ? LIGHT_GLASS_TINT : GLASS_TINT);
    this.lifted.clear();
    const html = document.documentElement;
    html.dataset["stageTone"] = light ? "light" : "dark";
    html.style.setProperty("--accent", this.accent);
    html.style.setProperty("--glass-rgb", bg.join(", "));
    for (const listener of this.listeners) {
      listener();
    }
  }
}

export const stageLook = new StageLook();
