import { afterEach, describe, expect, test } from "bun:test";
import {
  buildHighlightStylesheet,
  clearHighlights,
  disposeHighlightedElement,
  groupTokensForHighlights,
  highlightElement,
  highlightGroupName,
} from "../highlight.ts";
import { NishikiHighlighter } from "../index.ts";
import {
  NishikiWasmBridge,
  STYLE_FLAG_BOLD,
  STYLE_FLAG_ITALIC,
  STYLE_FLAG_STRIKETHROUGH,
  STYLE_FLAG_UNDERLINE,
} from "../wasm.ts";
import { createMockWasm } from "./mock-wasm.ts";

interface MockStaticRange {
  readonly startContainer: Node;
  readonly startOffset: number;
  readonly endContainer: Node;
  readonly endOffset: number;
}

class FakeStaticRange implements MockStaticRange {
  readonly startContainer: Node;
  readonly startOffset: number;
  readonly endContainer: Node;
  readonly endOffset: number;

  constructor(init: MockStaticRange) {
    this.startContainer = init.startContainer;
    this.startOffset = init.startOffset;
    this.endContainer = init.endContainer;
    this.endOffset = init.endOffset;
  }
}

class FakeHighlight {
  readonly ranges: unknown[] = [];
  add(range: unknown): this {
    this.ranges.push(range);
    return this;
  }
}

function makeFakeElement(sharedDoc?: {
  readonly doc: Document;
  readonly headChildren: Element[];
}): {
  readonly element: Element;
  readonly headChildren: Element[];
  readonly doc: Document;
} {
  const textNode = { nodeType: 3, textContent: "" } as unknown as Node;
  let doc: Document;
  let headChildren: Element[];

  if (sharedDoc !== undefined) {
    doc = sharedDoc.doc;
    headChildren = sharedDoc.headChildren;
  } else {
    headChildren = [];
    const stylesById = new Map<string, Element>();
    doc = {
      head: {
        appendChild(child: Element) {
          headChildren.push(child);
          if (child.id.length > 0) {
            stylesById.set(child.id, child);
          }
          return child;
        },
      },
      getElementById(id: string) {
        return stylesById.get(id) ?? null;
      },
      createTextNode(data: string) {
        const node = {
          nodeType: 3,
          data,
          parentNode: null as Element | null,
        };
        return node as unknown as Text;
      },
      createElement(tag: string) {
        const children: Array<{ data: string; parentNode: Element | null }> = [];
        const el = {
          tagName: tag.toUpperCase(),
          id: "",
          get textContent() {
            return children.map((c) => c.data).join("");
          },
          set textContent(v: string) {
            for (const c of children) {
              c.parentNode = null;
            }
            children.length = 0;
            if (v.length > 0) {
              children.push({ data: v, parentNode: el as unknown as Element });
            }
          },
          appendChild(child: { data: string; parentNode: Element | null }) {
            if (child.parentNode !== null && child.parentNode !== (el as unknown as Element)) {
              child.parentNode.removeChild(child as unknown as Node);
            }
            if (!children.includes(child)) {
              children.push(child);
            }
            child.parentNode = el as unknown as Element;
            return child;
          },
          removeChild(child: { data: string; parentNode: Element | null }) {
            const idx = children.indexOf(child);
            if (idx >= 0) {
              children.splice(idx, 1);
            }
            child.parentNode = null;
            return child;
          },
          remove() {
            stylesById.delete(el.id);
            const idx = headChildren.indexOf(el as unknown as Element);
            if (idx >= 0) {
              headChildren.splice(idx, 1);
            }
          },
        };
        return el as unknown as Element;
      },
    } as unknown as Document;
  }

  let textContentValue = "";
  let innerHtmlValue = "";
  const element = {
    style: { color: "", backgroundColor: "" },
    ownerDocument: doc,
    get firstChild() {
      return textContentValue.length > 0 ? textNode : null;
    },
    get textContent() {
      return textContentValue;
    },
    set textContent(v: string) {
      textContentValue = v;
      textNode.textContent = v;
    },
    get innerHTML() {
      return innerHtmlValue;
    },
    set innerHTML(v: string) {
      innerHtmlValue = v;
    },
  } as unknown as Element;

  return { element, headChildren, doc };
}

afterEach(() => {
  Reflect.deleteProperty(globalThis, "CSS");
  Reflect.deleteProperty(globalThis, "Highlight");
  Reflect.deleteProperty(globalThis, "StaticRange");
});

describe("@victor-software-house/nishiki/highlight", () => {
  test("groups tokens by (fg_rgba, bg_rgba, style_flags) and emits CSS rules", () => {
    const tokens = new Uint32Array([
      0,
      2,
      0xbb9af7ff,
      STYLE_FLAG_BOLD,
      0,
      2,
      3,
      0,
      0,
      0,
      3,
      7,
      0x7aa2f7ff,
      STYLE_FLAG_UNDERLINE | STYLE_FLAG_STRIKETHROUGH | STYLE_FLAG_ITALIC,
      0x283457ff,
      8,
      10,
      0xbb9af7ff,
      STYLE_FLAG_BOLD,
      0,
    ]);

    const groups = groupTokensForHighlights(tokens, 4, "fn main fn");
    expect(groups).toHaveLength(2);
    expect(groups[0]?.name).toBe(highlightGroupName(0xbb9af7ff, STYLE_FLAG_BOLD));
    expect(groups[0]?.ranges).toEqual([
      { start: 0, end: 2 },
      { start: 8, end: 10 },
    ]);
    expect(groups[1]?.bgColor).toBe("#283457");

    const css = buildHighlightStylesheet(groups);
    expect(css).toContain("::highlight(nk-hl-bb9af7ff-2){color:#bb9af7;font-weight:700}");
    const expectedRule =
      "::highlight(nk-hl-7aa2f7ff-d-283457ff)" +
      "{color:#7aa2f7;background-color:#283457;" +
      "text-decoration:underline line-through;font-style:italic}";
    expect(css).toContain(expectedRule);
  });

  test("isolates multiple highlightElement calls and preserves diff highlights on clear", () => {
    const registry = new Map<string, FakeHighlight>();
    registry.set("nk-diff-0-bb9af7ff-2", new FakeHighlight());
    Object.assign(globalThis, {
      CSS: { highlights: registry },
      Highlight: FakeHighlight,
      StaticRange: FakeStaticRange,
    });

    const mock = createMockWasm();
    const hl = new NishikiHighlighter(new NishikiWasmBridge(mock.exports));
    const first = makeFakeElement();
    const second = makeFakeElement({ doc: first.doc, headChildren: first.headChildren });

    const r1 = highlightElement(first.element, "fn main", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
      document: first.doc,
    });
    const r2 = highlightElement(second.element, "let value", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
      document: first.doc,
    });

    expect(r1.mode).toBe("css-highlight");
    expect(r2.mode).toBe("css-highlight");
    expect(r1.highlightNames[0]).not.toBe(r2.highlightNames[0]);
    expect(first.headChildren).toHaveLength(2);
    expect(registry.size).toBe(5);

    // Re-highlighting with only prefix preserves existing styleElementId without orphaning.
    highlightElement(first.element, "fn main", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
      prefix: "nk-hl-custom",
      document: first.doc,
    });
    expect(first.headChildren).toHaveLength(2);

    // disposeHighlightedElement removes only that element's highlights and <style>.
    disposeHighlightedElement(first.element, first.doc);
    expect(first.headChildren).toHaveLength(1);
    expect(registry.has("nk-diff-0-bb9af7ff-2")).toBe(true);

    const cleared = clearHighlights();
    expect(cleared).toBe(2);
    expect(registry.has("nk-diff-0-bb9af7ff-2")).toBe(true);
  });

  test("shared custom prefix and styleElementId stay isolated and dispose uses recorded doc", () => {
    const registry = new Map<string, FakeHighlight>();
    Object.assign(globalThis, {
      CSS: { highlights: registry },
      Highlight: FakeHighlight,
      StaticRange: FakeStaticRange,
    });

    const mock = createMockWasm();
    const hl = new NishikiHighlighter(new NishikiWasmBridge(mock.exports));
    const first = makeFakeElement();
    const second = makeFakeElement({ doc: first.doc, headChildren: first.headChildren });
    const other = makeFakeElement();

    const r1 = highlightElement(first.element, "fn main", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
      prefix: "custom",
      styleElementId: "shared-style",
      document: first.doc,
    });
    const r2 = highlightElement(second.element, "let value", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
      prefix: "custom",
      styleElementId: "shared-style",
      document: first.doc,
    });

    expect(r1.highlightNames[0]).not.toBe(r2.highlightNames[0]);
    expect(first.headChildren).toHaveLength(1);
    const styleEl = first.headChildren[0];
    expect(styleEl?.textContent).toContain(r1.highlightNames[0] ?? "");
    expect(styleEl?.textContent).toContain(r2.highlightNames[0] ?? "");

    // Re-highlighting with identical CSS skips style mutations; external removal restores all owners.
    const before = styleEl?.textContent;
    highlightElement(first.element, "fn main", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
      prefix: "custom",
      styleElementId: "shared-style",
      document: first.doc,
    });
    expect(styleEl?.textContent).toBe(before);

    styleEl?.remove();
    expect(first.headChildren).toHaveLength(0);
    highlightElement(first.element, "fn main", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
      prefix: "custom",
      styleElementId: "shared-style",
      document: first.doc,
    });
    expect(first.headChildren).toHaveLength(1);
    const restored = first.headChildren[0];
    expect(restored?.textContent).toContain(r1.highlightNames[0] ?? "");
    expect(restored?.textContent).toContain(r2.highlightNames[0] ?? "");

    // Disposing first with a mismatched doc still cleans up rules in first.doc.
    disposeHighlightedElement(first.element, other.doc);
    expect(first.headChildren).toHaveLength(1);
    expect(restored?.textContent).not.toContain(r1.highlightNames[0] ?? "");
    expect(restored?.textContent).toContain(r2.highlightNames[0] ?? "");

    disposeHighlightedElement(second.element);
    expect(first.headChildren).toHaveLength(0);
    expect(registry.size).toBe(0);
  });

  test("highlightElement falls back to codeToHtml when CSS.highlights is unavailable", () => {
    const mock = createMockWasm();
    const hl = new NishikiHighlighter(new NishikiWasmBridge(mock.exports));
    const { element } = makeFakeElement();

    const result = highlightElement(element, "fn main", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
    });

    expect(result.mode).toBe("html-fallback");
    expect(element.innerHTML).toContain('class="shiki"');
    expect(clearHighlights()).toBe(0);
  });
});
