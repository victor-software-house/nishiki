import { describe, expect, it } from "vitest";
import type { Rgb } from "@/stage/colour";
import { contrast, hexRgb, luminance } from "@/stage/colour";
import {
  buildAnsi256Palette,
  registerThemePalettes,
  resolvePalette,
  rgbCss,
  THEME_PALETTES,
} from "@/terminal/palettes";

function slotRgb(buf: Uint8Array, idx: number): Rgb {
  return [buf[idx * 3] ?? 0, buf[idx * 3 + 1] ?? 0, buf[idx * 3 + 2] ?? 0];
}

describe("terminal palettes", () => {
  it("resolves built-in themes and falls back to github-dark-default", () => {
    expect(resolvePalette("monokai")).toEqual(THEME_PALETTES.monokai);
    expect(resolvePalette("unknown-theme-xyz")).toEqual(THEME_PALETTES["github-dark-default"]);
  });

  it("prefers dynamically registered palettes over built-in defaults", () => {
    registerThemePalettes([
      {
        name: "custom-paper",
        bg: "#faf8f5",
        fg: "#1f2328",
        scheme: "light",
        swatches: ["#cf222e", "#8250df", "#0a3069", "#0550ae"],
      },
    ]);
    expect(resolvePalette("custom-paper")).toEqual({
      bg: "#faf8f5",
      fg: "#1f2328",
      scheme: "light",
      swatches: ["#cf222e", "#8250df", "#0a3069", "#0550ae"],
    });
  });

  it("builds readable 256-entry ANSI palettes for both dark and light themes", () => {
    const dark = {
      bg: "#1a1b26",
      fg: "#c0caf5",
      scheme: "dark" as const,
      swatches: ["#bb9af7", "#7aa2f7", "#9ece6a", "#ff9e64"] as const,
    };
    const light = {
      bg: "#eff1f5",
      fg: "#4c4f69",
      scheme: "light" as const,
      swatches: ["#8839ef", "#1e66f5", "#40a02b", "#fe640b"] as const,
    };
    const dracula = {
      bg: "#282a36",
      fg: "#f8f8f2",
      scheme: "dark" as const,
      swatches: ["#ff79c6", "#50fa7b", "#f1fa8c", "#bd93f9"] as const,
    };
    const nord = {
      bg: "#2e3440",
      fg: "#d8dee9",
      scheme: "dark" as const,
      swatches: ["#81a1c1", "#88c0d0", "#a3be8c", "#b48ead"] as const,
    };

    for (const theme of [dark, light, dracula, nord]) {
      const buf = buildAnsi256Palette(theme);
      expect(buf.length).toBe(256 * 3);
      const bgRgb = hexRgb(theme.bg);
      for (const slot of [1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14]) {
        expect(contrast(slotRgb(buf, slot), bgRgb)).toBeGreaterThanOrEqual(4.2);
      }
      expect(contrast(slotRgb(buf, 0), slotRgb(buf, 7))).toBeGreaterThanOrEqual(4.5);
      expect(contrast(slotRgb(buf, 8), slotRgb(buf, 15))).toBeGreaterThanOrEqual(4.5);
      expect(luminance(slotRgb(buf, 0))).toBeLessThan(luminance(slotRgb(buf, 8)));
      expect(luminance(slotRgb(buf, 8))).toBeLessThan(luminance(slotRgb(buf, 7)));
      expect(luminance(slotRgb(buf, 7))).toBeLessThan(luminance(slotRgb(buf, 15)));
      if (theme.scheme === "dark") {
        expect(contrast(slotRgb(buf, 15), bgRgb)).toBeGreaterThanOrEqual(7.0);
      }
      expect(slotRgb(buf, 16)).toEqual([0, 0, 0]);
      expect(slotRgb(buf, 231)).toEqual([255, 255, 255]);
      expect(slotRgb(buf, 232)).toEqual([8, 8, 8]);
      expect(slotRgb(buf, 255)).toEqual([238, 238, 238]);
    }
  });

  it("formats CSS rgb triples", () => {
    expect(rgbCss(13, 17, 23)).toBe("rgb(13 17 23)");
  });
});
