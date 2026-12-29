/**
 * `@victor-software-house/diffs`: fast line and intraline diff engine backed
 * by `nishiki-sdk-wasm`'s flat `u32` diff ABI (zero JSON).
 */

import { buildUtf8ToUtf16Map, byteOffsetToUtf16 } from "@victor-software-house/nishiki/wasm";
import {
  DIFF_HUNK_STRIDE,
  DIFF_LINE_STRIDE,
  DIFF_MOVE_STRIDE,
  DIFF_SPAN_STRIDE,
  DiffWasmBridge,
  type NishikiWasmBridge,
} from "./wasm.ts";

/** Bitmask for diff algorithm bits (`0..2`). */
export const DIFF_FLAG_ALGORITHM_MASK = 0b11;

/** Flag value selecting Patience diff. */
export const DIFF_FLAG_ALGORITHM_PATIENCE = 1;

/** Flag value selecting Myers diff. */
export const DIFF_FLAG_ALGORITHM_MYERS = 2;

/** Bitmask for intraline highlight bits (`2..4`). */
export const DIFF_FLAG_INTRALINE_MASK = 0b11 << 2;

/** Flag value selecting character-level intraline highlights. */
export const DIFF_FLAG_INTRALINE_CHAR = 1 << 2;

/** Flag value that disables intraline highlights. */
export const DIFF_FLAG_INTRALINE_OFF = 2 << 2;

/** Bitmask for whitespace handling bits (`4..6`). */
export const DIFF_FLAG_WHITESPACE_MASK = 0b11 << 4;

/** Flag value ignoring trailing whitespace. */
export const DIFF_FLAG_WHITESPACE_TRAILING = 1 << 4;

/** Flag value ignoring all whitespace. */
export const DIFF_FLAG_WHITESPACE_ALL = 2 << 4;

/** Flag bit disabling the indent-aware hunk slider (`1 << 6`). */
export const DIFF_FLAG_DISABLE_SLIDER = 1 << 6;

/** Flag bit enabling exact block-move detection (`min_lines = 3`, `1 << 7`). */
export const DIFF_FLAG_ENABLE_MOVES = 1 << 7;

/** Supported line diff algorithms. */
export type DiffAlgorithm = "histogram" | "patience" | "myers";

/** Supported intraline highlight granularities. */
export type IntralineMode = "word" | "char" | "off";

/** Supported whitespace comparison modes. */
export type WhitespaceMode = "exact" | "ignore-trailing" | "ignore-all";

/** Edit operation for a single diff line. */
export type EditOp = "equal" | "delete" | "insert";

/** Options accepted by `diffLines`, `diffUnified`, and `encodeDiffFlags`. */
export interface DiffOptions {
  readonly algorithm?: DiffAlgorithm;
  readonly intraline?: IntralineMode;
  readonly whitespace?: WhitespaceMode;
  readonly slider?: boolean;
  readonly detectMoves?: boolean;
  readonly contextLines?: number;
  readonly bridge?: NishikiWasmBridge | DiffWasmBridge;
}

/** Intraline changed byte span within a diff line. */
export interface IntralineSpan {
  readonly start: number;
  readonly end: number;
}

/** One decoded diff line. */
export interface DiffLine {
  readonly op: EditOp;
  readonly oldLine?: number;
  readonly newLine?: number;
  readonly text: string;
  readonly oldText?: string;
  readonly byteStart: number;
  readonly byteLen: number;
  readonly highlights: readonly IntralineSpan[];
}

/** One decoded diff hunk with its slice of lines. */
export interface DiffHunk {
  readonly oldStart: number;
  readonly oldCount: number;
  readonly newStart: number;
  readonly newCount: number;
  readonly lineStartIndex: number;
  readonly lineCount: number;
  readonly lines: readonly DiffLine[];
}

/** Summary line counts for a diff. */
export interface DiffStats {
  readonly additions: number;
  readonly deletions: number;
  readonly unchanged: number;
  readonly hunkCount: number;
}

/** Exact moved block detected between old and new documents. */
export interface MovedBlock {
  readonly oldStart: number;
  readonly newStart: number;
  readonly lineCount: number;
}

/** One side-by-side split diff row. */
export interface SplitRow {
  readonly left?: DiffLine;
  readonly right?: DiffLine;
}

/** Complete decoded diff result returned by `diffLines`. */
export interface DiffResult {
  readonly lines: readonly DiffLine[];
  readonly hunks: readonly DiffHunk[];
  readonly stats: DiffStats;
  readonly moves: readonly MovedBlock[];
  readonly splitRows: readonly SplitRow[];
}

let defaultDiffBridge: NishikiWasmBridge | DiffWasmBridge | undefined;

/** Sets or clears the default bridge used by `diffLines` and `diffUnified`. */
export function setDefaultDiffBridge(bridge: NishikiWasmBridge | DiffWasmBridge | undefined): void {
  defaultDiffBridge = bridge;
}

function resolveBridge(
  provided: NishikiWasmBridge | DiffWasmBridge | undefined,
): NishikiWasmBridge | DiffWasmBridge {
  const active = provided ?? defaultDiffBridge;
  if (active === undefined) {
    throw new Error(
      "No diff wasm bridge configured. Pass { bridge } or call setDefaultDiffBridge().",
    );
  }
  return active;
}

/**
 * Encodes `DiffOptions` into the exact `u32` bitfield expected by
 * `crates/nishiki-sdk-wasm/src/diff.rs`.
 */
export function encodeDiffFlags(options?: DiffOptions): number {
  let flags = 0;
  if (options === undefined) {
    return flags;
  }

  if (options.algorithm === "patience") {
    flags |= DIFF_FLAG_ALGORITHM_PATIENCE;
  } else if (options.algorithm === "myers") {
    flags |= DIFF_FLAG_ALGORITHM_MYERS;
  }

  if (options.intraline === "char") {
    flags |= DIFF_FLAG_INTRALINE_CHAR;
  } else if (options.intraline === "off") {
    flags |= DIFF_FLAG_INTRALINE_OFF;
  }

  if (options.whitespace === "ignore-trailing") {
    flags |= DIFF_FLAG_WHITESPACE_TRAILING;
  } else if (options.whitespace === "ignore-all") {
    flags |= DIFF_FLAG_WHITESPACE_ALL;
  }

  if (options.slider === false) {
    flags |= DIFF_FLAG_DISABLE_SLIDER;
  }

  if (options.detectMoves === true) {
    flags |= DIFF_FLAG_ENABLE_MOVES;
  }

  return flags >>> 0;
}

function decodeOp(code: number): EditOp {
  if (code === 0) {
    return "equal";
  }
  if (code === 1) {
    return "delete";
  }
  return "insert";
}

function sliceLineText(
  source: string,
  utf16Map: Uint32Array | undefined,
  byteStart: number,
  byteLen: number,
): string {
  if (byteLen === 0) {
    return "";
  }
  const start = byteOffsetToUtf16(byteStart, utf16Map, source.length);
  const end = byteOffsetToUtf16(byteStart + byteLen, utf16Map, source.length);
  return source.slice(start, end);
}

/**
 * Pairs contiguous delete and insert runs side-by-side into `SplitRow`s.
 */
export function buildSplitRows(lines: readonly DiffLine[]): SplitRow[] {
  const rows: SplitRow[] = [];
  let index = 0;

  while (index < lines.length) {
    const current = lines[index];
    if (current === undefined) {
      break;
    }

    if (current.op === "equal") {
      const left = current.oldText !== undefined ? { ...current, text: current.oldText } : current;
      rows.push({ left, right: current });
      index += 1;
      continue;
    }

    const deletes: DiffLine[] = [];
    const inserts: DiffLine[] = [];

    while (index < lines.length && lines[index]?.op === "delete") {
      const line = lines[index];
      if (line !== undefined) {
        deletes.push(line);
      }
      index += 1;
    }

    while (index < lines.length && lines[index]?.op === "insert") {
      const line = lines[index];
      if (line !== undefined) {
        inserts.push(line);
      }
      index += 1;
    }

    const pairCount = Math.max(deletes.length, inserts.length);
    for (let k = 0; k < pairCount; k += 1) {
      const left = deletes[k];
      const right = inserts[k];
      if (left !== undefined && right !== undefined) {
        rows.push({ left, right });
      } else if (left !== undefined) {
        rows.push({ left });
      } else if (right !== undefined) {
        rows.push({ right });
      }
    }
  }

  return rows;
}

/**
 * Computes a structured line diff between `oldText` and `newText` by decoding
 * zero-copy `Uint32Array` views from `nishiki-sdk-wasm`.
 */
export function diffLines(oldText: string, newText: string, options?: DiffOptions): DiffResult {
  const bridge = resolveBridge(options?.bridge);
  const flags = encodeDiffFlags(options);
  const contextLines = options?.contextLines ?? 3;
  const raw = bridge.diffLinesRaw(oldText, newText, flags, contextLines);

  const oldMap = buildUtf8ToUtf16Map(oldText);
  const newMap = buildUtf8ToUtf16Map(newText);

  const lines: DiffLine[] = [];
  for (let i = 0; i < raw.lineCount; i += 1) {
    const base = i * DIFF_LINE_STRIDE;
    const op = decodeOp(raw.lines[base] ?? 0);
    const oldLineRaw = raw.lines[base + 1] ?? 0;
    const newLineRaw = raw.lines[base + 2] ?? 0;
    const byteStart = raw.lines[base + 3] ?? 0;
    const byteLen = raw.lines[base + 4] ?? 0;
    const spanStartIdx = raw.lines[base + 5] ?? 0;
    const spanCount = raw.lines[base + 6] ?? 0;
    const oldByteStart = raw.lines[base + 7] ?? 0;
    const oldByteLen = raw.lines[base + 8] ?? 0;

    const highlights: IntralineSpan[] = [];
    for (let s = 0; s < spanCount; s += 1) {
      const spanBase = (spanStartIdx + s) * DIFF_SPAN_STRIDE;
      highlights.push({
        start: raw.spans[spanBase] ?? 0,
        end: raw.spans[spanBase + 1] ?? 0,
      });
    }

    const text =
      op === "delete"
        ? sliceLineText(oldText, oldMap, byteStart, byteLen)
        : sliceLineText(newText, newMap, byteStart, byteLen);

    let rawOldText: string | undefined;
    if (op === "equal" && oldByteLen > 0) {
      const candidate = sliceLineText(oldText, oldMap, oldByteStart, oldByteLen);
      if (candidate !== text) {
        rawOldText = candidate;
      }
    }

    const line: DiffLine = {
      op,
      ...(oldLineRaw > 0 ? { oldLine: oldLineRaw } : {}),
      ...(newLineRaw > 0 ? { newLine: newLineRaw } : {}),
      text,
      ...(rawOldText !== undefined ? { oldText: rawOldText } : {}),
      byteStart,
      byteLen,
      highlights,
    };
    lines.push(line);
  }

  const hunkCount = Math.floor(raw.hunks.length / DIFF_HUNK_STRIDE);
  const hunks: DiffHunk[] = [];
  for (let h = 0; h < hunkCount; h += 1) {
    const base = h * DIFF_HUNK_STRIDE;
    const oldStart = raw.hunks[base] ?? 0;
    const oldCount = raw.hunks[base + 1] ?? 0;
    const newStart = raw.hunks[base + 2] ?? 0;
    const newCount = raw.hunks[base + 3] ?? 0;
    const lineStartIndex = raw.hunks[base + 4] ?? 0;
    const lineCount = raw.hunks[base + 5] ?? 0;
    hunks.push({
      oldStart,
      oldCount,
      newStart,
      newCount,
      lineStartIndex,
      lineCount,
      lines: lines.slice(lineStartIndex, lineStartIndex + lineCount),
    });
  }

  const moveCount = Math.floor(raw.moves.length / DIFF_MOVE_STRIDE);
  const moves: MovedBlock[] = [];
  for (let m = 0; m < moveCount; m += 1) {
    const base = m * DIFF_MOVE_STRIDE;
    moves.push({
      oldStart: raw.moves[base] ?? 0,
      newStart: raw.moves[base + 1] ?? 0,
      lineCount: raw.moves[base + 2] ?? 0,
    });
  }

  const stats: DiffStats = {
    additions: raw.stats[0] ?? 0,
    deletions: raw.stats[1] ?? 0,
    unchanged: raw.stats[2] ?? 0,
    hunkCount: raw.stats[3] ?? hunkCount,
  };

  return {
    lines,
    hunks,
    stats,
    moves,
    splitRows: buildSplitRows(lines),
  };
}

/**
 * Computes a unified diff string between `oldText` and `newText` via
 * `nishiki-sdk-wasm`.
 */
export function diffUnified(oldText: string, newText: string, options?: DiffOptions): string {
  const bridge = resolveBridge(options?.bridge);
  const flags = encodeDiffFlags(options);
  const contextLines = options?.contextLines ?? 3;
  return bridge.diffUnified(oldText, newText, flags, contextLines);
}
