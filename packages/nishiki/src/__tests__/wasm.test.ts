import { describe, expect, test } from "bun:test";
import {
  ABI_VERSION,
  buildUtf8ToUtf16Map,
  byteOffsetToUtf16,
  CUSTOM_ID_BASE,
  DIFF_LINE_FLAG_NEW_MISSING_NEWLINE,
  DIFF_LINE_FLAG_OLD_MISSING_NEWLINE,
  DIFF_LINE_OP_MASK,
  DIFF_LINE_STRIDE,
  NishikiWasmBridge,
  rgbaToCssHex,
  STYLE_FLAG_BOLD,
  STYLE_FLAG_ITALIC,
  TOKEN_STRIDE,
} from "@/wasm.ts";
import { createMockWasm } from "./mock-wasm.ts";

describe("NishikiWasmBridge", () => {
  test("rejects mismatched ABI version", () => {
    expect(ABI_VERSION).toBe(4);
    const mock = createMockWasm(ABI_VERSION + 1);
    expect(() => new NishikiWasmBridge(mock.exports)).toThrow(/ABI version/);
  });

  test("encodes UTF-8 directly into linear memory with TextEncoder.encodeInto", () => {
    const mock = createMockWasm();
    const bridge = new NishikiWasmBridge(mock.exports);

    const lenA = bridge.writeInputA("let x = '🦀';");
    const lenB = bridge.writeInputB("const y = 42;");

    expect(lenA).toBe(new TextEncoder().encode("let x = '🦀';").length);
    expect(lenB).toBe("const y = 42;".length);
  });

  test("returns zero-copy Uint32Array views over linear memory", () => {
    const mock = createMockWasm();
    const bridge = new NishikiWasmBridge(mock.exports);

    const langId = bridge.langId("rust");
    const themeId = bridge.themeId("tokyo-night");
    expect(langId).toBe(0);
    expect(themeId).toBe(0);

    const raw = bridge.highlightTokensRaw(langId ?? 0, themeId ?? 0, "fn main");
    expect(raw.tokenCount).toBe(3);
    expect(raw.lineCount).toBe(1);
    expect(raw.tokens.buffer).toBe(mock.memory.buffer);
    expect(raw.lineOffsets.buffer).toBe(mock.memory.buffer);
    expect(TOKEN_STRIDE).toBe(5);
    expect(DIFF_LINE_STRIDE).toBe(9);
    expect(raw.tokens.length).toBe(3 * TOKEN_STRIDE);
    expect(raw.tokens[0]).toBe(0);
    expect(raw.tokens[1]).toBe(2);
    expect(raw.tokens[2]).toBe(0xbb_9a_f7_ff);
    expect(raw.tokens[3]).toBe(STYLE_FLAG_BOLD);
    expect(raw.tokens[4]).toBe(0);
    expect(raw.tokens[2 * TOKEN_STRIDE + 3]).toBe(STYLE_FLAG_ITALIC);
    expect(raw.tokens[2 * TOKEN_STRIDE + 4]).toBe(0x28_34_57_ff);
  });

  test("unpacks theme colors from 64-bit bigint", () => {
    const mock = createMockWasm();
    const bridge = new NishikiWasmBridge(mock.exports);

    const colors = bridge.themeColors(0);
    expect(colors).toEqual({
      fg: "#c0caf5",
      bg: "#1a1b26",
      fgRgba: 0xc0_ca_f5_ff,
      bgRgba: 0x1a_1b_26_ff,
    });
    expect(bridge.themeColors(999)).toBeUndefined();
  });

  test("registers custom themes and grammars", () => {
    const mock = createMockWasm();
    const bridge = new NishikiWasmBridge(mock.exports);

    const themeId = bridge.registerTheme("vsh-custom", '{"name":"vsh-custom"}');
    expect(themeId).toBe(CUSTOM_ID_BASE);
    expect(bridge.themeId("vsh-custom")).toBe(CUSTOM_ID_BASE);

    const langId = bridge.registerGrammar("vsh-lang", '{"scopeName":"source.vsh"}');
    expect(langId).toBe(CUSTOM_ID_BASE);
    expect(bridge.langId("vsh-lang")).toBe(CUSTOM_ID_BASE);
    expect(bridge.langName(langId)).toBe("vsh-lang");
    expect(bridge.langName(999_999)).toBeUndefined();
  });

  test("formats rgba hex and maps multibyte UTF-8 offsets to UTF-16", () => {
    expect(rgbaToCssHex(0x7a_a2_f7_ff)).toBe("#7aa2f7");
    expect(rgbaToCssHex(0x7a_a2_f7_80)).toBe("#7aa2f780");

    expect(buildUtf8ToUtf16Map("ascii")).toBeUndefined();
    const text = "a🦀b";
    const map = buildUtf8ToUtf16Map(text);
    expect(map).toBeDefined();
    expect(byteOffsetToUtf16(0, map, text.length)).toBe(0);
    expect(byteOffsetToUtf16(1, map, text.length)).toBe(1);
    expect(byteOffsetToUtf16(5, map, text.length)).toBe(3);
    expect(byteOffsetToUtf16(6, map, text.length)).toBe(4);
  });

  test("guards missing highlight or diff exports cleanly", () => {
    const full = createMockWasm().exports;
    const diffOnly = {
      memory: full.memory,
      nk_abi_version: full.nk_abi_version,
      nk_input_a_ptr: full.nk_input_a_ptr,
      nk_input_b_ptr: full.nk_input_b_ptr,
      nk_output_ptr: full.nk_output_ptr,
      nk_diff_lines_ptr: full.nk_diff_lines_ptr,
      nk_diff_hunks_ptr: full.nk_diff_hunks_ptr,
      nk_diff_hunk_count: full.nk_diff_hunk_count,
      nk_diff_spans_ptr: full.nk_diff_spans_ptr,
      nk_diff_moves_ptr: full.nk_diff_moves_ptr,
      nk_diff_move_count: full.nk_diff_move_count,
      nk_diff_stats_ptr: full.nk_diff_stats_ptr,
      nk_diff_lines: full.nk_diff_lines,
      nk_diff_unified: full.nk_diff_unified,
    };
    const bridge = new NishikiWasmBridge(diffOnly);
    expect(bridge.hasDiff()).toBe(true);
    expect(bridge.hasDiffWithLang()).toBe(false);
    expect(bridge.hasHighlight()).toBe(false);
    expect(() => bridge.langId("rust")).toThrow(
      "Loaded nishiki-sdk-wasm binary does not include highlight exports",
    );
    expect(() => bridge.diffLinesWithLangRaw("a", "b", 0, 0, 3)).toThrow(
      "Loaded nishiki-sdk-wasm binary does not include syntax-token-aware diff exports",
    );
  });

  test("packs per-side EOF missing newline flags and supports diffLinesWithLangRaw", () => {
    const mock = createMockWasm();
    const bridge = new NishikiWasmBridge(mock.exports);
    expect(bridge.hasDiffWithLang()).toBe(true);

    const raw = bridge.diffLinesWithLangRaw("alpha", "alpha\n", 0, 0, 3);
    expect(raw.lineCount).toBe(1);
    const word0 = raw.lines[0] ?? 0;
    expect(word0 & DIFF_LINE_OP_MASK).toBe(0);
    expect(word0 & DIFF_LINE_FLAG_OLD_MISSING_NEWLINE).not.toBe(0);
    expect(word0 & DIFF_LINE_FLAG_NEW_MISSING_NEWLINE).toBe(0);
  });
});
