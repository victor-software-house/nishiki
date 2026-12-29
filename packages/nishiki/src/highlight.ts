/**
 * CSS Custom Highlight API engine for `@victor-software-house/nishiki/highlight`.
 *
 * Renders syntax highlighting using `StaticRange` and `CSS.highlights` with
 * zero DOM `<span>` nodes, falling back to `codeToHtml` when unsupported.
 */

import type { NishikiHighlighter } from "./index.ts";
import {
  buildUtf8ToUtf16Map,
  byteOffsetToUtf16,
  rgbaToCssHex,
  STYLE_FLAG_BOLD,
  STYLE_FLAG_ITALIC,
  STYLE_FLAG_STRIKETHROUGH,
  STYLE_FLAG_UNDERLINE,
  TOKEN_STRIDE,
} from "./wasm.ts";

/** UTF-16 offset range inside a single DOM `Text` node. */
export interface HighlightRangeOffset {
  readonly start: number;
  readonly end: number;
}

/** Tokens grouped by `(fgRgba, styleFlags)` for one `CSS.highlights` entry. */
export interface HighlightGroup {
  readonly name: string;
  readonly fgRgba: number;
  readonly styleFlags: number;
  readonly color?: string;
  readonly ranges: readonly HighlightRangeOffset[];
}

/** Minimal style metadata required to generate `::highlight(...)` CSS rules. */
export interface HighlightStyleSpec {
  readonly name: string;
  readonly fgRgba: number;
  readonly styleFlags: number;
}

/** Options for `highlightElement`. */
export interface HighlightElementOptions {
  readonly lang: string;
  readonly theme: string;
  readonly highlighter: NishikiHighlighter;
  readonly prefix?: string;
  readonly styleElementId?: string;
  readonly document?: Document;
}

/** Result returned by `highlightElement`. */
export interface HighlightElementResult {
  readonly mode: "css-highlight" | "html-fallback";
  readonly highlightNames: readonly string[];
  readonly groupCount: number;
  readonly rangeCount: number;
  readonly stylesheet: string;
}

interface HighlightRegistryLike {
  keys(): IterableIterator<string>;
  set(name: string, value: unknown): unknown;
  delete(name: string): boolean;
}

type HighlightConstructorLike = new (...ranges: unknown[]) => unknown;
type StaticRangeConstructorLike = new (init: {
  startContainer: Node;
  startOffset: number;
  endContainer: Node;
  endOffset: number;
}) => unknown;

const DEFAULT_PREFIX = "nk";
const DEFAULT_STYLE_ELEMENT_ID = "nishiki-highlight-styles";

function getHighlightRegistry(): HighlightRegistryLike | undefined {
  const cssObj = (globalThis as { CSS?: { highlights?: HighlightRegistryLike } }).CSS;
  return cssObj?.highlights;
}

function getHighlightCtor(): HighlightConstructorLike | undefined {
  return (globalThis as { Highlight?: HighlightConstructorLike }).Highlight;
}

function getStaticRangeCtor(): StaticRangeConstructorLike | undefined {
  return (globalThis as { StaticRange?: StaticRangeConstructorLike }).StaticRange;
}

/** Returns `true` when the runtime supports `CSS.highlights`, `Highlight`, and `StaticRange`. */
export function isCssHighlightApiSupported(): boolean {
  return (
    getHighlightRegistry() !== undefined &&
    getHighlightCtor() !== undefined &&
    getStaticRangeCtor() !== undefined
  );
}

/** Builds a deterministic CSS custom highlight name for `(fgRgba, styleFlags)`. */
export function highlightGroupName(
  fgRgba: number,
  styleFlags: number,
  prefix = DEFAULT_PREFIX,
): string {
  const hex = (fgRgba >>> 0).toString(16).padStart(8, "0");
  const flags = (styleFlags >>> 0).toString(16);
  return `${prefix}-${hex}-${flags}`;
}

/**
 * Groups packed `u32` tokens by `(fg_rgba, style_flags)` and translates
 * document-relative UTF-8 byte offsets into UTF-16 `Text` node offsets.
 */
export function groupTokensForHighlights(
  tokens: Uint32Array,
  tokenCount: number,
  code: string,
  prefix = DEFAULT_PREFIX,
): HighlightGroup[] {
  const utf16Map = buildUtf8ToUtf16Map(code);
  const byKey = new Map<
    string,
    {
      readonly name: string;
      readonly fgRgba: number;
      readonly styleFlags: number;
      readonly ranges: HighlightRangeOffset[];
    }
  >();

  for (let t = 0; t < tokenCount; t += 1) {
    const base = t * TOKEN_STRIDE;
    const byteStart = tokens[base] ?? 0;
    const byteEnd = tokens[base + 1] ?? byteStart;
    const fgRgba = (tokens[base + 2] ?? 0) >>> 0;
    const styleFlags = (tokens[base + 3] ?? 0) >>> 0;

    if (fgRgba === 0 && styleFlags === 0) {
      continue;
    }

    const start = byteOffsetToUtf16(byteStart, utf16Map, code.length);
    const end = byteOffsetToUtf16(byteEnd, utf16Map, code.length);
    if (end <= start) {
      continue;
    }

    const name = highlightGroupName(fgRgba, styleFlags, prefix);
    let bucket = byKey.get(name);
    if (bucket === undefined) {
      bucket = { name, fgRgba, styleFlags, ranges: [] };
      byKey.set(name, bucket);
    }
    bucket.ranges.push({ start, end });
  }

  const groups: HighlightGroup[] = [];
  for (const entry of byKey.values()) {
    if (entry.fgRgba !== 0) {
      groups.push({
        name: entry.name,
        fgRgba: entry.fgRgba,
        styleFlags: entry.styleFlags,
        color: rgbaToCssHex(entry.fgRgba),
        ranges: entry.ranges,
      });
    } else {
      groups.push({
        name: entry.name,
        fgRgba: entry.fgRgba,
        styleFlags: entry.styleFlags,
        ranges: entry.ranges,
      });
    }
  }
  return groups;
}

/**
 * Generates minimal `::highlight(nk-...)` CSS rules for the given highlight
 * groups. Pure and deterministic for server rendering or unit testing.
 */
export function buildHighlightStylesheet(groups: readonly HighlightStyleSpec[]): string {
  const rules: string[] = [];
  const seen = new Set<string>();

  for (const group of groups) {
    if (seen.has(group.name)) {
      continue;
    }
    seen.add(group.name);

    const decls: string[] = [];
    if (group.fgRgba !== 0) {
      decls.push(`color:${rgbaToCssHex(group.fgRgba)}`);
    }

    const decorations: string[] = [];
    if ((group.styleFlags & STYLE_FLAG_UNDERLINE) !== 0) {
      decorations.push("underline");
    }
    if ((group.styleFlags & STYLE_FLAG_STRIKETHROUGH) !== 0) {
      decorations.push("line-through");
    }
    if (decorations.length > 0) {
      decls.push(`text-decoration:${decorations.join(" ")}`);
    }
    if ((group.styleFlags & STYLE_FLAG_ITALIC) !== 0) {
      decls.push("font-style:italic");
    }
    if ((group.styleFlags & STYLE_FLAG_BOLD) !== 0) {
      decls.push("font-weight:700");
    }

    if (decls.length > 0) {
      rules.push(`::highlight(${group.name}){${decls.join(";")}}`);
    }
  }

  return rules.join("\n");
}

/**
 * Removes registered highlights whose names start with `prefix` (default `"nk-"`).
 * Returns the number of entries removed.
 */
export function clearHighlights(prefix = `${DEFAULT_PREFIX}-`): number {
  const registry = getHighlightRegistry();
  if (registry === undefined) {
    return 0;
  }
  const toDelete: string[] = [];
  for (const key of registry.keys()) {
    if (key.startsWith(prefix)) {
      toDelete.push(key);
    }
  }
  for (const key of toDelete) {
    registry.delete(key);
  }
  return toDelete.length;
}

function upsertStyleElement(doc: Document, id: string, cssText: string): void {
  let styleEl = doc.getElementById(id);
  if (styleEl === null) {
    styleEl = doc.createElement("style");
    styleEl.id = id;
    if (doc.head !== null) {
      doc.head.appendChild(styleEl);
    }
  }
  styleEl.textContent = cssText;
}

/**
 * Highlights `code` inside `element` using the CSS Custom Highlight API
 * (zero `<span>` nodes), automatically falling back to `codeToHtml` when
 * `CSS.highlights` is unavailable.
 */
export function highlightElement(
  element: Element,
  code: string,
  options: HighlightElementOptions,
): HighlightElementResult {
  const prefix = options.prefix ?? DEFAULT_PREFIX;
  const registry = getHighlightRegistry();
  const HighlightCtor = getHighlightCtor();
  const StaticRangeCtor = getStaticRangeCtor();

  if (registry === undefined || HighlightCtor === undefined || StaticRangeCtor === undefined) {
    element.innerHTML = options.highlighter.codeToHtml(code, {
      lang: options.lang,
      theme: options.theme,
    });
    return {
      mode: "html-fallback",
      highlightNames: [],
      groupCount: 0,
      rangeCount: 0,
      stylesheet: "",
    };
  }

  const langId = options.highlighter.resolveLangId(options.lang);
  const themeId = options.highlighter.resolveThemeId(options.theme);
  const bridge = options.highlighter.getBridge();
  const raw = bridge.highlightTokensRaw(langId, themeId, code);
  const colors = bridge.themeColors(themeId);

  element.textContent = code;
  if (colors !== undefined && "style" in element) {
    const htmlEl = element as HTMLElement;
    htmlEl.style.color = colors.fg;
    htmlEl.style.backgroundColor = colors.bg;
  }

  const textNode = element.firstChild;
  if (textNode === null) {
    return {
      mode: "css-highlight",
      highlightNames: [],
      groupCount: 0,
      rangeCount: 0,
      stylesheet: "",
    };
  }

  const groups = groupTokensForHighlights(raw.tokens, raw.tokenCount, code, prefix);
  const stylesheet = buildHighlightStylesheet(groups);
  const highlightNames: string[] = [];
  let rangeCount = 0;

  for (const group of groups) {
    const ranges = group.ranges.map(
      (range) =>
        new StaticRangeCtor({
          startContainer: textNode,
          startOffset: range.start,
          endContainer: textNode,
          endOffset: range.end,
        }),
    );
    registry.set(group.name, new HighlightCtor(...ranges));
    highlightNames.push(group.name);
    rangeCount += ranges.length;
  }

  const doc = options.document ?? element.ownerDocument;
  if (doc !== null) {
    upsertStyleElement(doc, options.styleElementId ?? DEFAULT_STYLE_ELEMENT_ID, stylesheet);
  }

  return {
    mode: "css-highlight",
    highlightNames,
    groupCount: groups.length,
    rangeCount,
    stylesheet,
  };
}
