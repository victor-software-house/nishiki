import { describe, expect, it } from "vitest";
import { lineColAt, tokenSpanOf } from "@/playground/caret";

describe("playground caret helpers", () => {
  it("maps character offsets onto zero-based line and UTF-16 columns", () => {
    const sample = ["alpha", "", "beta"].join("\n");
    expect(lineColAt(sample, 0)).toEqual({ lineIdx: 0, utf16Col: 0 });
    expect(lineColAt(sample, 5)).toEqual({ lineIdx: 0, utf16Col: 5 });
    expect(lineColAt(sample, 6)).toEqual({ lineIdx: 1, utf16Col: 0 });
    expect(lineColAt(sample, 7)).toEqual({ lineIdx: 2, utf16Col: 0 });
    expect(lineColAt(sample, 10)).toEqual({ lineIdx: 2, utf16Col: 3 });
  });

  it("clamps out-of-range offsets safely", () => {
    const sample = ["ab", "cd"].join("\n");
    expect(lineColAt(sample, -10)).toEqual({ lineIdx: 0, utf16Col: 0 });
    expect(lineColAt(sample, 999)).toEqual({ lineIdx: 1, utf16Col: 2 });
  });

  it("extracts highlight spans from picked tokens", () => {
    expect(tokenSpanOf(null)).toBeNull();
    expect(
      tokenSpanOf({
        lineIdx: 2,
        token: {
          startByte: 4,
          endByte: 8,
          startUtf16: 4,
          endUtf16: 8,
          stackId: 1,
          styleId: 2,
          scopes: ["source.rust"],
          fg: "#ff0000",
          bg: null,
          font: [],
          fgSelector: null,
          bgSelector: null,
          fontSelector: null,
        },
      }),
    ).toEqual({ lineIdx: 2, startUtf16: 4, endUtf16: 8 });
  });
});
