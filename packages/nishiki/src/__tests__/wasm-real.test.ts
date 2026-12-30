import { afterEach, beforeAll, describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { Window } from "happy-dom";
import {
  buildHighlightStylesheet,
  disposeHighlightedElement,
  groupTokensForHighlights,
  highlightElement,
} from "@/highlight.ts";
import {
  codeToAnsi,
  codeToHast,
  codeToHtml,
  codeToTokens,
  createHighlighter,
  detectLanguage,
  hastToHtml,
  setDefaultHighlighter,
  tokensToAnsi,
} from "@/index.ts";
import type { NishikiHighlighter, NishikiTransformer } from "@/index.ts";
import {
  DIFF_FLAG_INCLUDE_EOF_FLAGS,
  DIFF_LINE_FLAG_NEW_MISSING_NEWLINE,
  DIFF_LINE_FLAG_OLD_MISSING_NEWLINE,
  DIFF_LINE_OP_MASK,
  DIFF_LINE_STRIDE,
  DIFF_SPAN_STRIDE,
  loadWasm,
} from "@/wasm.ts";

function resolveRealWasmPath(): string | undefined {
  const envPath = process.env["NISHIKI_WASM_PATH"];
  if (envPath === undefined || envPath.length === 0) {
    return undefined;
  }
  return existsSync(envPath) ? envPath : undefined;
}

const REQUIRE_REAL_WASM = process.env["NISHIKI_REQUIRE_REAL_WASM"] === "1";
const WASM_PATH = resolveRealWasmPath();

if (REQUIRE_REAL_WASM && WASM_PATH === undefined) {
  const configured = process.env["NISHIKI_WASM_PATH"];
  const reason =
    configured !== undefined && configured.length > 0
      ? `configured NISHIKI_WASM_PATH does not exist: ${configured}`
      : "NISHIKI_WASM_PATH is not set";
  throw new Error(
    `NISHIKI_REQUIRE_REAL_WASM=1 is set, but ${reason}. Run \`mise run build:sdk-wasm\` and set NISHIKI_WASM_PATH.`,
  );
}

interface RecordedStaticRange {
  readonly startContainer: Node;
  readonly startOffset: number;
  readonly endContainer: Node;
  readonly endOffset: number;
}

class FakeStaticRange implements RecordedStaticRange {
  readonly startContainer: Node;
  readonly startOffset: number;
  readonly endContainer: Node;
  readonly endOffset: number;

  constructor(init: RecordedStaticRange) {
    this.startContainer = init.startContainer;
    this.startOffset = init.startOffset;
    this.endContainer = init.endContainer;
    this.endOffset = init.endOffset;
  }
}

class FakeHighlight {
  readonly ranges: Array<RecordedStaticRange> = [];
  add(range: RecordedStaticRange): this {
    this.ranges.push(range);
    return this;
  }
}

describe.skipIf(WASM_PATH === undefined)("real nishiki-sdk-wasm end-to-end", () => {
  let highlighter: NishikiHighlighter;

  beforeAll(async () => {
    if (WASM_PATH === undefined) {
      return;
    }
    const bytes = new Uint8Array(readFileSync(WASM_PATH));
    const bridge = await loadWasm(bytes);
    expect(bridge.hasHighlight()).toBe(true);
    expect(bridge.hasDiff()).toBe(true);
    highlighter = await createHighlighter({ wasm: bridge });
  });

  afterEach(() => {
    setDefaultHighlighter(undefined);
    Reflect.deleteProperty(globalThis, "CSS");
    Reflect.deleteProperty(globalThis, "Highlight");
    Reflect.deleteProperty(globalThis, "StaticRange");
    Reflect.deleteProperty(globalThis, "document");
  });

  test("loadWasm + createHighlighter resolves real languages and detects filenames", () => {
    expect(detectLanguage("main.rs", "fn main() {}", highlighter)).toBe("rust");
    expect(detectLanguage("app.ts", "export const x: number = 1;", highlighter)).toBe("typescript");
  });

  test("codeToTokens returns real Rust and TypeScript tokens, colors, and byte offsets", () => {
    const rustCode = `fn main() {
    let msg = "🦀 hi";
}`;
    const rust = codeToTokens(rustCode, {
      lang: "rust",
      theme: "tokyo-night",
      highlighter,
    });

    expect(rust.lines).toHaveLength(3);
    expect(rust.fg).toMatch(/^#[0-9a-f]{6}$/);
    expect(rust.bg).toMatch(/^#[0-9a-f]{6}$/);

    const fnToken = rust.lines[0]?.find((t) => t.content === "fn");
    expect(fnToken).toBeDefined();
    expect(fnToken?.byteStart).toBe(0);
    expect(fnToken?.byteEnd).toBe(2);
    expect(fnToken?.offset).toBe(0);
    expect(fnToken?.color).toMatch(/^#[0-9a-f]{6}/);

    const rustReconstructed = rust.lines
      .map((line) => line.map((t) => t.content).join(""))
      .join("\n");
    expect(rustReconstructed).toBe(rustCode);

    // Multibyte emoji in line 2 verifies byteEnd - byteStart > UTF-16 length.
    const emojiToken = rust.lines[1]?.find((t) => t.content.includes("🦀"));
    expect(emojiToken).toBeDefined();
    if (emojiToken !== undefined) {
      expect(emojiToken.byteEnd - emojiToken.byteStart).toBeGreaterThan(emojiToken.content.length);
      expect(rustCode.slice(emojiToken.offset, emojiToken.offset + emojiToken.content.length)).toBe(
        emojiToken.content,
      );
    }

    const tsCode = "export const count: number = 42;";
    const ts = codeToTokens(tsCode, {
      lang: "typescript",
      theme: "github-dark",
      highlighter,
    });

    expect(ts.lines).toHaveLength(1);
    const constToken = ts.lines[0]?.find((t) => t.content === "const");
    expect(constToken).toBeDefined();
    expect(constToken?.color).toMatch(/^#[0-9a-f]{6}/);
    expect(ts.lines[0]?.map((t) => t.content).join("")).toBe(tsCode);
  });

  test("codeToHtml supports single theme, dual theme CSS vars, light-dark(), and transformers", () => {
    const code = "const x = 1;\n";

    const single = codeToHtml(code, {
      lang: "typescript",
      theme: "github-dark",
      highlighter,
    });
    expect(single).toContain('class="shiki');
    expect(single).toContain("<pre ");
    expect(single).toContain("<code>");
    expect(single).toContain("const");

    const dual = codeToHtml(code, {
      lang: "typescript",
      themes: { light: "github-light", dark: "github-dark" },
      highlighter,
    });
    expect(dual).toContain("shiki-themes");
    expect(dual).toContain("--shiki-dark:");
    expect(dual).toContain("--shiki-dark-bg:");

    const lightDark = codeToHtml(code, {
      lang: "typescript",
      themes: { light: "github-light", dark: "github-dark" },
      defaultColor: "light-dark()",
      highlighter,
    });
    expect(lightDark).toContain("light-dark(");

    const addAttr: NishikiTransformer = {
      name: "test-marker",
      pre(node) {
        node.properties["data-nishiki-e2e"] = "ok";
      },
      line(node, line) {
        node.properties["data-line"] = String(line);
      },
    };
    const transformed = codeToHtml(code, {
      lang: "typescript",
      theme: "github-dark",
      transformers: [addAttr],
      highlighter,
    });
    expect(transformed).toContain('data-nishiki-e2e="ok"');
    expect(transformed).toContain('data-line="1"');
  });

  test("codeToHast + hastToHtml renders valid HAST matching single-theme HTML structure", () => {
    const code = "fn add(a: i32, b: i32) -> i32 { a + b }";
    const root = codeToHast(code, {
      lang: "rust",
      theme: "tokyo-night",
      highlighter,
    });

    expect(root.type).toBe("root");
    expect(root.children).toHaveLength(1);
    const pre = root.children[0];
    expect(pre?.type).toBe("element");
    if (pre?.type === "element") {
      expect(pre.tagName).toBe("pre");
    }

    const fromHast = hastToHtml(root);
    expect(fromHast).toContain('<pre class="shiki tokyo-night"');
    expect(fromHast).toContain('<span class="line">');
    expect(fromHast).toContain("fn</span>");
    expect(fromHast).toContain("add</span>");
    expect(fromHast).toContain("-&gt;</span>");
    expect(fromHast).toEndWith("</code></pre>");
  });

  test("codeToAnsi and tokensToAnsi emit 24-bit truecolor ANSI escapes", () => {
    const code = "const greeting = 'hello';";
    const ansi = codeToAnsi(code, {
      lang: "typescript",
      theme: "tokyo-night",
      highlighter,
    });
    const tokens = codeToTokens(code, {
      lang: "typescript",
      theme: "tokyo-night",
      highlighter,
    });
    const fromTokens = tokensToAnsi(tokens);

    expect(ansi).toBe(fromTokens);
    expect(ansi).toContain("\u001b[38;2;");
    expect(ansi).toContain("\u001b[0m");
    expect(ansi).toContain("greeting");
  });

  test("groupTokensForHighlights and highlightElement convert UTF-8 offsets to UTF-16 ranges", () => {
    const code = 'let icon = "🦀";\nlet next = 1;';
    const bridge = highlighter.getBridge();
    const langId = highlighter.resolveLangId("rust");
    const themeId = highlighter.resolveThemeId("tokyo-night");
    const raw = bridge.highlightTokensRaw(langId, themeId, code);

    const groups = groupTokensForHighlights(raw.tokens, raw.tokenCount, code);
    expect(groups.length).toBeGreaterThan(0);

    // Every UTF-16 range must stay in bounds and slice cleanly from the JS string.
    const nextIdx = code.indexOf("next");
    let matchedNext = false;
    for (const group of groups) {
      for (const range of group.ranges) {
        expect(range.start).toBeGreaterThanOrEqual(0);
        expect(range.end).toBeGreaterThan(range.start);
        expect(range.end).toBeLessThanOrEqual(code.length);
        if (range.start === nextIdx && code.slice(range.start, range.end) === "next") {
          matchedNext = true;
        }
      }
    }
    // `next` sits after the 4-byte / 2-UTF-16-code-unit emoji, proving UTF-8 -> UTF-16 mapping.
    expect(matchedNext).toBe(true);

    const css = buildHighlightStylesheet(groups);
    expect(css).toContain("::highlight(nk-hl-");

    const registry = new Map<string, FakeHighlight>();
    const win = new Window();
    Object.assign(globalThis, {
      CSS: { highlights: registry },
      Highlight: FakeHighlight,
      StaticRange: FakeStaticRange,
      document: win.document,
    });

    const el = globalThis.document.createElement("pre");
    globalThis.document.body.append(el);
    const result = highlightElement(el, code, {
      lang: "rust",
      theme: "tokyo-night",
      highlighter,
      document: globalThis.document,
    });

    expect(result.mode).toBe("css-highlight");
    expect(result.groupCount).toBe(groups.length);
    expect(result.rangeCount).toBeGreaterThan(0);
    expect(el.textContent).toBe(code);
    expect(el.children).toHaveLength(0);

    disposeHighlightedElement(el, globalThis.document);
    expect(registry.size).toBe(0);
  });

  test("trailing newline parity holds between native codeToHtml and HAST codeToHtml", () => {
    const noopTransformer: NishikiTransformer = { name: "noop" };

    const twoLinesWithTrailing = `let a = 1;
let b = 2;
`;
    const oneLineWithTrailing = `fn main() {}
`;
    for (const sample of ["fn main() {}", oneLineWithTrailing, twoLinesWithTrailing]) {
      const nativeHtml = codeToHtml(sample, {
        lang: "rust",
        theme: "tokyo-night",
        highlighter,
      });
      const hastHtml = codeToHtml(sample, {
        lang: "rust",
        theme: "tokyo-night",
        transformers: [noopTransformer],
        highlighter,
      });
      const directHastHtml = hastToHtml(
        codeToHast(sample, {
          lang: "rust",
          theme: "tokyo-night",
          highlighter,
        }),
      );

      expect(directHastHtml).toBe(hastHtml);

      const expectedSuffix = sample.endsWith("\n")
        ? "</span>\n</code></pre>"
        : "</span></code></pre>";
      expect(nativeHtml.endsWith(expectedSuffix)).toBe(true);
      expect(hastHtml.endsWith(expectedSuffix)).toBe(true);

      const nativeLineCount = nativeHtml.split('<span class="line">').length - 1;
      const hastLineCount = hastHtml.split('<span class="line">').length - 1;
      expect(hastLineCount).toBe(nativeLineCount);
    }
  });

  test("diffLinesRaw encodes per-side EOF missing-newline flags when opted in", () => {
    const bridge = highlighter.getBridge();

    const compat = bridge.diffLinesRaw("alpha", "alpha\n", 0, 3);
    expect(compat.lineCount).toBe(2);
    expect(compat.lines[0]).toBe(1);
    expect(compat.lines[DIFF_LINE_STRIDE]).toBe(2);

    const oldMissing = bridge.diffLinesRaw("alpha", "alpha\n", DIFF_FLAG_INCLUDE_EOF_FLAGS, 3);
    expect(oldMissing.lineCount).toBe(2);
    const delWord = oldMissing.lines[0] ?? 0;
    const insWord = oldMissing.lines[DIFF_LINE_STRIDE] ?? 0;
    expect(delWord & DIFF_LINE_OP_MASK).toBe(1);
    expect((delWord & DIFF_LINE_FLAG_OLD_MISSING_NEWLINE) !== 0).toBe(true);
    expect((delWord & DIFF_LINE_FLAG_NEW_MISSING_NEWLINE) !== 0).toBe(false);
    expect(insWord & DIFF_LINE_OP_MASK).toBe(2);
    expect((insWord & DIFF_LINE_FLAG_OLD_MISSING_NEWLINE) !== 0).toBe(false);
    expect((insWord & DIFF_LINE_FLAG_NEW_MISSING_NEWLINE) !== 0).toBe(false);

    const newMissing = bridge.diffLinesRaw("alpha\n", "alpha", DIFF_FLAG_INCLUDE_EOF_FLAGS, 3);
    expect(newMissing.lineCount).toBe(2);
    const delWord2 = newMissing.lines[0] ?? 0;
    const insWord2 = newMissing.lines[DIFF_LINE_STRIDE] ?? 0;
    expect((delWord2 & DIFF_LINE_FLAG_OLD_MISSING_NEWLINE) !== 0).toBe(false);
    expect((insWord2 & DIFF_LINE_FLAG_NEW_MISSING_NEWLINE) !== 0).toBe(true);

    const bothMissing = bridge.diffLinesRaw("same", "same", DIFF_FLAG_INCLUDE_EOF_FLAGS, 3);
    expect(bothMissing.lineCount).toBe(1);
    const eqWord = bothMissing.lines[0] ?? 0;
    expect(eqWord & DIFF_LINE_OP_MASK).toBe(0);
    expect((eqWord & DIFF_LINE_FLAG_OLD_MISSING_NEWLINE) !== 0).toBe(true);
    expect((eqWord & DIFF_LINE_FLAG_NEW_MISSING_NEWLINE) !== 0).toBe(true);
  });

  test("diffLinesWithLangRaw snaps intraline spans to real Rust and TypeScript syntax tokens", () => {
    const bridge = highlighter.getBridge();
    expect(bridge.hasDiffWithLang()).toBe(true);

    const rustId = highlighter.resolveLangId("rust");
    const rustOld = "let foo_bar = compute(alpha);\n";
    const rustNew = "let foo_baz = compute(alpha);\n";
    const rustDiff = bridge.diffLinesWithLangRaw(rustOld, rustNew, rustId, 0, 3);
    expect(rustDiff.lineCount).toBe(2);

    const delSpanIdx = (rustDiff.lines[5] ?? 0) * DIFF_SPAN_STRIDE;
    const delSpanCount = rustDiff.lines[6] ?? 0;
    expect(delSpanCount).toBe(1);
    expect(
      rustOld.slice(rustDiff.spans[delSpanIdx] ?? 0, rustDiff.spans[delSpanIdx + 1] ?? 0),
    ).toBe("foo_bar");

    const insBase = DIFF_LINE_STRIDE;
    const insSpanIdx = (rustDiff.lines[insBase + 5] ?? 0) * DIFF_SPAN_STRIDE;
    const insSpanCount = rustDiff.lines[insBase + 6] ?? 0;
    expect(insSpanCount).toBe(1);
    expect(
      rustNew.slice(rustDiff.spans[insSpanIdx] ?? 0, rustDiff.spans[insSpanIdx + 1] ?? 0),
    ).toBe("foo_baz");

    const tsId = highlighter.resolveLangId("typescript");
    const tsOld = "const foo_bar = compute(alpha);\n";
    const tsNew = "const foo_baz = compute(alpha);\n";
    const tsDiff = bridge.diffLinesWithLangRaw(tsOld, tsNew, tsId, 0, 3);
    expect(tsDiff.lineCount).toBe(2);

    const tsDelIdx = (tsDiff.lines[5] ?? 0) * DIFF_SPAN_STRIDE;
    expect(tsOld.slice(tsDiff.spans[tsDelIdx] ?? 0, tsDiff.spans[tsDelIdx + 1] ?? 0)).toBe(
      "foo_bar",
    );
    const tsInsIdx = (tsDiff.lines[DIFF_LINE_STRIDE + 5] ?? 0) * DIFF_SPAN_STRIDE;
    expect(tsNew.slice(tsDiff.spans[tsInsIdx] ?? 0, tsDiff.spans[tsInsIdx + 1] ?? 0)).toBe(
      "foo_baz",
    );
  });
});
