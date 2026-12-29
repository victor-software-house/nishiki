import { describe, expect, test } from "bun:test";
import { createMockWasm } from "../../../nishiki/src/__tests__/mock-wasm.ts";
import {
  buildSplitRows,
  DIFF_FLAG_ALGORITHM_MYERS,
  DIFF_FLAG_ALGORITHM_PATIENCE,
  DIFF_FLAG_DISABLE_SLIDER,
  DIFF_FLAG_ENABLE_MOVES,
  DIFF_FLAG_INTRALINE_CHAR,
  DIFF_FLAG_INTRALINE_OFF,
  DIFF_FLAG_WHITESPACE_ALL,
  DIFF_FLAG_WHITESPACE_TRAILING,
  type DiffLine,
  diffLines,
  diffUnified,
  encodeDiffFlags,
  setDefaultDiffBridge,
} from "../index.ts";
import { DiffWasmBridge } from "../wasm.ts";

describe("@victor-software-house/diffs core API", () => {
  test("encodeDiffFlags matches crates/nishiki-sdk-wasm/src/diff.rs bitfield", () => {
    expect(encodeDiffFlags()).toBe(0);
    expect(
      encodeDiffFlags({ algorithm: "histogram", intraline: "word", whitespace: "exact" }),
    ).toBe(0);
    expect(
      encodeDiffFlags({
        algorithm: "patience",
        intraline: "char",
        whitespace: "ignore-trailing",
        slider: false,
        detectMoves: true,
      }),
    ).toBe(
      DIFF_FLAG_ALGORITHM_PATIENCE |
        DIFF_FLAG_INTRALINE_CHAR |
        DIFF_FLAG_WHITESPACE_TRAILING |
        DIFF_FLAG_DISABLE_SLIDER |
        DIFF_FLAG_ENABLE_MOVES,
    );
    expect(
      encodeDiffFlags({
        algorithm: "myers",
        intraline: "off",
        whitespace: "ignore-all",
      }),
    ).toBe(DIFF_FLAG_ALGORITHM_MYERS | DIFF_FLAG_INTRALINE_OFF | DIFF_FLAG_WHITESPACE_ALL);
  });

  test("buildSplitRows pairs contiguous delete/insert runs cleanly", () => {
    const lines: DiffLine[] = [
      { op: "equal", oldLine: 1, newLine: 1, text: "a", byteStart: 0, byteLen: 1, highlights: [] },
      { op: "delete", oldLine: 2, text: "old1", byteStart: 2, byteLen: 4, highlights: [] },
      { op: "delete", oldLine: 3, text: "old2", byteStart: 7, byteLen: 4, highlights: [] },
      { op: "insert", newLine: 2, text: "new1", byteStart: 2, byteLen: 4, highlights: [] },
      { op: "equal", oldLine: 4, newLine: 3, text: "z", byteStart: 12, byteLen: 1, highlights: [] },
    ];

    const rows = buildSplitRows(lines);
    expect(rows).toHaveLength(4);
    expect(rows[0]?.left?.text).toBe("a");
    expect(rows[0]?.right?.text).toBe("a");
    expect(rows[1]?.left?.text).toBe("old1");
    expect(rows[1]?.right?.text).toBe("new1");
    expect(rows[2]?.left?.text).toBe("old2");
    expect(rows[2]?.right).toBeUndefined();
    expect(rows[3]?.left?.text).toBe("z");
    expect(rows[3]?.right?.text).toBe("z");
  });

  test("diffLines decodes zero-copy Uint32Array buffers", () => {
    const mock = createMockWasm();
    const bridge = new DiffWasmBridge(mock.exports);
    setDefaultDiffBridge(bridge);

    const oldText = `alpha
beta
gamma`;
    const newText = `alpha
BETA
gamma`;
    const result = diffLines(oldText, newText, {
      algorithm: "patience",
      detectMoves: true,
      contextLines: 2,
    });

    expect(mock.lastDiffFlags).toBe(DIFF_FLAG_ALGORITHM_PATIENCE | DIFF_FLAG_ENABLE_MOVES);
    expect(mock.lastDiffContext).toBe(2);
    expect(result.stats).toEqual({
      additions: 1,
      deletions: 1,
      unchanged: 2,
      hunkCount: 1,
    });
    expect(result.lines.map((l) => `${l.op}:${l.text}`)).toEqual([
      "equal:alpha",
      "delete:beta",
      "insert:BETA",
      "equal:gamma",
    ]);
    expect(result.lines[1]?.highlights).toEqual([{ start: 0, end: 4 }]);
    expect(result.hunks).toHaveLength(1);
    expect(result.moves).toEqual([{ oldStart: 1, newStart: 1, lineCount: 1 }]);
    expect(result.splitRows).toHaveLength(3);
    expect(result.splitRows[1]?.left?.text).toBe("beta");
    expect(result.splitRows[1]?.right?.text).toBe("BETA");

    const unified = diffUnified("old", "new", { bridge });
    expect(unified).toContain("-old");
    expect(unified).toContain("+new");

    // Equal lines with differing trailing whitespace preserve oldText on the left split side.
    const wsResult = diffLines("alpha   ", "alpha", {
      bridge,
      whitespace: "ignore-trailing",
    });
    expect(wsResult.lines[0]?.op).toBe("equal");
    expect(wsResult.lines[0]?.text).toBe("alpha");
    expect(wsResult.lines[0]?.oldText).toBe("alpha   ");
    expect(wsResult.splitRows[0]?.left?.text).toBe("alpha   ");
    expect(wsResult.splitRows[0]?.right?.text).toBe("alpha");

    // Empty old line vs whitespace-only new line under ignore-trailing still sets oldText: "".
    const emptyWs = diffLines("\n", "   \n", {
      bridge,
      whitespace: "ignore-trailing",
    });
    expect(emptyWs.lines[0]?.op).toBe("equal");
    expect(emptyWs.lines[0]?.text).toBe("   ");
    expect(emptyWs.lines[0]?.oldText).toBe("");
    expect(emptyWs.splitRows[0]?.left?.text).toBe("");
    expect(emptyWs.splitRows[0]?.right?.text).toBe("   ");

    setDefaultDiffBridge(undefined);
  });
});
