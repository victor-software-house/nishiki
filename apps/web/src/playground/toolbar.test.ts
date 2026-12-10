import { describe, expect, it } from "vitest";
import {
  matchLanguages,
  matchThemes,
  speedFromValue,
  speedLabel,
  stabilityFromValue,
} from "@/playground/toolbar";
import type { LanguageEntry, ThemeEntry } from "@/wasm/nishiki-wasm";

const LANGUAGES: ReadonlyArray<LanguageEntry> = [
  { id: "python", aliases: ["py"], tier: "compiled" },
  { id: "typescript", aliases: ["ts"], tier: "compiled" },
  { id: "toml", aliases: [], tier: "textmate" },
];

describe("playground toolbar", () => {
  it("labels each speed preset", () => {
    expect(speedLabel(60)).toBe("60 tok/s");
    expect(speedLabel(150)).toBe("150 tok/s");
    expect(speedLabel(400)).toBe("400 tok/s");
    expect(speedLabel(2000)).toBe("2k tok/s");
  });

  it("reads select values back into typed settings", () => {
    expect(speedFromValue("2000")).toBe(2000);
    expect(speedFromValue("61")).toBeUndefined();
    expect(stabilityFromValue("balanced")).toBe("balanced");
    expect(stabilityFromValue("slow")).toBeUndefined();
  });

  it("filters languages by id or alias, ignoring case", () => {
    expect(matchLanguages(LANGUAGES, "")).toEqual(LANGUAGES);
    expect(matchLanguages(LANGUAGES, "PY").map((l) => l.id)).toEqual(["python"]);
    expect(matchLanguages(LANGUAGES, "ts").map((l) => l.id)).toEqual(["typescript"]);
    expect(matchLanguages(LANGUAGES, " t ").map((l) => l.id)).toEqual([
      "python",
      "typescript",
      "toml",
    ]);
  });

  it("filters themes by name, ignoring case", () => {
    const swatches = ["#111111", "#222222", "#333333", "#444444"] as const;
    const themes: ReadonlyArray<ThemeEntry> = [
      { name: "github-dark-default", scheme: "dark", fg: "#e6edf3", bg: "#0d1117", swatches },
      { name: "catppuccin-latte", scheme: "light", fg: "#4c4f69", bg: "#eff1f5", swatches },
    ];
    expect(matchThemes(themes, "")).toEqual(themes);
    expect(matchThemes(themes, "GITHUB").map((t) => t.name)).toEqual(["github-dark-default"]);
    expect(matchThemes(themes, "zzz")).toEqual([]);
  });
});
