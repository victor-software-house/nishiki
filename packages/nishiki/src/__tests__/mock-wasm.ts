import type { FullWasmExports } from "@/wasm.ts";
import {
  ABI_VERSION,
  CUSTOM_ID_BASE,
  DIFF_LINE_FLAG_NEW_MISSING_NEWLINE,
  DIFF_LINE_FLAG_OLD_MISSING_NEWLINE,
  DIFF_LINE_STRIDE,
  DIFF_SPAN_STRIDE,
  DIFF_STATS_LEN,
  NOT_FOUND,
  STYLE_FLAG_BOLD,
  STYLE_FLAG_ITALIC,
  TOKEN_STRIDE,
} from "@/wasm.ts";

export interface MockWasmState {
  readonly memory: WebAssembly.Memory;
  readonly exports: FullWasmExports;
  lastDiffFlags: number;
  lastDiffContext: number;
  highlightTokensCalls: number;
  registeredThemes: Map<string, { readonly id: number; readonly json: string }>;
  registeredGrammars: Map<string, { readonly id: number; readonly json: string }>;
}

const INPUT_A_OFFSET = 1024;
const INPUT_B_OFFSET = 16_384;
const OUTPUT_OFFSET = 32_768;
const TOKENS_OFFSET = 49_152;
const LINE_OFFSETS_OFFSET = 57_344;
const DIFF_LINES_OFFSET = 61_440;
const DIFF_HUNKS_OFFSET = 65_536;
const DIFF_SPANS_OFFSET = 69_632;
const DIFF_MOVES_OFFSET = 73_728;
const DIFF_STATS_OFFSET = 77_824;

interface CollectedLine {
  readonly text: string;
  readonly start: number;
  readonly len: number;
}

function collectLines(
  text: string,
  encoder: TextEncoder,
  decoder: TextDecoder,
): Array<CollectedLine> {
  if (text.length === 0) {
    return [];
  }
  const bytes = encoder.encode(text);
  const result: Array<CollectedLine> = [];
  let start = 0;
  for (let i = 0; i < bytes.length; i += 1) {
    if (bytes[i] === 0x0a) {
      result.push({
        text: decoder.decode(bytes.subarray(start, i)),
        start,
        len: i - start,
      });
      start = i + 1;
    }
  }
  if (start < bytes.length) {
    result.push({
      text: decoder.decode(bytes.subarray(start)),
      start,
      len: bytes.length - start,
    });
  }
  return result;
}

/**
 * Creates a mock `WasmExports` backed by a real `WebAssembly.Memory` (2 pages = 128 KiB)
 * implementing all 24 C-ABI exports from `crates/nishiki-sdk-wasm/src/abi.rs`.
 */
export function createMockWasm(abiVersion = ABI_VERSION): MockWasmState {
  const memory = new WebAssembly.Memory({ initial: 2 });
  const decoder = new TextDecoder();
  const encoder = new TextEncoder();

  const builtinLangs = new Map<string, number>([
    ["rust", 0],
    ["typescript", 1],
    ["ts", 1],
    ["python", 2],
    ["javascript", 3],
    ["cue", 4],
    ["nushell", 100],
  ]);

  const builtinLangNames = new Map<number, string>([
    [0, "rust"],
    [1, "typescript"],
    [2, "python"],
    [3, "javascript"],
    [4, "cue"],
    [100, "nushell"],
  ]);

  const builtinThemes = new Map<
    string,
    { readonly id: number; readonly fg: number; readonly bg: number }
  >([
    ["tokyo-night", { id: 0, fg: 0xc0_ca_f5_ff, bg: 0x1a_1b_26_ff }],
    ["github-dark", { id: 1, fg: 0xe1_e4_e8_ff, bg: 0x24_29_2e_ff }],
    ["github-light", { id: 2, fg: 0x24_29_2e_ff, bg: 0xff_ff_ff_ff }],
  ]);

  const registeredThemes = new Map<string, { readonly id: number; readonly json: string }>();
  const registeredGrammars = new Map<string, { readonly id: number; readonly json: string }>();

  let lineCount = 0;
  let diffHunkCount = 0;
  let diffMoveCount = 0;

  const counters = {
    lastDiffFlags: 0,
    lastDiffContext: 0,
    highlightTokensCalls: 0,
  };

  const readInput = (offset: number, len: number): string =>
    decoder.decode(new Uint8Array(memory.buffer, offset, len));

  const writeOutput = (text: string): number => {
    const encoded = encoder.encode(text);
    new Uint8Array(memory.buffer, OUTPUT_OFFSET, encoded.length).set(encoded);
    return encoded.length;
  };

  const exports: FullWasmExports = {
    memory,
    nk_abi_version: () => abiVersion,
    nk_input_a_ptr: () => INPUT_A_OFFSET,
    nk_input_b_ptr: () => INPUT_B_OFFSET,
    nk_output_ptr: () => OUTPUT_OFFSET,
    nk_tokens_ptr: () => TOKENS_OFFSET,
    nk_line_offsets_ptr: () => LINE_OFFSETS_OFFSET,
    nk_line_count: () => lineCount,
    nk_diff_lines_ptr: () => DIFF_LINES_OFFSET,
    nk_diff_hunks_ptr: () => DIFF_HUNKS_OFFSET,
    nk_diff_hunk_count: () => diffHunkCount,
    nk_diff_spans_ptr: () => DIFF_SPANS_OFFSET,
    nk_diff_moves_ptr: () => DIFF_MOVES_OFFSET,
    nk_diff_move_count: () => diffMoveCount,
    nk_diff_stats_ptr: () => DIFF_STATS_OFFSET,

    nk_lang_id(len: number): number {
      const name = readInput(INPUT_A_OFFSET, len).toLowerCase();
      const custom = registeredGrammars.get(name);
      if (custom !== undefined) {
        return custom.id;
      }
      return builtinLangs.get(name) ?? NOT_FOUND;
    },

    nk_lang_name(langId: number): number {
      const builtin = builtinLangNames.get(langId >>> 0);
      if (builtin !== undefined) {
        return writeOutput(builtin);
      }
      for (const [name, entry] of registeredGrammars.entries()) {
        if (entry.id === langId >>> 0) {
          return writeOutput(name);
        }
      }
      return 0;
    },

    nk_theme_id(len: number): number {
      const name = readInput(INPUT_A_OFFSET, len).toLowerCase();
      const custom = registeredThemes.get(name);
      if (custom !== undefined) {
        return custom.id;
      }
      return builtinThemes.get(name)?.id ?? NOT_FOUND;
    },

    nk_theme_colors(themeId: number): bigint {
      for (const entry of builtinThemes.values()) {
        if (entry.id === themeId) {
          return (BigInt(entry.fg >>> 0) << 32n) | BigInt(entry.bg >>> 0);
        }
      }
      for (const entry of registeredThemes.values()) {
        if (entry.id === themeId) {
          return (BigInt(0xff_ff_ff_ff) << 32n) | BigInt(0x10_10_10_ff);
        }
      }
      return 0n;
    },

    nk_detect_lang(filenameLen: number, contentLen: number): number {
      const filename = filenameLen > 0 ? readInput(INPUT_A_OFFSET, filenameLen) : "";
      const content = readInput(INPUT_B_OFFSET, contentLen);
      if (filename.endsWith(".rs") || content.includes("fn main()")) {
        return 0;
      }
      if (filename.endsWith(".ts")) {
        return 1;
      }
      if (filename.endsWith(".py") || content.startsWith("#!/usr/bin/env python")) {
        return 2;
      }
      if (filename.endsWith(".cue")) {
        return 4;
      }
      if (filename.endsWith(".nu")) {
        return 100;
      }
      return NOT_FOUND;
    },

    nk_register_theme(nameLen: number, jsonLen: number): number {
      const name = readInput(INPUT_A_OFFSET, nameLen);
      const json = readInput(INPUT_B_OFFSET, jsonLen);
      if (name.length === 0 || !json.startsWith("{")) {
        return NOT_FOUND;
      }
      const id = (CUSTOM_ID_BASE + registeredThemes.size) >>> 0;
      registeredThemes.set(name.toLowerCase(), { id, json });
      return id;
    },

    nk_register_grammar(nameLen: number, jsonLen: number): number {
      const name = readInput(INPUT_A_OFFSET, nameLen);
      const json = readInput(INPUT_B_OFFSET, jsonLen);
      if (name.length === 0 || !json.startsWith("{")) {
        return NOT_FOUND;
      }
      const id = (CUSTOM_ID_BASE + registeredGrammars.size) >>> 0;
      registeredGrammars.set(name.toLowerCase(), { id, json });
      return id;
    },

    nk_highlight_tokens(langId: number, themeId: number, len: number): number {
      counters.highlightTokensCalls += 1;
      if (langId === NOT_FOUND || themeId === NOT_FOUND || len === 0) {
        lineCount = 0;
        return 0;
      }
      const bytes = new Uint8Array(memory.buffer, INPUT_A_OFFSET, len);
      const tokensBuf = new Uint32Array(memory.buffer, TOKENS_OFFSET, 1024);
      const offsetsBuf = new Uint32Array(memory.buffer, LINE_OFFSETS_OFFSET, 256);

      let tokCount = 0;
      let lines = 0;
      let lineStart = 0;

      while (lineStart < bytes.length) {
        offsetsBuf[lines] = lineStart;
        lines += 1;
        let lineEnd = lineStart;
        while (lineEnd < bytes.length && bytes[lineEnd] !== 0x0a) {
          lineEnd += 1;
        }

        // Split each line on spaces to produce deterministic test tokens.
        let cursor = lineStart;
        let wordIdx = 0;
        while (cursor < lineEnd) {
          let wordEnd = cursor;
          const isSpace = bytes[cursor] === 0x20;
          while (wordEnd < lineEnd && (bytes[wordEnd] === 0x20) === isSpace) {
            wordEnd += 1;
          }
          const firstColor =
            themeId === 1 ? 0xf9_75_83_ff : themeId === 2 ? 0xd7_3a_49_ff : 0xbb_9a_f7_ff;
          const otherColor =
            themeId === 1 ? 0x79_b8_ff_ff : themeId === 2 ? 0x00_5c_c5_ff : 0x7a_a2_f7_ff;
          const fgRgba = isSpace ? 0 : wordIdx === 0 ? firstColor : otherColor;
          const styleFlags = isSpace ? 0 : wordIdx === 0 ? STYLE_FLAG_BOLD : STYLE_FLAG_ITALIC;
          const bgRgba =
            !isSpace && wordIdx === 1
              ? themeId === 1
                ? 0x2b_31_37_ff
                : themeId === 2
                  ? 0xf1_f8_ff_ff
                  : 0x28_34_57_ff
              : 0;
          const base = tokCount * TOKEN_STRIDE;
          tokensBuf[base] = cursor;
          tokensBuf[base + 1] = wordEnd;
          tokensBuf[base + 2] = fgRgba;
          tokensBuf[base + 3] = styleFlags;
          tokensBuf[base + 4] = bgRgba;
          tokCount += 1;
          if (!isSpace) {
            wordIdx += 1;
          }
          cursor = wordEnd;
        }

        lineStart = lineEnd < bytes.length ? lineEnd + 1 : bytes.length;
      }

      lineCount = lines;
      return tokCount;
    },

    nk_highlight_html(langId: number, themeId: number, len: number): number {
      if (langId === NOT_FOUND || themeId === NOT_FOUND) {
        return 0;
      }
      const code = readInput(INPUT_A_OFFSET, len);
      const escaped = code.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
      return writeOutput(
        `<pre class="shiki"><code><span class="line">${escaped}</span></code></pre>`,
      );
    },

    nk_diff_lines(oldLen: number, newLen: number, flags: number, contextLines: number): number {
      counters.lastDiffFlags = flags >>> 0;
      counters.lastDiffContext = contextLines >>> 0;

      const oldText = readInput(INPUT_A_OFFSET, oldLen);
      const newText = readInput(INPUT_B_OFFSET, newLen);

      const oldLines = collectLines(oldText, encoder, decoder);
      const newLines = collectLines(newText, encoder, decoder);

      const linesBuf = new Uint32Array(memory.buffer, DIFF_LINES_OFFSET, 512);
      const hunksBuf = new Uint32Array(memory.buffer, DIFF_HUNKS_OFFSET, 128);
      const spansBuf = new Uint32Array(memory.buffer, DIFF_SPANS_OFFSET, 256);
      const movesBuf = new Uint32Array(memory.buffer, DIFF_MOVES_OFFSET, 64);
      const statsBuf = new Uint32Array(memory.buffer, DIFF_STATS_OFFSET, DIFF_STATS_LEN);

      let outLines = 0;
      let spanCountTotal = 0;
      let additions = 0;
      let deletions = 0;
      let unchanged = 0;

      const oldMissingEof = oldText.length > 0 && !oldText.endsWith("\n");
      const newMissingEof = newText.length > 0 && !newText.endsWith("\n");
      const ignoreTrailing = (flags & (1 << 4)) !== 0;
      const linesMatch = (a: string, b: string): boolean =>
        ignoreTrailing ? a.trimEnd() === b.trimEnd() : a === b;

      const maxLen = Math.max(oldLines.length, newLines.length);
      for (let i = 0; i < maxLen; i += 1) {
        const oldEntry = oldLines[i];
        const newEntry = newLines[i];
        const oldFlag =
          oldMissingEof && i + 1 === oldLines.length ? DIFF_LINE_FLAG_OLD_MISSING_NEWLINE : 0;
        const newFlag =
          newMissingEof && i + 1 === newLines.length ? DIFF_LINE_FLAG_NEW_MISSING_NEWLINE : 0;
        if (
          oldEntry !== undefined &&
          newEntry !== undefined &&
          linesMatch(oldEntry.text, newEntry.text)
        ) {
          const base = outLines * DIFF_LINE_STRIDE;
          linesBuf[base] = 0 | oldFlag | newFlag;
          linesBuf[base + 1] = i + 1;
          linesBuf[base + 2] = i + 1;
          linesBuf[base + 3] = newEntry.start;
          linesBuf[base + 4] = newEntry.len;
          linesBuf[base + 5] = spanCountTotal;
          linesBuf[base + 6] = 0;
          linesBuf[base + 7] = oldEntry.start;
          linesBuf[base + 8] = oldEntry.len;
          outLines += 1;
          unchanged += 1;
        } else {
          if (oldEntry !== undefined) {
            const base = outLines * DIFF_LINE_STRIDE;
            const hasSpan = newEntry !== undefined && oldEntry.len > 0;
            linesBuf[base] = 1 | oldFlag;
            linesBuf[base + 1] = i + 1;
            linesBuf[base + 2] = 0;
            linesBuf[base + 3] = oldEntry.start;
            linesBuf[base + 4] = oldEntry.len;
            linesBuf[base + 5] = spanCountTotal;
            linesBuf[base + 6] = hasSpan ? 1 : 0;
            linesBuf[base + 7] = 0;
            linesBuf[base + 8] = 0;
            if (hasSpan) {
              const sb = spanCountTotal * DIFF_SPAN_STRIDE;
              spansBuf[sb] = 0;
              spansBuf[sb + 1] = oldEntry.len;
              spanCountTotal += 1;
            }
            outLines += 1;
            deletions += 1;
          }
          if (newEntry !== undefined) {
            const base = outLines * DIFF_LINE_STRIDE;
            const hasSpan = oldEntry !== undefined && newEntry.len > 0;
            linesBuf[base] = 2 | newFlag;
            linesBuf[base + 1] = 0;
            linesBuf[base + 2] = i + 1;
            linesBuf[base + 3] = newEntry.start;
            linesBuf[base + 4] = newEntry.len;
            linesBuf[base + 5] = spanCountTotal;
            linesBuf[base + 6] = hasSpan ? 1 : 0;
            linesBuf[base + 7] = 0;
            linesBuf[base + 8] = 0;
            if (hasSpan) {
              const sb = spanCountTotal * DIFF_SPAN_STRIDE;
              spansBuf[sb] = 0;
              spansBuf[sb + 1] = newEntry.len;
              spanCountTotal += 1;
            }
            outLines += 1;
            additions += 1;
          }
        }
      }

      if (additions > 0 || deletions > 0) {
        diffHunkCount = 1;
        hunksBuf[0] = 1;
        hunksBuf[1] = oldLines.length;
        hunksBuf[2] = 1;
        hunksBuf[3] = newLines.length;
        hunksBuf[4] = 0;
        hunksBuf[5] = outLines;
      } else {
        diffHunkCount = 0;
      }

      // Emit a synthetic moved block when move detection flag (1 << 7) is enabled and lines >= 3.
      if ((flags & (1 << 7)) !== 0 && deletions >= 1 && additions >= 1) {
        diffMoveCount = 1;
        movesBuf[0] = 1;
        movesBuf[1] = 1;
        movesBuf[2] = 1;
      } else {
        diffMoveCount = 0;
      }

      statsBuf[0] = additions;
      statsBuf[1] = deletions;
      statsBuf[2] = unchanged;
      statsBuf[3] = diffHunkCount;

      return outLines;
    },

    nk_diff_lines_with_lang(
      oldLen: number,
      newLen: number,
      _langId: number,
      flags: number,
      contextLines: number,
    ): number {
      return exports.nk_diff_lines(oldLen, newLen, flags, contextLines);
    },

    nk_diff_unified(oldLen: number, newLen: number, flags: number, contextLines: number): number {
      counters.lastDiffFlags = flags >>> 0;
      counters.lastDiffContext = contextLines >>> 0;
      const oldText = readInput(INPUT_A_OFFSET, oldLen).trimEnd();
      const newText = readInput(INPUT_B_OFFSET, newLen).trimEnd();
      const out = `--- a
+++ b
@@ -1,1 +1,1 @@
-${oldText}
+${newText}
`;
      return writeOutput(out);
    },
  };

  return {
    memory,
    exports,
    get lastDiffFlags() {
      return counters.lastDiffFlags;
    },
    set lastDiffFlags(value: number) {
      counters.lastDiffFlags = value;
    },
    get lastDiffContext() {
      return counters.lastDiffContext;
    },
    set lastDiffContext(value: number) {
      counters.lastDiffContext = value;
    },
    get highlightTokensCalls() {
      return counters.highlightTokensCalls;
    },
    set highlightTokensCalls(value: number) {
      counters.highlightTokensCalls = value;
    },
    registeredThemes,
    registeredGrammars,
  };
}
