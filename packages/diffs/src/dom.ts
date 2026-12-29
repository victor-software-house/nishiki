/**
 * Fast DOM and CSS Custom Highlight API diff renderer for
 * `@victor-software-house/diffs/dom`.
 */

import type { NishikiHighlighter } from "@victor-software-house/nishiki";
import {
  buildHighlightStylesheet,
  clearHighlights,
  groupTokensForHighlights,
  type HighlightStyleSpec,
  isCssHighlightApiSupported,
} from "@victor-software-house/nishiki/highlight";
import { buildUtf8ToUtf16Map, byteOffsetToUtf16 } from "@victor-software-house/nishiki/wasm";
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

interface HighlightRegistryLike {
  set(name: string, value: unknown): unknown;
}

type HighlightConstructorLike = new (...ranges: unknown[]) => unknown;
type StaticRangeConstructorLike = new (init: {
  startContainer: Node;
  startOffset: number;
  endContainer: Node;
  endOffset: number;
}) => unknown;

const DEFAULT_CLASS_PREFIX = "nk-diff";
const DEFAULT_HIGHLIGHT_PREFIX = "nk-diff-hl";
const DEFAULT_STYLE_ID = "nishiki-diff-highlight-styles";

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
      moved !== undefined ? `<span class="${prefix}-move">${escapeHtml(moved.label)}</span>` : "";

    const lineNums = showLineNumbers
      ? `<td class="${prefix}-ln">${line.oldLine ?? ""}</td>` +
        `<td class="${prefix}-ln">${line.newLine ?? ""}</td>`
      : "";
    const content = renderLineTextWithMarks(line, prefix);

    rows.push(
      `<tr class="${prefix}-row ${prefix}-${line.op}" data-row-index="${i}"${movedAttr}>` +
        `${lineNums}` +
        `<td class="${prefix}-sign">${opMarker(line.op)}</td>` +
        `<td class="${prefix}-code" data-diff-code="1">${content}${badgeHtml}</td>` +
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
    moved !== undefined ? `<span class="${prefix}-move">${escapeHtml(moved.label)}</span>` : "";
  const content = renderLineTextWithMarks(line, prefix);

  return (
    `${numCell}` +
    `<td class="${prefix}-code ${prefix}-${line.op}" data-diff-code="1"${movedAttr}>` +
    `${content}${badgeHtml}` +
    `</td>`
  );
}

function renderSplitRows(result: DiffResult, options: RenderDiffOptions): string {
  const prefix = options.classPrefix ?? DEFAULT_CLASS_PREFIX;
  const showLineNumbers = options.showLineNumbers ?? true;
  const showHunkHeaders = options.showHunkHeaders ?? true;
  const showMoveBadges = options.showMoveBadges ?? true;

  const hunkHeaderByOldLine = new Map<number, DiffHunk>();
  if (showHunkHeaders) {
    for (const hunk of result.hunks) {
      hunkHeaderByOldLine.set(hunk.oldStart, hunk);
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

    const oldLine = row.left?.oldLine;
    if (oldLine !== undefined) {
      const hunk = hunkHeaderByOldLine.get(oldLine);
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

function applySyntaxHighlightsToDiffDom(
  container: Element,
  highlighter: NishikiHighlighter,
  lang: string,
  theme: string,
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

  const langId = highlighter.resolveLangId(lang);
  const themeId = highlighter.resolveThemeId(theme);
  const bridge = highlighter.getBridge();

  const codeCells = container.querySelectorAll('[data-diff-code="1"]');
  const rangesByName = new Map<string, unknown[]>();
  const styleSpecs = new Map<string, HighlightStyleSpec>();

  for (const cell of codeCells) {
    const firstChild = cell.firstChild;
    if (firstChild === null || firstChild.nodeType !== 3) {
      continue;
    }
    const text = firstChild.textContent ?? "";
    if (text.length === 0) {
      continue;
    }
    const raw = bridge.highlightTokensRaw(langId, themeId, text);
    const groups = groupTokensForHighlights(raw.tokens, raw.tokenCount, text, prefix);
    for (const group of groups) {
      if (!styleSpecs.has(group.name)) {
        styleSpecs.set(group.name, {
          name: group.name,
          fgRgba: group.fgRgba,
          styleFlags: group.styleFlags,
        });
      }
      let bucket = rangesByName.get(group.name);
      if (bucket === undefined) {
        bucket = [];
        rangesByName.set(group.name, bucket);
      }
      for (const range of group.ranges) {
        bucket.push(
          new StaticRangeCtor({
            startContainer: firstChild,
            startOffset: range.start,
            endContainer: firstChild,
            endOffset: range.end,
          }),
        );
      }
    }
  }

  for (const [name, ranges] of rangesByName.entries()) {
    registry.set(name, new HighlightCtor(...ranges));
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
  const highlightPrefix = options.highlightPrefix ?? DEFAULT_HIGHLIGHT_PREFIX;
  const styleElementId = options.styleElementId ?? DEFAULT_STYLE_ID;
  const doc = options.document ?? container.ownerDocument;
  let currentHighlightMode: "css-highlight" | "none" = "none";

  const renderWindow = (visibleRange: VisibleRange | undefined): void => {
    clearHighlights(`${highlightPrefix}-`);
    const renderOptions: RenderDiffOptions = {
      ...options,
      ...(visibleRange !== undefined ? { visibleRange } : {}),
    };
    container.innerHTML = renderDiffToHtml(result, renderOptions);

    if (
      options.highlighter !== undefined &&
      options.lang !== undefined &&
      options.theme !== undefined
    ) {
      currentHighlightMode = applySyntaxHighlightsToDiffDom(
        container,
        options.highlighter,
        options.lang,
        options.theme,
        highlightPrefix,
        styleElementId,
        doc,
      );
    } else {
      currentHighlightMode = "none";
    }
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
      container.innerHTML = "";
    },
  };
}
