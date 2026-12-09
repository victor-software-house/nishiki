import { describe, expect, it } from "vitest";
import { registerThemePalettes, resolvePalette, rgbCss, THEME_PALETTES } from "@/terminal/palettes";

describe("terminal palettes", () => {
  it("resolves built-in themes and falls back to github-dark-default", () => {
    expect(resolvePalette("monokai")).toEqual(THEME_PALETTES.monokai);
    expect(resolvePalette("unknown-theme-xyz")).toEqual(THEME_PALETTES["github-dark-default"]);
  });

  it("prefers dynamically registered palettes over built-in defaults", () => {
    registerThemePalettes([{ name: "custom-paper", bg: "#faf8f5", fg: "#1f2328" }]);
    expect(resolvePalette("custom-paper")).toEqual({ bg: "#faf8f5", fg: "#1f2328" });
  });

  it("formats CSS rgb triples", () => {
    expect(rgbCss(13, 17, 23)).toBe("rgb(13 17 23)");
  });
});
