/**
 * Fast DOM and CSS Custom Highlight API diff renderer for
 * `@victor-software-house/diffs/dom`.
 */

import type { NishikiHighlighter } from "@victor-software-house/nishiki";
import {
  buildHighlightStylesheet,
  clearHighlights,
  highlightGroupName,
  type HighlightStyleSpec,
  isCssHighlightApiSupported,
} from "@victor-software-house/nishiki/highlight";
import {
  buildUtf8ToUtf16Map,
  byteOffsetToUtf16,
  TOKEN_STRIDE,
} from "@victor-software-house/nishiki/wasm";
import type { DiffHunk, DiffLine, DiffResult, MovedBlock, SplitRow } from "./index.ts";

/** Supported diff layout modes. */
export type DiffViewMode = "unified" | "split";

/** Inclusive-start, exclusive-end virtualized row window. */
export interface VisibleRange {
  readonly startRow: number;
  readonly endRow: number;
}

/** Options for `renderDiffToHtml`. */
export interface RenderDiffOptions {
  readonly mode?: DiffViewMode;
  readonly showLineNumbers?: boolean;
  readonly showHunkHeaders?: boolean;
  readonly showMoveBadges?: boolean;
  readonly visibleRange?: VisibleRange;
  readonly classPrefix?: string;
}

/** Options for `mountDiff`. */
export interface MountDiffOptions extends RenderDiffOptions {
  readonly lang?: string;
  readonly theme?: string;
  readonly highlighter?: NishikiHighlighter;
  readonly highlightPrefix?: string;
  readonly styleElementId?: string;
  readonly document?: Document;
}

/** Handle returned by `mountDiff` for virtualized updates and cleanup. */
export interface MountedDiffHandle {
  readonly rowCount: number;
  readonly highlightMode: "css-highlight" | "none";
  updateVisibleRange(range: VisibleRange | undefined): void;
  destroy(): void;
}

interface HighlightLike {
  add(range: unknown): unknown;
}

interface HighlightRegistryLike {
  set(name: string, value: unknown): unknown;
}

type HighlightConstructorLike = new () => HighlightLike;
type StaticRangeConstructorLike = new (init: {
  startContainer: Node;
  startOffset: number;
  endContainer: Node;
  endOffset: number;
}) => unknown;

interface LineStyleToken {
  readonly startUtf16: number;
  readonly endUtf16: number;
  readonly fgRgba: number;
  readonly bgRgba: number;
  readonly styleFlags: number;
}

interface TextSlice {
  readonly node: Node;
  readonly start: number;
  readonly end: number;
}

const DEFAULT_CLASS_PREFIX = "nk-diff";
const DEFAULT_HIGHLIGHT_PREFIX = "nk-diff";
const DEFAULT_STYLE_ID = "nishiki-diff-highlight-styles";

let nextMountId = 0;

function escapeHtml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function renderLineTextWithMarks(line: DiffLine, prefix: string): string {
  if (line.highlights.length === 0 || line.text.length === 0) {
    return escapeHtml(line.text);
  }
  const map = buildUtf8ToUtf16Map(line.text);
  let cursor = 0;
  let out = "";

  for (const span of line.highlights) {
    const start = byteOffsetToUtf16(span.start, map, line.text.length);
    const end = byteOffsetToUtf16(span.end, map, line.text.length);
    if (end <= start || start < cursor) {
      continue;
    }
    if (start > cursor) {
      out += escapeHtml(line.text.slice(cursor, start));
    }
    out += `<mark class="${prefix}-mark">${escapeHtml(line.text.slice(start, end))}</mark>`;
    cursor = end;
  }

  if (cursor < line.text.length) {
    out += escapeHtml(line.text.slice(cursor));
  }
  return out;
}

function formatHunkHeader(hunk: DiffHunk): string {
  return `@@ -${hunk.oldStart},${hunk.oldCount} +${hunk.newStart},${hunk.newCount} @@`;
}

function moveBadgeForLine(
  line: DiffLine | undefined,
  moves: readonly MovedBlock[],
): { readonly kind: "from" | "to"; readonly label: string } | undefined {
  if (line === undefined || moves.length === 0) {
    return undefined;
  }
  for (const moved of moves) {
    if (
      line.op === "delete" &&
      line.oldLine !== undefined &&
      line.oldLine >= moved.oldStart &&
      line.oldLine < moved.oldStart + moved.lineCount
    ) {
      return { kind: "from", label: `moved to L${moved.newStart}` };
    }
    if (
      line.op === "insert" &&
      line.newLine !== undefined &&
      line.newLine >= moved.newStart &&
      line.newLine < moved.newStart + moved.lineCount
    ) {
      return { kind: "to", label: `moved from L${moved.oldStart}` };
    }
  }
  return undefined;
}

function clampVisibleRange(
  total: number,
  range: VisibleRange | undefined,
): { readonly start: number; readonly end: number } {
  if (range === undefined) {
    return { start: 0, end: total };
  }
  const start = Math.max(0, Math.min(total, Math.floor(range.startRow)));
  const end = Math.max(start, Math.min(total, Math.floor(range.endRow)));
  return { start, end };
}

function opMarker(op: DiffLine["op"]): string {
  if (op === "delete") {
    return "-";
  }
  if (op === "insert") {
    return "+";
  }
  return " ";
}

function renderUnifiedRows(result: DiffResult, options: RenderDiffOptions): string {
  const prefix = options.classPrefix ?? DEFAULT_CLASS_PREFIX;
  const showLineNumbers = options.showLineNumbers ?? true;
  const showHunkHeaders = options.showHunkHeaders ?? true;
  const showMoveBadges = options.showMoveBadges ?? true;

  const hunkByLineIndex = new Map<number, DiffHunk>();
  if (showHunkHeaders) {
    for (const hunk of result.hunks) {
      hunkByLineIndex.set(hunk.lineStartIndex, hunk);
    }
  }

  const { start, end } = clampVisibleRange(result.lines.length, options.visibleRange);
  const rows: string[] = [];

  for (let i = start; i < end; i += 1) {
    const hunk = hunkByLineIndex.get(i);
    if (hunk !== undefined) {
      const colSpan = showLineNumbers ? 4 : 2;
      const header = escapeHtml(formatHunkHeader(hunk));
      rows.push(`<tr class="${prefix}-hunk"><td colspan="${colSpan}">${header}</td></tr>`);
    }

    const line = result.lines[i];
    if (line === undefined) {
      continue;
    }

    const moved = showMoveBadges ? moveBadgeForLine(line, result.moves) : undefined;
    const movedAttr = moved !== undefined ? ` data-moved="${moved.kind}"` : "";
    const badgeHtml =
      moved !== undefined
        ? `<span class="${prefix}-move" data-diff-move-badge="1">${escapeHtml(moved.label)}</span>`
        : "";

    const lineNums = showLineNumbers
      ? `<td class="${prefix}-ln">${line.oldLine ?? ""}</td>` +
        `<td class="${prefix}-ln">${line.newLine ?? ""}</td>`
      : "";
    const content = renderLineTextWithMarks(line, prefix);
    const side = line.op === "delete" ? "old" : "new";
    const sideLine = line.op === "delete" ? (line.oldLine ?? 0) : (line.newLine ?? 0);

    rows.push(
      `<tr class="${prefix}-row ${prefix}-${line.op}" data-row-index="${i}"${movedAttr}>` +
        `${lineNums}` +
        `<td class="${prefix}-sign">${opMarker(line.op)}</td>` +
        `<td class="${prefix}-code" data-diff-code="1" data-diff-side="${side}"` +
        ` data-diff-line="${sideLine}">${content}${badgeHtml}</td>` +
        `</tr>`,
    );
  }

  return `<table class="${prefix} ${prefix}-unified"><tbody>${rows.join("")}</tbody></table>`;
}

function renderSplitSide(
  line: DiffLine | undefined,
  side: "left" | "right",
  moves: readonly MovedBlock[],
  showLineNumbers: boolean,
  showMoveBadges: boolean,
  prefix: string,
): string {
  if (line === undefined) {
    const emptyNum = showLineNumbers ? `<td class="${prefix}-ln ${prefix}-empty"></td>` : "";
    return `${emptyNum}<td class="${prefix}-code ${prefix}-empty"></td>`;
  }

  const lineNum = side === "left" ? (line.oldLine ?? "") : (line.newLine ?? "");
  const numCell = showLineNumbers ? `<td class="${prefix}-ln">${lineNum}</td>` : "";
  const moved = showMoveBadges ? moveBadgeForLine(line, moves) : undefined;
  const movedAttr = moved !== undefined ? ` data-moved="${moved.kind}"` : "";
  const badgeHtml =
    moved !== undefined
      ? `<span class="${prefix}-move" data-diff-move-badge="1">${escapeHtml(moved.label)}</span>`
      : "";
  const content = renderLineTextWithMarks(line, prefix);
  const docSide = side === "left" ? "old" : "new";
  const docLine = side === "left" ? (line.oldLine ?? 0) : (line.newLine ?? 0);

  return (
    `${numCell}` +
    `<td class="${prefix}-code ${prefix}-${line.op}" data-diff-code="1"` +
    ` data-diff-side="${docSide}" data-diff-line="${docLine}"${movedAttr}>` +
    `${content}${badgeHtml}` +
    `</td>`
  );
}

function renderSplitRows(result: DiffResult, options: RenderDiffOptions): string {
  const prefix = options.classPrefix ?? DEFAULT_CLASS_PREFIX;
  const showLineNumbers = options.showLineNumbers ?? true;
  const showHunkHeaders = options.showHunkHeaders ?? true;
  const showMoveBadges = options.showMoveBadges ?? true;

  const hunkByLineIndex = new Map<number, DiffHunk>();
  const lineIndexByRef = new Map<DiffLine, number>();
  if (showHunkHeaders) {
    for (let idx = 0; idx < result.lines.length; idx += 1) {
      const line = result.lines[idx];
      if (line !== undefined) {
        lineIndexByRef.set(line, idx);
      }
    }
    for (const hunk of result.hunks) {
      hunkByLineIndex.set(hunk.lineStartIndex, hunk);
    }
  }

  const { start, end } = clampVisibleRange(result.splitRows.length, options.visibleRange);
  const rows: string[] = [];
  const emittedHunks = new Set<DiffHunk>();

  for (let i = start; i < end; i += 1) {
    const row: SplitRow | undefined = result.splitRows[i];
    if (row === undefined) {
      continue;
    }

    if (showHunkHeaders) {
      const leftIdx = row.left !== undefined ? lineIndexByRef.get(row.left) : undefined;
      const rightIdx = row.right !== undefined ? lineIndexByRef.get(row.right) : undefined;
      const hunk =
        (leftIdx !== undefined ? hunkByLineIndex.get(leftIdx) : undefined) ??
        (rightIdx !== undefined ? hunkByLineIndex.get(rightIdx) : undefined);
      if (hunk !== undefined && !emittedHunks.has(hunk)) {
        emittedHunks.add(hunk);
        const colSpan = showLineNumbers ? 4 : 2;
        const header = escapeHtml(formatHunkHeader(hunk));
        rows.push(`<tr class="${prefix}-hunk"><td colspan="${colSpan}">${header}</td></tr>`);
      }
    }

    const leftHtml = renderSplitSide(
      row.left,
      "left",
      result.moves,
      showLineNumbers,
      showMoveBadges,
      prefix,
    );
    const rightHtml = renderSplitSide(
      row.right,
      "right",
      result.moves,
      showLineNumbers,
      showMoveBadges,
      prefix,
    );

    rows.push(`<tr class="${prefix}-row" data-row-index="${i}">${leftHtml}${rightHtml}</tr>`);
  }

  return `<table class="${prefix} ${prefix}-split"><tbody>${rows.join("")}</tbody></table>`;
}

/**
 * Renders a `DiffResult` into unified or split diff HTML with line numbers,
 * hunk headers, intraline `<mark>` spans, and moved-block indicators.
 */
export function renderDiffToHtml(result: DiffResult, options: RenderDiffOptions = {}): string {
  const mode = options.mode ?? "unified";
  return mode === "split" ? renderSplitRows(result, options) : renderUnifiedRows(result, options);
}

function tokenizeDocumentByLine(
  highlighter: NishikiHighlighter,
  langId: number,
  themeId: number,
  lines: readonly { readonly lineNum: number; readonly text: string }[],
): Map<number, LineStyleToken[]> {
  const byLine = new Map<number, LineStyleToken[]>();
  if (lines.length === 0) {
    return byLine;
  }

  const docText = lines.map((entry) => entry.text).join("\n");
  const bridge = highlighter.getBridge();
  const raw = bridge.highlightTokensRaw(langId, themeId, docText);
  const utf16Map = buildUtf8ToUtf16Map(docText);

  let lineIdx = 0;
  for (let t = 0; t < raw.tokenCount; t += 1) {
    const base = t * TOKEN_STRIDE;
    const byteStart = raw.tokens[base] ?? 0;
    const byteEnd = raw.tokens[base + 1] ?? byteStart;
    const fgRgba = (raw.tokens[base + 2] ?? 0) >>> 0;
    const styleFlags = (raw.tokens[base + 3] ?? 0) >>> 0;
    const bgRgba = (raw.tokens[base + 4] ?? 0) >>> 0;

    if (fgRgba === 0 && bgRgba === 0 && styleFlags === 0) {
      continue;
    }

    while (
      lineIdx + 1 < raw.lineCount &&
      byteStart >= (raw.lineOffsets[lineIdx + 1] ?? Number.MAX_SAFE_INTEGER)
    ) {
      lineIdx += 1;
    }

    const lineEntry = lines[lineIdx];
    if (lineEntry === undefined) {
      continue;
    }

    const lineByteStart = raw.lineOffsets[lineIdx] ?? 0;
    const lineUtf16Start = byteOffsetToUtf16(lineByteStart, utf16Map, docText.length);
    const startUtf16 = byteOffsetToUtf16(byteStart, utf16Map, docText.length) - lineUtf16Start;
    const endUtf16 = byteOffsetToUtf16(byteEnd, utf16Map, docText.length) - lineUtf16Start;
    if (endUtf16 <= startUtf16) {
      continue;
    }

    let bucket = byLine.get(lineEntry.lineNum);
    if (bucket === undefined) {
      bucket = [];
      byLine.set(lineEntry.lineNum, bucket);
    }
    bucket.push({ startUtf16, endUtf16, fgRgba, bgRgba, styleFlags });
  }

  return byLine;
}

function collectCodeTextSlices(root: Node): TextSlice[] {
  const slices: TextSlice[] = [];
  let offset = 0;

  const visit = (node: Node): void => {
    const children = (node as { readonly childNodes?: ArrayLike<Node> }).childNodes;
    if (children === undefined || children.length === 0) {
      const first = (node as { readonly firstChild?: Node | null }).firstChild;
      if (first !== undefined && first !== null && first.nodeType === 3) {
        const len = (first.textContent ?? "").length;
        if (len > 0) {
          slices.push({ node: first, start: offset, end: offset + len });
          offset += len;
        }
      }
      return;
    }

    for (let i = 0; i < children.length; i += 1) {
      const child = children[i];
      if (child === undefined) {
        continue;
      }
      if (child.nodeType === 3) {
        const len = (child.textContent ?? "").length;
        if (len > 0) {
          slices.push({ node: child, start: offset, end: offset + len });
          offset += len;
        }
      } else if (child.nodeType === 1) {
        const el = child as Element;
        if (
          typeof el.getAttribute === "function" &&
          el.getAttribute("data-diff-move-badge") === "1"
        ) {
          continue;
        }
        visit(child);
      }
    }
  };

  visit(root);
  return slices;
}

interface CachedDiffTokenMaps {
  readonly oldTokensByLine: Map<number, LineStyleToken[]>;
  readonly newTokensByLine: Map<number, LineStyleToken[]>;
}

function buildDiffTokenMaps(
  result: DiffResult,
  highlighter: NishikiHighlighter,
  lang: string,
  theme: string,
): CachedDiffTokenMaps {
  const langId = highlighter.resolveLangId(lang);
  const themeId = highlighter.resolveThemeId(theme);

  const oldSideLines: { readonly lineNum: number; readonly text: string }[] = [];
  const newSideLines: { readonly lineNum: number; readonly text: string }[] = [];
  for (const line of result.lines) {
    if ((line.op === "delete" || line.op === "equal") && line.oldLine !== undefined) {
      oldSideLines.push({ lineNum: line.oldLine, text: line.oldText ?? line.text });
    }
    if ((line.op === "insert" || line.op === "equal") && line.newLine !== undefined) {
      newSideLines.push({ lineNum: line.newLine, text: line.text });
    }
  }

  return {
    oldTokensByLine: tokenizeDocumentByLine(highlighter, langId, themeId, oldSideLines),
    newTokensByLine: tokenizeDocumentByLine(highlighter, langId, themeId, newSideLines),
  };
}

function applySyntaxHighlightsToDiffDom(
  container: Element,
  tokenMaps: CachedDiffTokenMaps,
  prefix: string,
  styleElementId: string,
  doc: Document | null,
): "css-highlight" | "none" {
  if (!isCssHighlightApiSupported()) {
    return "none";
  }

  const cssObj = (globalThis as { CSS?: { highlights?: HighlightRegistryLike } }).CSS;
  const HighlightCtor = (globalThis as { Highlight?: HighlightConstructorLike }).Highlight;
  const StaticRangeCtor = (globalThis as { StaticRange?: StaticRangeConstructorLike }).StaticRange;
  const registry = cssObj?.highlights;
  if (registry === undefined || HighlightCtor === undefined || StaticRangeCtor === undefined) {
    return "none";
  }

  const { oldTokensByLine, newTokensByLine } = tokenMaps;

  const codeCells = container.querySelectorAll('[data-diff-code="1"]');
  const rangesByName = new Map<string, unknown[]>();
  const styleSpecs = new Map<string, HighlightStyleSpec>();

  for (const cell of codeCells) {
    const side =
      typeof cell.getAttribute === "function" ? cell.getAttribute("data-diff-side") : null;
    const lineAttr =
      typeof cell.getAttribute === "function" ? cell.getAttribute("data-diff-line") : null;
    const lineNum = lineAttr !== null ? Number.parseInt(lineAttr, 10) : Number.NaN;
    if (Number.isNaN(lineNum)) {
      continue;
    }

    const lineTokens = side === "old" ? oldTokensByLine.get(lineNum) : newTokensByLine.get(lineNum);
    if (lineTokens === undefined || lineTokens.length === 0) {
      continue;
    }

    const textSlices = collectCodeTextSlices(cell);
    if (textSlices.length === 0) {
      continue;
    }

    for (const token of lineTokens) {
      const name = highlightGroupName(token.fgRgba, token.styleFlags, prefix, token.bgRgba);
      if (!styleSpecs.has(name)) {
        styleSpecs.set(name, {
          name,
          fgRgba: token.fgRgba,
          bgRgba: token.bgRgba,
          styleFlags: token.styleFlags,
        });
      }
      let bucket = rangesByName.get(name);
      if (bucket === undefined) {
        bucket = [];
        rangesByName.set(name, bucket);
      }

      for (const slice of textSlices) {
        const overlapStart = Math.max(token.startUtf16, slice.start);
        const overlapEnd = Math.min(token.endUtf16, slice.end);
        if (overlapEnd > overlapStart) {
          bucket.push(
            new StaticRangeCtor({
              startContainer: slice.node,
              startOffset: overlapStart - slice.start,
              endContainer: slice.node,
              endOffset: overlapEnd - slice.start,
            }),
          );
        }
      }
    }
  }

  for (const [name, ranges] of rangesByName.entries()) {
    const highlight = new HighlightCtor();
    for (const range of ranges) {
      highlight.add(range);
    }
    registry.set(name, highlight);
  }

  if (doc !== null && styleSpecs.size > 0) {
    const cssText = buildHighlightStylesheet([...styleSpecs.values()]);
    let styleEl = doc.getElementById(styleElementId);
    if (styleEl === null) {
      styleEl = doc.createElement("style");
      styleEl.id = styleElementId;
      if (doc.head !== null) {
        doc.head.appendChild(styleEl);
      }
    }
    styleEl.textContent = cssText;
  }

  return "css-highlight";
}

/**
 * Mounts a unified or split diff into `container` with optional CSS Custom
 * Highlight API syntax highlighting and virtualized windowing (`visibleRange`).
 */
export function mountDiff(
  container: Element,
  result: DiffResult,
  options: MountDiffOptions = {},
): MountedDiffHandle {
  const mode = options.mode ?? "unified";
  const rowCount = mode === "split" ? result.splitRows.length : result.lines.length;
  const instanceId = nextMountId;
  nextMountId += 1;
  const highlightPrefix = options.highlightPrefix ?? `${DEFAULT_HIGHLIGHT_PREFIX}-${instanceId}`;
  const styleElementId = options.styleElementId ?? `${DEFAULT_STYLE_ID}-${instanceId}`;
  const doc = options.document ?? container.ownerDocument;
  const { visibleRange: _initialRange, ...baseOptions } = options;
  let currentHighlightMode: "css-highlight" | "none" = "none";
  let cachedTokenMaps: CachedDiffTokenMaps | undefined;

  const getTokenMaps = (): CachedDiffTokenMaps | undefined => {
    if (
      options.highlighter === undefined ||
      options.lang === undefined ||
      options.theme === undefined
    ) {
      return undefined;
    }
    cachedTokenMaps ??= buildDiffTokenMaps(
      result,
      options.highlighter,
      options.lang,
      options.theme,
    );
    return cachedTokenMaps;
  };

  const renderWindow = (visibleRange: VisibleRange | undefined): void => {
    clearHighlights(`${highlightPrefix}-`);
    const renderOptions: RenderDiffOptions = {
      ...baseOptions,
      ...(visibleRange !== undefined ? { visibleRange } : {}),
    };
    container.innerHTML = renderDiffToHtml(result, renderOptions);

    if (isCssHighlightApiSupported()) {
      const tokenMaps = getTokenMaps();
      if (tokenMaps !== undefined) {
        currentHighlightMode = applySyntaxHighlightsToDiffDom(
          container,
          tokenMaps,
          highlightPrefix,
          styleElementId,
          doc,
        );
        return;
      }
    }
    currentHighlightMode = "none";
  };

  renderWindow(options.visibleRange);

  return {
    rowCount,
    get highlightMode(): "css-highlight" | "none" {
      return currentHighlightMode;
    },
    updateVisibleRange(range: VisibleRange | undefined): void {
      renderWindow(range);
    },
    destroy(): void {
      clearHighlights(`${highlightPrefix}-`);
      if (doc !== null) {
        const styleEl = doc.getElementById(styleElementId);
        if (styleEl !== null && typeof styleEl.remove === "function") {
          styleEl.remove();
        }
      }
      container.innerHTML = "";
    },
  };
}
