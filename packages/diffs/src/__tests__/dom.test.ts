import { afterEach, describe, expect, test } from "bun:test";
import { NishikiHighlighter } from "@victor-software-house/nishiki";
import { NishikiWasmBridge } from "@victor-software-house/nishiki/wasm";
import { createMockWasm } from "../../../nishiki/src/__tests__/mock-wasm.ts";
import { mountDiff, renderDiffToHtml } from "../dom.ts";
import { diffLines } from "../index.ts";
import { DiffWasmBridge } from "../wasm.ts";

class FakeStaticRange {
  readonly startContainer: Node;
  readonly startOffset: number;
  readonly endContainer: Node;
  readonly endOffset: number;
  constructor(init: {
    startContainer: Node;
    startOffset: number;
    endContainer: Node;
    endOffset: number;
  }) {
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

function makeFakeDoc(): {
  readonly doc: Document;
  readonly stylesById: Map<string, Element>;
} {
  const stylesById = new Map<string, Element>();
  const doc = {
    head: {
      appendChild(el: Element) {
        stylesById.set(el.id, el);
        return el;
      },
    },
    getElementById(id: string) {
      return stylesById.get(id) ?? null;
    },
    createElement(tag: string) {
      const el = {
        tagName: tag.toUpperCase(),
        id: "",
        textContent: "",
        remove() {
          stylesById.delete(el.id);
        },
      };
      return el as unknown as Element;
    },
  } as unknown as Document;

  return { doc, stylesById };
}

function makeFakeCell(side: "old" | "new", lineNum: number, childNodes: readonly Node[]): Element {
  return {
    getAttribute(name: string) {
      if (name === "data-diff-side") {
        return side;
      }
      if (name === "data-diff-line") {
        return String(lineNum);
      }
      return null;
    },
    childNodes,
  } as unknown as Element;
}

afterEach(() => {
  Reflect.deleteProperty(globalThis, "CSS");
  Reflect.deleteProperty(globalThis, "Highlight");
  Reflect.deleteProperty(globalThis, "StaticRange");
});

describe("@victor-software-house/diffs/dom", () => {
  test("renderDiffToHtml renders unified and split diff HTML with marks, hunks, and moves", () => {
    const mock = createMockWasm();
    const bridge = new DiffWasmBridge(mock.exports);
    const result = diffLines(`let a = 1;\n<old>`, `let a = 1;\n<new>`, {
      bridge,
      detectMoves: true,
    });

    const unified = renderDiffToHtml(result, { mode: "unified" });
    expect(unified).toContain("nk-diff-unified");
    expect(unified).toContain("@@ -1,2 +1,2 @@");
    expect(unified).toContain('<mark class="nk-diff-mark">&lt;old&gt;</mark>');
    expect(unified).toContain('<mark class="nk-diff-mark">&lt;new&gt;</mark>');

    const split = renderDiffToHtml(result, { mode: "split" });
    expect(split).toContain("nk-diff-split");
    expect(split).toContain('data-row-index="0"');
    expect(split).toContain('data-row-index="1"');
  });

  test("renderDiffToHtml emits split hunk headers for pure-insert diffs", () => {
    const mock = createMockWasm();
    const bridge = new DiffWasmBridge(mock.exports);
    const result = diffLines("", "added line", { bridge });

    const split = renderDiffToHtml(result, { mode: "split" });
    expect(split).toContain("@@ -1,0 +1,1 @@");
    expect(split).toContain("added line");
  });

  test("renderDiffToHtml supports visibleRange virtualized windowing", () => {
    const mock = createMockWasm();
    const bridge = new DiffWasmBridge(mock.exports);
    const sample = `l1
l2
l3
l4`;
    const result = diffLines(sample, sample, { bridge });

    const sliced = renderDiffToHtml(result, {
      mode: "unified",
      visibleRange: { startRow: 1, endRow: 3 },
    });
    expect(sliced).toContain('data-row-index="1"');
    expect(sliced).toContain('data-row-index="2"');
    expect(sliced).not.toContain('data-row-index="0"');
    expect(sliced).not.toContain('data-row-index="3"');
  });

  test("mountDiff isolates multiple mounts, clears visibleRange, and walks mark nodes", () => {
    const registry = new Map<string, FakeHighlight>();
    Object.assign(globalThis, {
      CSS: { highlights: registry },
      Highlight: FakeHighlight,
      StaticRange: FakeStaticRange,
    });

    const mock = createMockWasm();
    const bridge = new NishikiWasmBridge(mock.exports);
    const highlighter = new NishikiHighlighter(bridge);
    const result = diffLines(`fn alpha\nfn beta`, `fn alpha\nfn beta`, { bridge });
    const { doc, stylesById } = makeFakeDoc();

    const markText = { nodeType: 3, textContent: "alpha" } as unknown as Node;
    const markEl = {
      nodeType: 1,
      getAttribute: () => null,
      childNodes: [markText],
    } as unknown as Node;
    const badgeEl = {
      nodeType: 1,
      getAttribute: (name: string) => (name === "data-diff-move-badge" ? "1" : null),
      childNodes: [{ nodeType: 3, textContent: "moved" } as unknown as Node],
    } as unknown as Node;

    const makeContainer = (): Element => {
      let html = "";
      return {
        ownerDocument: doc,
        get innerHTML() {
          return html;
        },
        set innerHTML(v: string) {
          html = v;
        },
        querySelectorAll() {
          return [
            makeFakeCell("new", 1, [
              { nodeType: 3, textContent: "fn " } as unknown as Node,
              markEl,
              badgeEl,
            ]),
          ] as unknown as NodeListOf<Element>;
        },
      } as unknown as Element;
    };

    const containerA = makeContainer();
    const containerB = makeContainer();

    const mountA = mountDiff(containerA, result, {
      mode: "unified",
      highlighter,
      lang: "rust",
      theme: "tokyo-night",
      visibleRange: { startRow: 0, endRow: 1 },
      document: doc,
    });
    const mountB = mountDiff(containerB, result, {
      mode: "unified",
      highlighter,
      lang: "rust",
      theme: "tokyo-night",
      document: doc,
    });

    expect(mountA.rowCount).toBe(2);
    expect(mountA.highlightMode).toBe("css-highlight");
    expect(mountB.highlightMode).toBe("css-highlight");
    // Both mounts have distinct namespaces (2 highlight groups each = 4 total).
    expect(registry.size).toBe(4);
    expect(stylesById.size).toBe(2);

    // Passing undefined clears the initial visibleRange window without re-tokenizing.
    const callsBeforeScroll = mock.highlightTokensCalls;
    expect(containerA.innerHTML).not.toContain('data-row-index="1"');
    mountA.updateVisibleRange(undefined);
    expect(mock.highlightTokensCalls).toBe(callsBeforeScroll);
    expect(containerA.innerHTML).toContain('data-row-index="0"');
    expect(containerA.innerHTML).toContain('data-row-index="1"');

    // Destroying mountA must leave mountB's highlights and style element intact.
    mountA.destroy();
    expect(containerA.innerHTML).toBe("");
    expect(registry.size).toBe(2);
    expect(stylesById.size).toBe(1);

    mountB.destroy();
    expect(registry.size).toBe(0);
    expect(stylesById.size).toBe(0);
  });
});
