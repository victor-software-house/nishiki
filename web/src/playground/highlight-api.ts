import type { HighlightResponse, StyleEntry } from "@/wasm/nishiki-wasm";

const HIGHLIGHT_STYLE_EL_ID = "nk-custom-highlight-rules";
const registeredNames = new Set<string>();

interface HighlightInstanceLike {
  readonly size: number;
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
}

function buildStyleSheet(styles: ReadonlyArray<StyleEntry>): string {
  const rules: Array<string> = [];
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
  const textNode = document.createTextNode(fullText);
  container.replaceChildren(textNode);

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
