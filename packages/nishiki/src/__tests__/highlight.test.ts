import { afterEach, describe, expect, test } from "bun:test";
import {
  buildHighlightStylesheet,
  clearHighlights,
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
  readonly ranges: unknown[];
  constructor(...ranges: unknown[]) {
    this.ranges = ranges;
  }
}

function makeFakeElement(): {
  readonly element: Element;
  readonly headChildren: Element[];
  readonly doc: Document;
} {
  const textNode = { nodeType: 3, textContent: "" } as unknown as Node;
  const headChildren: Element[] = [];
  const stylesById = new Map<string, Element>();

  const doc = {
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
    createElement(tag: string) {
      return { tagName: tag.toUpperCase(), id: "", textContent: "" } as unknown as Element;
    },
  } as unknown as Document;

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
  test("groups tokens by (fg_rgba, style_flags) and builds minimal CSS rules", () => {
    const tokens = new Uint32Array([
      0,
      2,
      0xbb9af7ff,
      STYLE_FLAG_BOLD,
      2,
      3,
      0,
      0,
      3,
      7,
      0x7aa2f7ff,
      STYLE_FLAG_UNDERLINE | STYLE_FLAG_STRIKETHROUGH | STYLE_FLAG_ITALIC,
      8,
      10,
      0xbb9af7ff,
      STYLE_FLAG_BOLD,
    ]);

    const groups = groupTokensForHighlights(tokens, 4, "fn main fn");
    expect(groups).toHaveLength(2);
    expect(groups[0]?.name).toBe(highlightGroupName(0xbb9af7ff, STYLE_FLAG_BOLD));
    expect(groups[0]?.ranges).toEqual([
      { start: 0, end: 2 },
      { start: 8, end: 10 },
    ]);

    const css = buildHighlightStylesheet(groups);
    expect(css).toContain("::highlight(nk-bb9af7ff-2){color:#bb9af7;font-weight:700}");
    const expectedRule =
      "::highlight(nk-7aa2f7ff-d)" +
      "{color:#7aa2f7;text-decoration:underline line-through;font-style:italic}";
    expect(css).toContain(expectedRule);
  });

  test("highlightElement registers StaticRanges on CSS.highlights with zero span nodes", () => {
    const registry = new Map<string, FakeHighlight>();
    Object.assign(globalThis, {
      CSS: { highlights: registry },
      Highlight: FakeHighlight,
      StaticRange: FakeStaticRange,
    });

    const mock = createMockWasm();
    const hl = new NishikiHighlighter(new NishikiWasmBridge(mock.exports));
    const { element, headChildren, doc } = makeFakeElement();

    const result = highlightElement(element, "fn main", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
      document: doc,
    });

    expect(result.mode).toBe("css-highlight");
    expect(result.groupCount).toBe(2);
    expect(result.rangeCount).toBe(2);
    expect(element.textContent).toBe("fn main");
    expect(element.innerHTML).toBe("");
    expect(registry.size).toBe(2);
    expect(headChildren).toHaveLength(1);
    expect(headChildren[0]?.textContent).toContain("::highlight(nk-");

    const cleared = clearHighlights("nk-");
    expect(cleared).toBe(2);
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
