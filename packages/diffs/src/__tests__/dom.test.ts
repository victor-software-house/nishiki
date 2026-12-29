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
  readonly ranges: unknown[];
  constructor(...ranges: unknown[]) {
    this.ranges = ranges;
  }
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

  test("mountDiff applies CSS Custom Highlight API and updates visibleRange cleanly", () => {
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
        return { tagName: tag.toUpperCase(), id: "", textContent: "" } as unknown as Element;
      },
    } as unknown as Document;

    let html = "";
    const container = {
      ownerDocument: doc,
      get innerHTML() {
        return html;
      },
      set innerHTML(v: string) {
        html = v;
      },
      querySelectorAll() {
        return [
          {
            firstChild: { nodeType: 3, textContent: "fn alpha" } as unknown as Node,
          },
        ] as unknown as NodeListOf<Element>;
      },
    } as unknown as Element;

    const mounted = mountDiff(container, result, {
      mode: "unified",
      highlighter,
      lang: "rust",
      theme: "tokyo-night",
      visibleRange: { startRow: 0, endRow: 1 },
      document: doc,
    });

    expect(mounted.rowCount).toBe(2);
    expect(mounted.highlightMode).toBe("css-highlight");
    expect(registry.size).toBe(2);
    expect(container.innerHTML).toContain('data-row-index="0"');
    expect(container.innerHTML).not.toContain('data-row-index="1"');

    mounted.updateVisibleRange({ startRow: 1, endRow: 2 });
    expect(container.innerHTML).toContain('data-row-index="1"');
    expect(container.innerHTML).not.toContain('data-row-index="0"');

    mounted.destroy();
    expect(registry.size).toBe(0);
    expect(container.innerHTML).toBe("");
  });
});
