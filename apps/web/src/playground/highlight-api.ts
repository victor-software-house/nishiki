import type { HighlightResponse, StyleEntry } from "@/wasm/nishiki-wasm";

const HIGHLIGHT_STYLE_EL_ID = "nk-custom-highlight-rules";
const ACTIVE_TOKEN_HIGHLIGHT = "nk-active-token";
const HOVER_TOKEN_HIGHLIGHT = "nk-hover-token";
const registeredNames = new Set<string>();

interface HighlightInstanceLike {
  readonly size: number;
  priority: number;
}

interface HighlightRegistryLike {
  set(name: string, highlight: HighlightInstanceLike): void;
  delete(name: string): boolean;
}

type HighlightCtor = new (...ranges: ReadonlyArray<AbstractRange>) => HighlightInstanceLike;

function hasHighlightMethods(candidate: unknown): candidate is HighlightRegistryLike {
  return (
    typeof candidate === "object" &&
    candidate !== null &&
    "set" in candidate &&
    typeof candidate.set === "function" &&
    "delete" in candidate &&
    typeof candidate.delete === "function"
  );
}

function getHighlightRegistry(): HighlightRegistryLike | null {
  if (typeof CSS === "undefined") {
    return null;
  }
  const cssExt: { readonly highlights?: unknown } = CSS;
  if (hasHighlightMethods(cssExt.highlights)) {
    return cssExt.highlights;
  }
  return null;
}

function getHighlightCtor(): HighlightCtor | null {
  const winExt: { readonly Highlight?: HighlightCtor } = globalThis;
  return typeof winExt.Highlight === "function" ? winExt.Highlight : null;
}

export function supportsCustomHighlightApi(): boolean {
  return getHighlightRegistry() !== null && getHighlightCtor() !== null;
}

export function clearCustomHighlights(): void {
  const reg = getHighlightRegistry();
  if (!reg) {
    return;
  }
  for (const name of registeredNames) {
    reg.delete(name);
  }
  registeredNames.clear();
  reg.delete(ACTIVE_TOKEN_HIGHLIGHT);
  reg.delete(HOVER_TOKEN_HIGHLIGHT);
}

function isText(node: Node): node is Text {
  return node.nodeType === Node.TEXT_NODE;
}

/** A position in the DOM: a node and an offset into it. */
export interface TextPoint {
  readonly node: Node;
  readonly offset: number;
}

/** The character range of one token, on one line. */
export interface TokenSpan {
  readonly lineIdx: number;
  readonly startUtf16: number;
  readonly endUtf16: number;
}

/** The text node and offset at a character offset into the text of `root`. */
export function pointAt(root: Node, offset: number): TextPoint {
  return textCursor(root)(offset);
}

/**
 * Finds the text point at each of a rising series of character offsets into the text of `root`.
 *
 * It walks the text nodes of `root` once across all the calls, so the offsets must not fall.
 */
export function textCursor(root: Node): (offset: number) => TextPoint {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nextText = (): Text | null => {
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (isText(node)) {
        return node;
      }
    }
    return null;
  };
  let node = nextText();
  let start = 0;
  return (offset) => {
    let left = Math.max(0, offset) - start;
    while (node && left > node.data.length) {
      const next = nextText();
      if (!next) {
        return { node, offset: node.data.length };
      }
      start += node.data.length;
      left -= node.data.length;
      node = next;
    }
    return node ? { node, offset: Math.max(0, left) } : { node: root, offset: 0 };
  };
}

/** The character offset of a line's first character in `result`. */
export function lineStart(result: HighlightResponse, lineIdx: number): number {
  let offset = 0;
  for (let i = 0; i < lineIdx && i < result.lines.length; i += 1) {
    offset += (result.lines[i]?.text.length ?? 0) + 1;
  }
  return offset;
}

function markToken(
  name: string,
  priority: number,
  container: HTMLElement,
  result: HighlightResponse,
  token: {
    readonly lineIdx: number;
    readonly startUtf16: number;
    readonly endUtf16: number;
  } | null,
): void {
  const reg = getHighlightRegistry();
  const HighlightClass = getHighlightCtor();
  if (!reg || !HighlightClass) {
    return;
  }
  if (!token || token.endUtf16 <= token.startUtf16) {
    reg.delete(name);
    return;
  }
  const base = lineStart(result, token.lineIdx);
  const start = pointAt(container, base + token.startUtf16);
  const end = pointAt(container, base + token.endUtf16);
  const range = new StaticRange({
    startContainer: start.node,
    startOffset: start.offset,
    endContainer: end.node,
    endOffset: end.offset,
  });
  const highlight = new HighlightClass(range);
  highlight.priority = priority;
  reg.set(name, highlight);
}

/** Marks the token under the caret, or clears the mark when `token` is null. */
export function setActiveTokenHighlight(
  container: HTMLElement,
  result: HighlightResponse,
  token: {
    readonly lineIdx: number;
    readonly startUtf16: number;
    readonly endUtf16: number;
  } | null,
): void {
  markToken(ACTIVE_TOKEN_HIGHLIGHT, 2, container, result, token);
}

/** Marks the token under the pointer, or clears the mark when `token` is null. */
export function setHoverTokenHighlight(
  container: HTMLElement,
  result: HighlightResponse,
  token: {
    readonly lineIdx: number;
    readonly startUtf16: number;
    readonly endUtf16: number;
  } | null,
): void {
  markToken(HOVER_TOKEN_HIGHLIGHT, 1, container, result, token);
}

function buildStyleSheet(styles: ReadonlyArray<StyleEntry>): string {
  const activeRule = [
    `::highlight(${ACTIVE_TOKEN_HIGHLIGHT}) {`,
    "background-color: rgb(245 184 46 / 0.22);",
    "text-decoration: underline;",
    "text-decoration-color: rgb(245 184 46 / 0.8);",
    "}",
  ].join(" ");
  const hoverRule = [
    `::highlight(${HOVER_TOKEN_HIGHLIGHT}) {`,
    "background-color: color-mix(in srgb, currentColor 12%, transparent);",
    "text-decoration: underline dotted;",
    "text-decoration-color: color-mix(in srgb, currentColor 55%, transparent);",
    "}",
  ].join(" ");
  const rules: Array<string> = [activeRule, hoverRule];
  for (const st of styles) {
    const decls: Array<string> = [`color: ${st.fg}`];
    if (st.bg !== null) {
      decls.push(`background-color: ${st.bg}`);
    }
    if (st.underline && st.strike) {
      decls.push("text-decoration: underline line-through");
    } else if (st.underline) {
      decls.push("text-decoration: underline");
    } else if (st.strike) {
      decls.push("text-decoration: line-through");
    }
    rules.push(`::highlight(nk-s-${st.id}) { ${decls.join("; ")}; }`);
  }
  return rules.join("\n");
}

function ensureStyleElement(): HTMLElement {
  const existing = document.getElementById(HIGHLIGHT_STYLE_EL_ID);
  if (existing && existing.tagName === "STYLE") {
    return existing;
  }
  const el = document.createElement("style");
  el.id = HIGHLIGHT_STYLE_EL_ID;
  document.head.append(el);
  return el;
}

/**
 * Renders `result` into `container` as a single plain Text node styled
 * exclusively via `CSS.highlights` (`::highlight(nk-s-<id>)`), creating
 * literally 0 DOM `<span>` elements.
 *
 * A container that already contains exactly this text keeps its node, so an editor keeps its caret and its undo history.
 */
export function renderWithCustomHighlightApi(
  container: HTMLElement,
  result: HighlightResponse,
): boolean {
  const registry = getHighlightRegistry();
  const HighlightClass = getHighlightCtor();
  if (!registry || !HighlightClass) {
    return false;
  }

  clearCustomHighlights();

  const fullText = result.lines.map((line) => line.text).join("\n");
  const kept = container.childNodes.length === 1 ? container.firstChild : null;
  const textNode =
    kept && isText(kept) && kept.data === fullText ? kept : document.createTextNode(fullText);
  if (textNode !== kept) {
    container.replaceChildren(textNode);
  }

  ensureStyleElement().textContent = buildStyleSheet(result.styles);

  const buckets = new Map<number, Array<StaticRange>>();
  let lineOffset = 0;
  for (const line of result.lines) {
    for (const run of line.runs) {
      const start = lineOffset + run.startUtf16;
      const end = lineOffset + run.endUtf16;
      if (end <= start || end > fullText.length) {
        continue;
      }
      const range = new StaticRange({
        startContainer: textNode,
        startOffset: start,
        endContainer: textNode,
        endOffset: end,
      });
      const existing = buckets.get(run.styleId);
      if (existing) {
        existing.push(range);
      } else {
        buckets.set(run.styleId, [range]);
      }
    }
    lineOffset += line.text.length + 1;
  }

  for (const [styleId, ranges] of buckets) {
    const name = `nk-s-${styleId}`;
    registry.set(name, new HighlightClass(...ranges));
    registeredNames.add(name);
  }
  return true;
}
