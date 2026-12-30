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

/** Tokens grouped by `(fgRgba, bgRgba, styleFlags)` for one `CSS.highlights` entry. */
export interface HighlightGroup {
  readonly name: string;
  readonly fgRgba: number;
  readonly bgRgba: number;
  readonly styleFlags: number;
  readonly color?: string;
  readonly bgColor?: string;
  readonly ranges: ReadonlyArray<HighlightRangeOffset>;
}

/** Minimal style metadata required to generate `::highlight(...)` CSS rules. */
export interface HighlightStyleSpec {
  readonly name: string;
  readonly fgRgba: number;
  readonly bgRgba?: number;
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
  readonly highlightNames: ReadonlyArray<string>;
  readonly groupCount: number;
  readonly rangeCount: number;
  readonly stylesheet: string;
}

interface StaticRangeLike {
  readonly startContainer: Node;
  readonly startOffset: number;
  readonly endContainer: Node;
  readonly endOffset: number;
}

interface HighlightLike {
  add(range: StaticRangeLike): void;
}

interface HighlightRegistryLike {
  keys(): IterableIterator<string>;
  set(name: string, value: HighlightLike): void;
  delete(name: string): boolean;
}

type HighlightConstructorLike = new () => HighlightLike;
type StaticRangeConstructorLike = new (init: StaticRangeLike) => StaticRangeLike;

const DEFAULT_PREFIX = "nk-hl";
const DEFAULT_STYLE_ELEMENT_ID = "nishiki-highlight-styles";

interface ElementNamespace {
  readonly id: number;
  readonly prefix: string;
  readonly styleElementId: string;
  readonly doc: Document | null;
  readonly highlightNames: Set<string>;
}

let nextElementId = 0;
const elementNamespaces = new WeakMap<Element, ElementNamespace>();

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

/** Builds a deterministic CSS custom highlight name for `(fgRgba, styleFlags, bgRgba)`. */
export function highlightGroupName(
  fgRgba: number,
  styleFlags: number,
  prefix = DEFAULT_PREFIX,
  bgRgba = 0,
): string {
  const fgHex = (fgRgba >>> 0).toString(16).padStart(8, "0");
  const flags = (styleFlags >>> 0).toString(16);
  const bgUnsigned = bgRgba >>> 0;
  if (bgUnsigned !== 0) {
    const bgHex = bgUnsigned.toString(16).padStart(8, "0");
    return `${prefix}-${fgHex}-${flags}-${bgHex}`;
  }
  return `${prefix}-${fgHex}-${flags}`;
}

/**
 * Groups packed `u32` tokens by `(fg_rgba, bg_rgba, style_flags)` and
 * translates document-relative UTF-8 byte offsets into UTF-16 `Text` node
 * offsets.
 */
export function groupTokensForHighlights(
  tokens: Uint32Array,
  tokenCount: number,
  code: string,
  prefix = DEFAULT_PREFIX,
): Array<HighlightGroup> {
  const utf16Map = buildUtf8ToUtf16Map(code);
  const byKey = new Map<
    string,
    {
      readonly name: string;
      readonly fgRgba: number;
      readonly bgRgba: number;
      readonly styleFlags: number;
      readonly ranges: Array<HighlightRangeOffset>;
    }
  >();

  for (let t = 0; t < tokenCount; t += 1) {
    const base = t * TOKEN_STRIDE;
    const byteStart = tokens[base] ?? 0;
    const byteEnd = tokens[base + 1] ?? byteStart;
    const fgRgba = (tokens[base + 2] ?? 0) >>> 0;
    const styleFlags = (tokens[base + 3] ?? 0) >>> 0;
    const bgRgba = (tokens[base + 4] ?? 0) >>> 0;

    if (fgRgba === 0 && bgRgba === 0 && styleFlags === 0) {
      continue;
    }

    const start = byteOffsetToUtf16(byteStart, utf16Map, code.length);
    const end = byteOffsetToUtf16(byteEnd, utf16Map, code.length);
    if (end <= start) {
      continue;
    }

    const name = highlightGroupName(fgRgba, styleFlags, prefix, bgRgba);
    let bucket = byKey.get(name);
    if (bucket === undefined) {
      bucket = { name, fgRgba, bgRgba, styleFlags, ranges: [] };
      byKey.set(name, bucket);
    }
    bucket.ranges.push({ start, end });
  }

  const groups: Array<HighlightGroup> = [];
  for (const entry of byKey.values()) {
    groups.push({
      name: entry.name,
      fgRgba: entry.fgRgba,
      bgRgba: entry.bgRgba,
      styleFlags: entry.styleFlags,
      ...(entry.fgRgba !== 0 ? { color: rgbaToCssHex(entry.fgRgba) } : null),
      ...(entry.bgRgba !== 0 ? { bgColor: rgbaToCssHex(entry.bgRgba) } : null),
      ranges: entry.ranges,
    });
  }
  return groups;
}

/**
 * Generates minimal `::highlight(nk-hl-...)` CSS rules for the given highlight
 * groups. Pure and deterministic for server rendering or unit testing.
 */
export function buildHighlightStylesheet(groups: ReadonlyArray<HighlightStyleSpec>): string {
  const rules: Array<string> = [];
  const seen = new Set<string>();

  for (const group of groups) {
    if (seen.has(group.name)) {
      continue;
    }
    seen.add(group.name);

    const decls: Array<string> = [];
    if (group.fgRgba !== 0) {
      decls.push(`color:${rgbaToCssHex(group.fgRgba)}`);
    }
    const bgRgba = (group.bgRgba ?? 0) >>> 0;
    if (bgRgba !== 0) {
      decls.push(`background-color:${rgbaToCssHex(bgRgba)}`);
    }

    const decorations: Array<string> = [];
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
 * Removes registered highlights whose names start with `prefix` (default
 * `"nk-hl-"`). Returns the number of entries removed.
 */
export function clearHighlights(prefix = `${DEFAULT_PREFIX}-`): number {
  const registry = getHighlightRegistry();
  if (registry === undefined) {
    return 0;
  }
  const toDelete: Array<string> = [];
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

interface OwnerStyleEntry {
  css: string;
  node: Text;
}

const styleSheetsByDoc = new WeakMap<Document, Map<string, Map<string, OwnerStyleEntry>>>();

function ensureStyleElement(
  doc: Document,
  id: string,
  owners: Map<string, OwnerStyleEntry>,
): Element {
  let styleEl = doc.getElementById(id);
  if (styleEl === null) {
    styleEl = doc.createElement("style");
    styleEl.id = id;
    if (doc.head !== null) {
      doc.head.append(styleEl);
    }
  }
  for (const entry of owners.values()) {
    if (entry.node.parentNode !== styleEl) {
      styleEl.append(entry.node);
    }
  }
  return styleEl;
}

function setOwnerStylesheet(
  doc: Document,
  styleElementId: string,
  ownerKey: string,
  cssText: string,
): void {
  if (cssText.length === 0) {
    removeOwnerStylesheet(doc, styleElementId, ownerKey);
    return;
  }
  let byId = styleSheetsByDoc.get(doc);
  if (byId === undefined) {
    byId = new Map<string, Map<string, OwnerStyleEntry>>();
    styleSheetsByDoc.set(doc, byId);
  }
  let owners = byId.get(styleElementId);
  if (owners === undefined) {
    owners = new Map<string, OwnerStyleEntry>();
    byId.set(styleElementId, owners);
  }
  const styleEl = ensureStyleElement(doc, styleElementId, owners);
  const existing = owners.get(ownerKey);
  const formatted = `${cssText}\n`;
  if (existing !== undefined) {
    if (existing.css === cssText && existing.node.parentNode === styleEl) {
      return;
    }
    existing.css = cssText;
    existing.node.data = formatted;
    if (existing.node.parentNode !== styleEl) {
      styleEl.append(existing.node);
    }
    return;
  }
  const node = doc.createTextNode(formatted);
  owners.set(ownerKey, { css: cssText, node });
  styleEl.append(node);
}

function removeOwnerStylesheet(
  doc: Document | null,
  styleElementId: string,
  ownerKey: string,
): void {
  if (doc === null) {
    return;
  }
  const byId = styleSheetsByDoc.get(doc);
  const owners = byId?.get(styleElementId);
  if (owners === undefined) {
    return;
  }
  const entry = owners.get(ownerKey);
  if (entry !== undefined) {
    entry.node.parentNode?.removeChild(entry.node);
    owners.delete(ownerKey);
  }
  if (owners.size > 0) {
    return;
  }
  byId?.delete(styleElementId);
  const styleEl = doc.getElementById(styleElementId);
  if (styleEl !== null && typeof styleEl.remove === "function") {
    styleEl.remove();
  }
}

function clearNamedHighlights(names: Set<string>): void {
  const registry = getHighlightRegistry();
  if (registry !== undefined) {
    for (const name of names) {
      registry.delete(name);
    }
  }
  names.clear();
}

function resolveElementNamespace(
  element: Element,
  options: HighlightElementOptions,
): ElementNamespace {
  const doc = options.document ?? element.ownerDocument;
  const existing = elementNamespaces.get(element);
  if (
    existing !== undefined &&
    options.prefix === undefined &&
    options.styleElementId === undefined &&
    existing.doc === doc
  ) {
    return existing;
  }
  const id = existing?.id ?? nextElementId++;
  const prefix =
    options.prefix !== undefined
      ? `${options.prefix}-${id}`
      : (existing?.prefix ?? `${DEFAULT_PREFIX}-${id}`);
  const highlightNames = existing?.highlightNames ?? new Set<string>();
  const ns: ElementNamespace = {
    id,
    prefix,
    styleElementId:
      options.styleElementId ?? existing?.styleElementId ?? `${DEFAULT_STYLE_ELEMENT_ID}-${id}`,
    doc,
    highlightNames,
  };
  if (existing !== undefined && existing.prefix !== ns.prefix) {
    clearNamedHighlights(existing.highlightNames);
  }
  if (
    existing !== undefined &&
    (existing.styleElementId !== ns.styleElementId ||
      existing.prefix !== ns.prefix ||
      existing.doc !== ns.doc)
  ) {
    removeOwnerStylesheet(existing.doc, existing.styleElementId, existing.prefix);
  }
  elementNamespaces.set(element, ns);
  return ns;
}

/**
 * Releases the `CSS.highlights` entries, `<style>` rules, and cached
 * namespace owned by `element`.
 */
export function disposeHighlightedElement(element: Element, doc: Document | null = null): void {
  const ns = elementNamespaces.get(element);
  if (ns === undefined) {
    return;
  }
  clearNamedHighlights(ns.highlightNames);
  removeOwnerStylesheet(ns.doc ?? doc ?? element.ownerDocument, ns.styleElementId, ns.prefix);
  elementNamespaces.delete(element);
}

function hasCssStyle(
  element: Element,
): element is Element & { readonly style: { color: string; backgroundColor: string } } {
  if (!("style" in element)) {
    return false;
  }
  const { style } = element;
  return (
    typeof style === "object" &&
    style !== null &&
    "color" in style &&
    "backgroundColor" in style &&
    typeof style.color === "string" &&
    typeof style.backgroundColor === "string"
  );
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

  const ns = resolveElementNamespace(element, options);
  const { prefix, styleElementId, doc } = ns;
  clearNamedHighlights(ns.highlightNames);

  const langId = options.highlighter.resolveLangId(options.lang);
  const themeId = options.highlighter.resolveThemeId(options.theme);
  const bridge = options.highlighter.getBridge();
  const colors = bridge.themeColors(themeId);
  const raw = bridge.highlightTokensRaw(langId, themeId, code);

  element.textContent = code;
  if (colors !== undefined && hasCssStyle(element)) {
    element.style.color = colors.fg;
    element.style.backgroundColor = colors.bg;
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
  const highlightNames: Array<string> = [];
  let rangeCount = 0;

  for (const group of groups) {
    const highlight = new HighlightCtor();
    for (const range of group.ranges) {
      highlight.add(
        new StaticRangeCtor({
          startContainer: textNode,
          startOffset: range.start,
          endContainer: textNode,
          endOffset: range.end,
        }),
      );
      rangeCount += 1;
    }
    registry.set(group.name, highlight);
    ns.highlightNames.add(group.name);
    highlightNames.push(group.name);
  }

  if (doc !== null) {
    setOwnerStylesheet(doc, styleElementId, prefix, stylesheet);
  }

  return {
    mode: "css-highlight",
    highlightNames,
    groupCount: groups.length,
    rangeCount,
    stylesheet,
  };
}
