import { afterEach, describe, expect, test } from "bun:test";
import { Window } from "happy-dom";
import {
  buildHighlightStylesheet,
  clearHighlights,
  disposeHighlightedElement,
  groupTokensForHighlights,
  highlightElement,
  highlightGroupName,
} from "@/highlight.ts";
import { NishikiHighlighter } from "@/index.ts";
import {
  NishikiWasmBridge,
  STYLE_FLAG_BOLD,
  STYLE_FLAG_ITALIC,
  STYLE_FLAG_STRIKETHROUGH,
  STYLE_FLAG_UNDERLINE,
} from "@/wasm.ts";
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
  readonly ranges: Array<unknown> = [];
  add(range: unknown): this {
    this.ranges.push(range);
    return this;
  }
}

function createTestDocument(): Document {
  const win = new Window();
  Object.assign(globalThis, { document: win.document });
  return globalThis.document;
}

function makeTestElement(doc: Document = createTestDocument()): {
  readonly element: Element;
  readonly doc: Document;
} {
  const element = doc.createElement("pre");
  doc.body.append(element);
  return { element, doc };
}

afterEach(() => {
  Reflect.deleteProperty(globalThis, "CSS");
  Reflect.deleteProperty(globalThis, "Highlight");
  Reflect.deleteProperty(globalThis, "StaticRange");
  Reflect.deleteProperty(globalThis, "document");
});

describe("@victor-software-house/nishiki/highlight", () => {
  test("groups tokens by (fg_rgba, bg_rgba, style_flags) and emits CSS rules", () => {
    const tokens = new Uint32Array([
      0,
      2,
      0xbb_9a_f7_ff,
      STYLE_FLAG_BOLD,
      0,
      2,
      3,
      0,
      0,
      0,
      3,
      7,
      0x7a_a2_f7_ff,
      STYLE_FLAG_UNDERLINE | STYLE_FLAG_STRIKETHROUGH | STYLE_FLAG_ITALIC,
      0x28_34_57_ff,
      8,
      10,
      0xbb_9a_f7_ff,
      STYLE_FLAG_BOLD,
      0,
    ]);

    const groups = groupTokensForHighlights(tokens, 4, "fn main fn");
    expect(groups).toHaveLength(2);
    expect(groups[0]?.name).toBe(highlightGroupName(0xbb_9a_f7_ff, STYLE_FLAG_BOLD));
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
    const first = makeTestElement();
    const second = makeTestElement(first.doc);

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
    expect(first.doc.head.children).toHaveLength(2);
    expect(registry.size).toBe(5);

    // Re-highlighting with only prefix preserves existing styleElementId without orphaning.
    highlightElement(first.element, "fn main", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
      prefix: "nk-hl-custom",
      document: first.doc,
    });
    expect(first.doc.head.children).toHaveLength(2);

    // disposeHighlightedElement removes only that element's highlights and <style>.
    disposeHighlightedElement(first.element, first.doc);
    expect(first.doc.head.children).toHaveLength(1);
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
    const first = makeTestElement();
    const second = makeTestElement(first.doc);
    const otherDoc = first.doc.implementation.createHTMLDocument("other");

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
    expect(first.doc.head.children).toHaveLength(1);
    const styleEl = first.doc.head.children[0];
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
    expect(first.doc.head.children).toHaveLength(0);
    highlightElement(first.element, "fn main", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
      prefix: "custom",
      styleElementId: "shared-style",
      document: first.doc,
    });
    expect(first.doc.head.children).toHaveLength(1);
    const restored = first.doc.head.children[0];
    expect(restored?.textContent).toContain(r1.highlightNames[0] ?? "");
    expect(restored?.textContent).toContain(r2.highlightNames[0] ?? "");

    // Disposing first with a mismatched doc still cleans up rules in first.doc.
    disposeHighlightedElement(first.element, otherDoc);
    expect(first.doc.head.children).toHaveLength(1);
    expect(restored?.textContent).not.toContain(r1.highlightNames[0] ?? "");
    expect(restored?.textContent).toContain(r2.highlightNames[0] ?? "");

    disposeHighlightedElement(second.element);
    expect(first.doc.head.children).toHaveLength(0);
    expect(registry.size).toBe(0);
  });

  test("highlightElement falls back to codeToHtml when CSS.highlights is unavailable", () => {
    const mock = createMockWasm();
    const hl = new NishikiHighlighter(new NishikiWasmBridge(mock.exports));
    const { element } = makeTestElement();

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
