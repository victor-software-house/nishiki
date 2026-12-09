import { GhosttyCellWide } from "@victor-software-house/ghostty-wasm/abi";
import { describe, expect, it } from "vitest";
import { computeSelectionSpan, formatSelectedText, spacer, wordCell } from "@/terminal/selection";

describe("terminal selection", () => {
  it("identifies word cells and treats wide-glyph spacers as part of their glyph", () => {
    const row = ["f", "o", "o", "(", "漢", "", ")"];
    expect(wordCell(row, 1)).toBe(true);
    expect(wordCell(row, 3)).toBe(false);
    expect(wordCell(row, 4)).toBe(true);
    expect(wordCell(row, 5)).toBe(true);
    expect(wordCell(row, 6)).toBe(false);
  });

  it("detects wide-character spacer bits from packed cell high words", () => {
    expect(spacer(GhosttyCellWide.NARROW << 10)).toBe(false);
    expect(spacer(GhosttyCellWide.WIDE << 10)).toBe(false);
    expect(spacer(GhosttyCellWide.SPACER_TAIL << 10)).toBe(true);
    expect(spacer(GhosttyCellWide.SPACER_HEAD << 10)).toBe(true);
  });

  it("expands double-click word selections cleanly across forward and backward drags", () => {
    const line0 = "hello foo(bar) baz".split("");
    const span = computeSelectionSpan(
      {
        anchor: { line: 0, col: 7, cell: 7 },
        head: { line: 0, col: 7, cell: 7 },
        unit: "word",
      },
      line0.length,
      () => line0,
    );
    expect(span).toEqual({ start: { line: 0, col: 6 }, end: { line: 0, col: 9 } });

    const reversed = computeSelectionSpan(
      {
        anchor: { line: 0, col: 12, cell: 12 },
        head: { line: 0, col: 7, cell: 7 },
        unit: "word",
      },
      line0.length,
      () => line0,
    );
    expect(reversed).toEqual({ start: { line: 0, col: 6 }, end: { line: 0, col: 13 } });
  });

  it("trims trailing blanks on hard breaks and joins soft-wrapped lines", () => {
    const text = formatSelectedText({ start: { line: 0, col: 0 }, end: { line: 2, col: 5 } }, 6, [
      { cells: ["h", "e", "l", "l", "o", " "], wrapped: true },
      { cells: ["w", "o", "r", "l", "d", " "], wrapped: false },
      { cells: ["n", "e", "x", "t", " ", " "], wrapped: false },
    ]);
    expect(text).toBe("hello world\nnext");
  });
});
