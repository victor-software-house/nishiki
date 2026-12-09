import { describe, expect, it } from "vitest";
import {
  findTokenAt,
  inspectedToken,
  shortSampleLabel,
  tokenSpanSummary,
} from "@/playground/inspector";
import { SAMPLE_RESULT } from "@/playground/testdata/sample-result";

describe("playground inspector", () => {
  it("finds tokens by UTF-16 column and falls back to the last token on the line", () => {
    expect(findTokenAt(SAMPLE_RESULT, 0, 1)?.token.stackId).toBe(7);
    expect(findTokenAt(SAMPLE_RESULT, 0, 5)?.token.stackId).toBe(8);
    expect(findTokenAt(SAMPLE_RESULT, 0, 20)?.token.stackId).toBe(8);
    expect(findTokenAt(SAMPLE_RESULT, 1, 0)).toBeNull();
    expect(findTokenAt(SAMPLE_RESULT, 99, 0)).toBeNull();
  });

  it("carries the token text and the theme facts into the inspected token", () => {
    expect(inspectedToken(SAMPLE_RESULT, null)).toBeNull();
    const inspected = inspectedToken(SAMPLE_RESULT, findTokenAt(SAMPLE_RESULT, 0, 0));
    expect(inspected?.text).toBe("pub");
    expect(inspected?.themeName).toBe("tokyo-night");
    expect(inspected && tokenSpanSummary(inspected)).toBe(
      "Ln 1 · bytes [0, 3) · utf16 [0, 3) · Stack(7)",
    );
  });

  it("trims parenthetical suffixes from sample labels", () => {
    expect(shortSampleLabel("Rust Stream (async)")).toBe("Rust Stream");
    expect(shortSampleLabel("Plain Label")).toBe("Plain Label");
  });
});
