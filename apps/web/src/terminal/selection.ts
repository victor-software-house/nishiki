import { GhosttyCellWide } from "@victor-software-house/ghostty-wasm/abi";

/** A cell boundary on a scrollback line: `col` 0 is the left edge, `col` cols the right edge. */
export interface GridEdge {
  readonly line: number;
  readonly col: number;
}

/** A pointer position: its nearest cell boundary, and the cell under it. */
export interface GridPoint extends GridEdge {
  readonly cell: number;
}

/** The glyphs of one scrollback line, and whether it wraps onto the next. */
export interface GlyphRow {
  readonly cells: ReadonlyArray<string>;
  readonly wrapped: boolean;
}

/** What a drag selects: cells, whole words or whole lines, as one, two or three clicks start it. */
export type SelectUnit = "cell" | "word" | "line";

export interface GridSelection {
  readonly anchor: GridPoint;
  readonly head: GridPoint;
  readonly unit: SelectUnit;
}

/** The selected span, from `start` up to `end`, both boundaries. */
export interface GridSpan {
  readonly start: GridEdge;
  readonly end: GridEdge;
}

/** Characters that end a word on double click, matching Ghostty's `selection-word-chars`. */
export const WORD_BREAKS: ReadonlySet<string> = new Set([
  " ",
  "\t",
  "'",
  '"',
  "│",
  "`",
  "|",
  ":",
  ";",
  ",",
  "(",
  ")",
  "[",
  "]",
  "{",
  "}",
  "<",
  ">",
  "$",
]);

export const SELECTION_FILL = "rgb(120 160 225 / 0.34)";
/** Maximum gap between clicks that still count as a double or triple click. */
export const MULTI_CLICK_MS = 400;
export const MULTI_CLICK_PX = 4;

/** Whether the cell at `col` belongs to a word; a wide glyph's spacer goes with its glyph. */
export function wordCell(cells: ReadonlyArray<string>, col: number): boolean {
  const glyph = cells[col] ?? " ";
  return glyph === "" ? col > 0 && wordCell(cells, col - 1) : !WORD_BREAKS.has(glyph);
}

/** Whether a raw cell's high word marks a wide-character spacer cell. */
export function spacer(hi32: number): boolean {
  const wide = (hi32 >>> 10) & 0x3;
  return wide === GhosttyCellWide.SPACER_TAIL || wide === GhosttyCellWide.SPACER_HEAD;
}

export function pointIndex(point: GridEdge, cols: number): number {
  return point.line * (cols + 1) + point.col;
}

/** Computes the normalized span for a selection, growing word and line units to their edges. */
export function computeSelectionSpan(
  sel: GridSelection,
  cols: number,
  readRow: (line: number) => ReadonlyArray<string>,
): GridSpan {
  const anchorIndex = pointIndex(sel.anchor, cols);
  const headIndex = pointIndex(sel.head, cols);
  const forward =
    anchorIndex < headIndex || (anchorIndex === headIndex && sel.anchor.cell <= sel.head.cell);
  const first = forward ? sel.anchor : sel.head;
  const last = forward ? sel.head : sel.anchor;
  if (sel.unit === "line") {
    return { start: { line: first.line, col: 0 }, end: { line: last.line, col: cols } };
  }
  if (sel.unit === "cell") {
    return { start: first, end: last };
  }
  const firstCells = readRow(first.line);
  const lastCells = last.line === first.line ? firstCells : readRow(last.line);
  let startCol = first.cell;
  if (wordCell(firstCells, startCol)) {
    while (startCol > 0 && wordCell(firstCells, startCol - 1)) {
      startCol -= 1;
    }
  }
  let endCol = (last.line === first.line ? Math.max(last.cell, startCol) : last.cell) + 1;
  if (wordCell(lastCells, endCol - 1)) {
    while (endCol < cols && wordCell(lastCells, endCol)) {
      endCol += 1;
    }
  }
  return { start: { line: first.line, col: startCol }, end: { line: last.line, col: endCol } };
}

/**
 * Formats selected scrollback rows into clipboard text.
 * Trailing spaces drop on hard-broken lines; soft-wrapped lines join without a line break.
 */
export function formatSelectedText(
  span: GridSpan,
  cols: number,
  lines: ReadonlyArray<GlyphRow>,
): string {
  let text = "";
  for (const [i, { cells, wrapped }] of lines.entries()) {
    const line = span.start.line + i;
    const from = line === span.start.line ? span.start.col : 0;
    const to = line === span.end.line ? span.end.col : cols;
    const chunk = cells.slice(from, to).join("");
    if (line < span.end.line && wrapped) {
      text += chunk;
    } else {
      text += chunk.trimEnd();
    }
    if (line < span.end.line && !wrapped) {
      text += "\n";
    }
  }
  return text;
}
