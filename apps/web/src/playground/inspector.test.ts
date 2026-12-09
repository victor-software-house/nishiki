import { describe, expect, it } from "vitest";
import { buildInspectorContent, findTokenAt, shortSampleLabel } from "@/playground/inspector";
import type { HighlightResponse } from "@/wasm/nishiki-wasm";

const SAMPLE_RESULT: HighlightResponse = {
  resolvedLanguage: "rust",
  tier: "compiled",
  detection: null,
  themeName: "tokyo-night",
  themeScheme: "dark",
  themeFg: "#c0caf5",
  themeBg: "#1a1b26",
  html: "",
  styles: [],
  spanCount: 2,
  tokenCount: 2,
  uniqueStacks: 2,
  lines: [
    {
      text: "pub fn main()",
      runs: [],
      tokens: [
        {
          startByte: 0,
          endByte: 3,
          startUtf16: 0,
          endUtf16: 3,
          stackId: 7,
          styleId: 1,
          scopes: ["storage.modifier.rust", "source.rust"],
          fg: "#f97583",
          bg: null,
          font: ["bold"],
          fgSelector: "storage.modifier",
          bgSelector: null,
          fontSelector: "storage",
        },
        {
          startByte: 4,
          endByte: 6,
          startUtf16: 4,
          endUtf16: 6,
          stackId: 8,
          styleId: 2,
          scopes: ["keyword.declaration.rust", "source.rust"],
          fg: "#bb9af7",
          bg: null,
          font: [],
          fgSelector: "keyword",
          bgSelector: null,
          fontSelector: null,
        },
      ],
    },
    { text: "", runs: [], tokens: [] },
  ],
};

describe("playground inspector", () => {
  it("finds tokens by UTF-16 column and falls back to the last token on the line", () => {
    expect(findTokenAt(SAMPLE_RESULT, 0, 1)?.token.stackId).toBe(7);
    expect(findTokenAt(SAMPLE_RESULT, 0, 5)?.token.stackId).toBe(8);
    expect(findTokenAt(SAMPLE_RESULT, 0, 20)?.token.stackId).toBe(8);
    expect(findTokenAt(SAMPLE_RESULT, 1, 0)).toBeNull();
    expect(findTokenAt(SAMPLE_RESULT, 99, 0)).toBeNull();
  });

  it("renders a hint when no token is picked and full token details when picked", () => {
    const container = document.createElement("div");
    buildInspectorContent(container, SAMPLE_RESULT, null);
    expect(container.textContent).toContain("Hover a token");

    const picked = findTokenAt(SAMPLE_RESULT, 0, 0);
    buildInspectorContent(container, SAMPLE_RESULT, picked);
    expect(container.textContent).toContain('"pub"');
    expect(container.textContent).toContain("Stack(7)");
    expect(container.textContent).toContain("storage.modifier.rust");
    expect(container.textContent).toContain("#f97583");
  });

  it("trims parenthetical suffixes from sample labels", () => {
    expect(shortSampleLabel("Rust Stream (async)")).toBe("Rust Stream");
    expect(shortSampleLabel("Plain Label")).toBe("Plain Label");
  });
});
