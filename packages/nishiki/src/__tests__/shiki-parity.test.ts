import { afterEach, describe, expect, test } from "bun:test";
import {
  addClassToHast,
  codeToAnsi,
  codeToHast,
  codeToHtml,
  createHighlighter,
  hastToHtml,
  setDefaultHighlighter,
  tokensToAnsi,
} from "@/index.ts";
import type { HastElement, NishikiTransformer, TokensResult } from "@/index.ts";
import {
  NishikiWasmBridge,
  STYLE_FLAG_BOLD,
  STYLE_FLAG_ITALIC,
  STYLE_FLAG_STRIKETHROUGH,
  STYLE_FLAG_UNDERLINE,
} from "@/wasm.ts";
import { createMockWasm } from "./mock-wasm.ts";

afterEach(() => {
  setDefaultHighlighter(undefined);
});

describe("Shiki v4 parity: codeToHast", () => {
  test("produces Shiki-compatible HAST structure and serializes cleanly", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });

    const hast = codeToHast("fn main\nlet x", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
    });

    expect(hast.type).toBe("root");
    expect(hast.children).toHaveLength(1);

    const pre = hast.children[0];
    expect(pre?.type).toBe("element");
    if (pre?.type !== "element") {
      throw new Error("expected pre element");
    }
    expect(pre.tagName).toBe("pre");
    expect(pre.properties["class"]).toBe("shiki tokyo-night");
    expect(pre.properties["style"]).toBe("background-color:#1a1b26;color:#c0caf5");
    expect(pre.properties["tabindex"]).toBe("0");

    const codeEl = pre.children[0];
    expect(codeEl?.type).toBe("element");
    if (codeEl?.type !== "element") {
      throw new Error("expected code element");
    }
    expect(codeEl.tagName).toBe("code");
    // Two lines separated by a newline text node.
    expect(codeEl.children).toHaveLength(3);
    expect(codeEl.children[1]).toEqual({ type: "text", value: "\n" });

    const firstLine = codeEl.children[0];
    expect(firstLine?.type).toBe("element");
    if (firstLine?.type !== "element") {
      throw new Error("expected line element");
    }
    expect(firstLine.tagName).toBe("span");
    expect(firstLine.properties["class"]).toBe("line");
    expect(firstLine.children).toHaveLength(3);

    const firstToken = firstLine.children[0];
    expect(firstToken?.type).toBe("element");
    if (firstToken?.type !== "element") {
      throw new Error("expected token span");
    }
    expect(firstToken.properties["style"]).toBe("color:#bb9af7;font-weight:bold");
    expect(firstToken.children).toEqual([{ type: "text", value: "fn" }]);

    const html = hastToHtml(hast);
    expect(html).toContain('<pre class="shiki tokyo-night"');
    expect(html).toContain('style="color:#bb9af7;font-weight:bold">fn</span>');
    expect(html).toContain(
      'style="color:#7aa2f7;background-color:#283457;font-style:italic">main</span>',
    );
  });

  test("respects rootStyle: false and tabindex: false", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });

    const html = hl.codeToHtml("fn main", {
      lang: "rust",
      theme: "tokyo-night",
      rootStyle: false,
      tabindex: false,
    });

    expect(html).toStartWith('<pre class="shiki tokyo-night"><code>');
    expect(html).not.toContain("tabindex=");
  });
});

describe("Shiki v4 parity: transformers", () => {
  test("executes preprocess, tokens, span, line, code, pre, root, and postprocess hooks", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });
    const hookOrder: Array<string> = [];
    const seenCols: Array<number> = [];

    const transformer: NishikiTransformer = {
      name: "test-parity",
      preprocess(code) {
        hookOrder.push("preprocess");
        return code.trim();
      },
      tokens(lines) {
        hookOrder.push("tokens");
        return lines;
      },
      span(node, line, col) {
        if (line === 1) {
          seenCols.push(col);
        }
        node.properties["data-pos"] = `${line}:${col}`;
      },
      line(node, line) {
        hookOrder.push(`line:${line}`);
        this.addClassToHast(node, ["numbered-line", `line-${line}`]);
        node.properties["data-line"] = line;
      },
      code(node) {
        hookOrder.push("code");
        node.properties["data-lang"] = this.options.lang;
      },
      pre(node) {
        hookOrder.push("pre");
        this.addClassToHast(node, "custom-pre");
      },
      root(node) {
        hookOrder.push("root");
        return node;
      },
      postprocess(html) {
        hookOrder.push("postprocess");
        return `<!--wrapped-->${html}`;
      },
    };

    const html = codeToHtml("  fn main\nlet x  ", {
      lang: "rust",
      theme: "tokyo-night",
      transformers: [transformer],
      highlighter: hl,
    });

    expect(hookOrder).toEqual([
      "preprocess",
      "tokens",
      "line:1",
      "line:2",
      "code",
      "pre",
      "root",
      "postprocess",
    ]);
    expect(seenCols).toEqual([0, 2, 3]);
    expect(html).toStartWith("<!--wrapped-->");
    expect(html).toContain('class="shiki tokyo-night custom-pre"');
    expect(html).toContain('<code data-lang="rust">');
    expect(html).toContain('class="line numbered-line line-1" data-line="1"');
    expect(html).toContain('data-pos="1:0"');
    expect(html).toContain('data-pos="1:3"');
  });

  test("addClassToHast deduplicates classes cleanly", () => {
    const el: HastElement = {
      type: "element",
      tagName: "span",
      properties: { class: "line highlighted" },
      children: [],
    };
    addClassToHast(el, ["highlighted", "added"]);
    addClassToHast(el, "added extra");
    expect(el.properties["class"]).toBe("line highlighted added extra");
  });
});

describe("Shiki v4 parity: dual-theme and multi-theme CSS variables", () => {
  test("emits default light theme inline plus --shiki-dark CSS variables", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });

    const html = hl.codeToHtml("fn main", {
      lang: "rust",
      themes: {
        light: "github-light",
        dark: "github-dark",
      },
    });

    expect(html).toContain('class="shiki shiki-themes github-light github-dark"');
    expect(html).toContain(
      'style="background-color:#ffffff;color:#24292e;--shiki-dark:#e1e4e8;--shiki-dark-bg:#24292e"',
    );
    expect(html).toContain(
      'style="color:#d73a49;font-weight:bold;--shiki-dark:#f97583;--shiki-dark-font-weight:bold">fn</span>',
    );
    expect(html).toContain(
      "--shiki-dark:#79b8ff;--shiki-dark-bg:#2b3137;--shiki-dark-font-style:italic",
    );
  });

  test("supports defaultColor: 'light-dark()' with CSS light-dark() function", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });

    const html = hl.codeToHtml("fn main", {
      lang: "rust",
      themes: {
        light: "github-light",
        dark: "github-dark",
      },
      defaultColor: "light-dark()",
    });

    expect(html).toContain(
      'style="background-color:light-dark(#ffffff,#24292e);color:light-dark(#24292e,#e1e4e8)"',
    );
    expect(html).toContain('style="color:light-dark(#d73a49,#f97583);font-weight:bold">fn</span>');
    expect(html).toContain(
      'style="color:light-dark(#005cc5,#79b8ff);background-color:light-dark(#f1f8ff,#2b3137);font-style:italic">main</span>',
    );
  });

  test("supports defaultColor: false with custom cssVariablePrefix", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });

    const html = hl.codeToHtml("fn main", {
      lang: "rust",
      themes: {
        light: "github-light",
        dark: "github-dark",
      },
      defaultColor: false,
      cssVariablePrefix: "--nk-",
    });

    expect(html).toContain("--nk-light:#24292e;--nk-light-bg:#ffffff");
    expect(html).toContain("--nk-dark:#e1e4e8;--nk-dark-bg:#24292e");
    expect(html).toContain("--nk-light:#d73a49");
    expect(html).toContain("--nk-dark:#f97583");
    expect(html).not.toContain("background-color:");
  });

  test("validates multi-theme configuration errors", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });

    expect(() => hl.codeToHast("fn main", { lang: "rust", themes: {} })).toThrow(
      /At least one theme/,
    );
    expect(() =>
      hl.codeToHast("fn main", {
        lang: "rust",
        themes: { light: "github-light" },
        defaultColor: "light-dark()",
      }),
    ).toThrow(/requires a "dark" theme/);
    expect(() =>
      hl.codeToHast("fn main", {
        lang: "rust",
        themes: { light: "github-light" },
        defaultColor: "sepia",
      }),
    ).toThrow(/Unknown defaultColor theme key/);
  });
});

describe("Shiki v4 parity: codeToAnsi", () => {
  test("emits 24-bit truecolor ANSI escape sequences with style flags", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });

    const ansi = codeToAnsi("fn main\nlet x", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
    });

    const lines = ansi.split("\n");
    expect(lines).toHaveLength(2);
    // `#bb9af7` => rgb(187, 154, 247) + bold
    expect(lines[0]).toContain("\u001b[38;2;187;154;247m\u001b[1mfn\u001b[0m");
    // Unstyled space emits plain space without escapes.
    expect(lines[0]).toContain("\u001b[0m \u001b[38;2;122;162;247m");
    // `#7aa2f7` => rgb(122, 162, 247), bg `#283457` => rgb(40, 52, 87), italic
    expect(lines[0]).toContain(
      "\u001b[38;2;122;162;247m\u001b[48;2;40;52;87m\u001b[3mmain\u001b[0m",
    );

    const noBg = hl.codeToAnsi("fn main", {
      lang: "rust",
      theme: "tokyo-night",
      includeBackground: false,
    });
    expect(noBg).not.toContain("\u001b[48;2;");
    expect(noBg).toContain("\u001b[38;2;122;162;247m\u001b[3mmain\u001b[0m");
  });

  test("emits underline and strikethrough ANSI codes from tokensToAnsi", () => {
    const synthetic: TokensResult = {
      fg: "#ffffff",
      bg: "#000000",
      themeName: "synthetic",
      lang: "text",
      tokens: [],
      lines: [
        [
          {
            content: "deprecated",
            offset: 0,
            byteStart: 0,
            byteEnd: 10,
            color: "#ff5555",
            fgRgba: 0xff_55_55_ff,
            bgRgba: 0,
            fontStyle:
              STYLE_FLAG_BOLD | STYLE_FLAG_ITALIC | STYLE_FLAG_UNDERLINE | STYLE_FLAG_STRIKETHROUGH,
            hasBg: false,
          },
        ],
      ],
    };

    const out = tokensToAnsi(synthetic);
    expect(out).toBe(
      "\u001b[38;2;255;85;85m\u001b[1m\u001b[3m\u001b[4m\u001b[9mdeprecated\u001b[0m",
    );
  });
});
