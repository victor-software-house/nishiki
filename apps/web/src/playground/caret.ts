import { pointAt } from "@/playground/highlight-api";
import type { TextPoint, TokenSpan } from "@/playground/highlight-api";
import type { TokenInfo } from "@/wasm/nishiki-wasm";

interface LegacyCaretRange {
  readonly startContainer: Node;
  readonly startOffset: number;
}

interface CaretPointDocument {
  readonly caretPositionFromPoint?: (
    x: number,
    y: number,
  ) => {
    readonly offsetNode: Node;
    readonly offset: number;
  } | null;
  readonly caretRangeFromPoint?: (x: number, y: number) => LegacyCaretRange | null;
}

/** A line and a UTF-16 column in it. */
export interface LineCol {
  readonly lineIdx: number;
  readonly utf16Col: number;
}

/** A selection as character offsets into the text of the editor. */
export interface TextSelection {
  readonly start: number;
  readonly end: number;
}

/** The text node and offset under a point on the screen. */
export function caretAtPoint(clientX: number, clientY: number): TextPoint | null {
  const caretDoc: CaretPointDocument = document;
  if (typeof caretDoc.caretPositionFromPoint === "function") {
    const pos = caretDoc.caretPositionFromPoint(clientX, clientY);
    return pos ? { node: pos.offsetNode, offset: pos.offset } : null;
  }
  if (typeof caretDoc.caretRangeFromPoint === "function") {
    const range = caretDoc.caretRangeFromPoint(clientX, clientY);
    return range ? { node: range.startContainer, offset: range.startOffset } : null;
  }
  return null;
}

/** The character offset of a DOM point into the text of `root`. */
export function textOffsetOf(root: HTMLElement, node: Node, offset: number): number {
  const range = document.createRange();
  range.selectNodeContents(root);
  range.setEnd(node, offset);
  return range.toString().length;
}

/** Computes the zero-based line and UTF-16 column for a character offset into `text`. */
export function lineColAt(text: string, offset: number): LineCol {
  const before = text.slice(0, Math.max(0, Math.min(text.length, offset)));
  let lineIdx = 0;
  for (let at = before.indexOf("\n"); at >= 0; at = before.indexOf("\n", at + 1)) {
    lineIdx += 1;
  }
  return { lineIdx, utf16Col: before.length - (before.lastIndexOf("\n") + 1) };
}

/** The character range of a picked token, for the highlight marks. */
export function tokenSpanOf(
  picked: { readonly lineIdx: number; readonly token: TokenInfo } | null,
): TokenSpan | null {
  return picked
    ? {
        lineIdx: picked.lineIdx,
        startUtf16: picked.token.startUtf16,
        endUtf16: picked.token.endUtf16,
      }
    : null;
}

export function readSelection(root: HTMLElement): TextSelection | null {
  const selection = document.getSelection();
  const range = selection && selection.rangeCount > 0 ? selection.getRangeAt(0) : null;
  if (!range || !root.contains(range.startContainer) || !root.contains(range.endContainer)) {
    return null;
  }
  return {
    start: textOffsetOf(root, range.startContainer, range.startOffset),
    end: textOffsetOf(root, range.endContainer, range.endOffset),
  };
}

export function writeSelection(root: HTMLElement, selection: TextSelection): void {
  const start = pointAt(root, selection.start);
  const end = pointAt(root, selection.end);
  document.getSelection()?.setBaseAndExtent(start.node, start.offset, end.node, end.offset);
}

/** The rows a wrapped line takes, from the line boxes its text draws. */
export function wrappedRows(range: Range): number {
  const tops = new Set<number>();
  for (const rect of range.getClientRects()) {
    if (rect.width > 0) {
      tops.add(Math.round(rect.top));
    }
  }
  return Math.max(1, tops.size);
}
