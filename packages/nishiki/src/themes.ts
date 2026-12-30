/**
 * Bundled theme registry metadata and custom TextMate theme JSON helpers.
 */

/** Theme colour appearance. */
export type ThemeAppearance = "dark" | "light";

/** Metadata for a bundled Shiki-compatible theme. */
export interface ThemeInfo {
  readonly id: string;
  readonly appearance: ThemeAppearance;
}

/** Style settings for a TextMate theme token color rule. */
export interface ThemeTokenColorSettings {
  readonly foreground?: string;
  readonly background?: string;
  readonly fontStyle?: string;
}

/** One token color rule in a TextMate theme JSON object. */
export interface ThemeTokenColor {
  readonly name?: string;
  readonly scope?: string | ReadonlyArray<string>;
  readonly settings: ThemeTokenColorSettings;
}

/** Concrete TextMate / VS Code theme JSON object accepted by `registerTheme`. */
export interface ThemeInput {
  readonly name?: string;
  readonly type?: ThemeAppearance;
  readonly colors?: Readonly<Record<string, string>>;
  readonly tokenColors?: ReadonlyArray<ThemeTokenColor>;
  readonly fg?: string;
  readonly bg?: string;
}

/** Custom theme registration accepted by `createHighlighter`. */
export interface CustomThemeRegistration {
  readonly name: string;
  readonly theme: string | ThemeInput;
}

/** All 64 bundled permissive Shiki theme IDs in alphabetical order. */
export const BUNDLED_THEMES = [
  "andromeeda",
  "ayu-dark",
  "ayu-light",
  "ayu-mirage",
  "catppuccin-frappe",
  "catppuccin-latte",
  "catppuccin-macchiato",
  "catppuccin-mocha",
  "dark-plus",
  "dracula",
  "dracula-soft",
  "everforest-dark",
  "everforest-light",
  "github-dark",
  "github-dark-default",
  "github-dark-dimmed",
  "github-dark-high-contrast",
  "github-light",
  "github-light-default",
  "github-light-high-contrast",
  "gruvbox-dark-hard",
  "gruvbox-dark-medium",
  "gruvbox-dark-soft",
  "gruvbox-light-hard",
  "gruvbox-light-medium",
  "gruvbox-light-soft",
  "horizon",
  "horizon-bright",
  "houston",
  "kanagawa-dragon",
  "kanagawa-lotus",
  "kanagawa-wave",
  "laserwave",
  "light-plus",
  "material-theme",
  "material-theme-darker",
  "material-theme-lighter",
  "material-theme-ocean",
  "material-theme-palenight",
  "min-dark",
  "min-light",
  "monokai",
  "night-owl",
  "night-owl-light",
  "nord",
  "one-dark-pro",
  "one-light",
  "plastic",
  "poimandres",
  "red",
  "rose-pine",
  "rose-pine-dawn",
  "rose-pine-moon",
  "slack-dark",
  "slack-ochin",
  "snazzy-light",
  "solarized-dark",
  "solarized-light",
  "synthwave-84",
  "tokyo-night",
  "vesper",
  "vitesse-black",
  "vitesse-dark",
  "vitesse-light",
] as const;

/** Union of all bundled theme names. */
export type BundledThemeName = (typeof BUNDLED_THEMES)[number];

const LIGHT_THEME_IDS = new Set<string>([
  "ayu-light",
  "catppuccin-latte",
  "everforest-light",
  "github-light",
  "github-light-default",
  "github-light-high-contrast",
  "gruvbox-light-hard",
  "gruvbox-light-medium",
  "gruvbox-light-soft",
  "horizon-bright",
  "kanagawa-lotus",
  "light-plus",
  "material-theme-lighter",
  "min-light",
  "night-owl-light",
  "one-light",
  "rose-pine-dawn",
  "slack-ochin",
  "snazzy-light",
  "solarized-light",
  "vitesse-light",
]);

const BUNDLED_THEME_SET = new Set<string>(BUNDLED_THEMES);

/** Returns `true` when `name` matches a bundled theme ID (case-insensitive). */
export function isBundledTheme(name: string): boolean {
  return BUNDLED_THEME_SET.has(name.toLowerCase());
}

/** Returns metadata for a bundled theme, or `undefined` if not bundled. */
export function getThemeInfo(name: string): ThemeInfo | undefined {
  const normalized = name.toLowerCase();
  if (!BUNDLED_THEME_SET.has(normalized)) {
    return undefined;
  }
  return {
    id: normalized,
    appearance: LIGHT_THEME_IDS.has(normalized) ? "light" : "dark",
  };
}

/**
 * Validates and serializes a custom TextMate theme JSON string or object
 * for `registerTheme`.
 */
export function normalizeThemeJson(input: string | ThemeInput): string {
  if (typeof input === "string") {
    const trimmed = input.trim();
    if (trimmed.length === 0) {
      throw new Error("Theme JSON string cannot be empty");
    }
    return trimmed;
  }
  return JSON.stringify(input);
}
