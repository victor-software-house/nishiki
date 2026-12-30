import { afterEach, describe, expect, test } from "bun:test";
import { resolveMultiTheme } from "@/dual-theme.ts";
import {
  codeToAnsi,
  codeToHast,
  codeToHtml,
  createHighlighter,
  hastToHtml,
  registerTheme,
  setDefaultHighlighter,
  tokensToAnsi,
} from "@/index.ts";
import type { NishikiTransformer, ThemedToken, TokensResult } from "@/index.ts";
import { normalizeThemeJson } from "@/themes.ts";
import { NishikiWasmBridge, STYLE_FLAG_BOLD } from "@/wasm.ts";
import { createMockWasm } from "./mock-wasm.ts";

afterEach(() => {
  setDefaultHighlighter(undefined);
});

describe("Shiki v4 parity regressions", () => {
  test("tokens transformer preserves multi-theme styles when returning a new array or mutating in place", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });

    const syntheticToken: ThemedToken = {
      content: "!",
      offset: 99,
      byteStart: 99,
      byteEnd: 100,
      color: "#123456",
      fgRgba: 0x12_34_56_ff,
      bgRgba: 0,
      fontStyle: 0,
      hasBg: false,
    };

    // Case 1: returning a new array with reordered tokens + an inserted synthetic token.
    const returnNewArray: NishikiTransformer = {
      name: "return-new-array",
      tokens(lines) {
        return lines.map((line) => [...line.toReversed(), syntheticToken]);
      },
    };

    const htmlReturned = codeToHtml("fn main", {
      lang: "rust",
      themes: { light: "github-light", dark: "github-dark" },
      transformers: [returnNewArray],
      highlighter: hl,
    });

    const expectedMainStyle = [
      "color:#005cc5",
      "background-color:#f1f8ff",
      "font-style:italic",
      "--shiki-dark:#79b8ff",
      "--shiki-dark-bg:#2b3137",
      "--shiki-dark-font-style:italic",
    ].join(";");
    const expectedMainSpan = `style="${expectedMainStyle}">main</span>`;

    // Existing tokens keep their exact multi-theme CSS variable styles after reordering.
    expect(htmlReturned).toContain(expectedMainSpan);
    expect(htmlReturned).toContain(
      'style="color:#d73a49;font-weight:bold;--shiki-dark:#f97583;--shiki-dark-font-weight:bold">fn</span>',
    );
    // Synthetic token falls back to single-theme inline style.
    expect(htmlReturned).toContain('style="color:#123456">!</span>');

    // Case 2: mutating and splicing in place.
    const mutateInPlace: NishikiTransformer = {
      name: "mutate-in-place",
      tokens(lines) {
        const firstLine = lines[0];
        if (firstLine !== undefined) {
          firstLine.splice(1, 1);
          firstLine.reverse();
          firstLine.push(syntheticToken);
        }
      },
    };

    const htmlMutated = hl.codeToHtml("fn main", {
      lang: "rust",
      themes: { light: "github-light", dark: "github-dark" },
      transformers: [mutateInPlace],
    });

    expect(htmlMutated).toContain(expectedMainSpan);
    expect(htmlMutated).toContain(
      'style="color:#d73a49;font-weight:bold;--shiki-dark:#f97583;--shiki-dark-font-weight:bold">fn</span>',
    );
    expect(htmlMutated).toContain('style="color:#123456">!</span>');
  });

  test("split dual-theme tokens compute exact UTF-8 byteStart and byteEnd for multibyte Unicode", () => {
    const lightLine: Array<ThemedToken> = [
      {
        content: "a🦀b",
        offset: 0,
        byteStart: 0,
        byteEnd: 6,
        color: "#111111",
        fgRgba: 0x11_11_11_ff,
        bgRgba: 0,
        fontStyle: 0,
        hasBg: false,
      },
    ];
    const darkLine: Array<ThemedToken> = [
      {
        content: "a",
        offset: 0,
        byteStart: 0,
        byteEnd: 1,
        color: "#aaaaaa",
        fgRgba: 0xaa_aa_aa_ff,
        bgRgba: 0,
        fontStyle: 0,
        hasBg: false,
      },
      {
        content: "🦀",
        offset: 1,
        byteStart: 1,
        byteEnd: 5,
        color: "#bbbbbb",
        fgRgba: 0xbb_bb_bb_ff,
        bgRgba: 0,
        fontStyle: STYLE_FLAG_BOLD,
        hasBg: false,
      },
      {
        content: "b",
        offset: 3,
        byteStart: 5,
        byteEnd: 6,
        color: "#cccccc",
        fgRgba: 0xcc_cc_cc_ff,
        bgRgba: 0,
        fontStyle: 0,
        hasBg: false,
      },
    ];

    const fakeTokenize = (_code: string, lang: string, theme: string): TokensResult => ({
      lang,
      themeName: theme,
      fg: theme === "light" ? "#000000" : "#ffffff",
      bg: theme === "light" ? "#ffffff" : "#000000",
      tokens: [theme === "light" ? lightLine : darkLine],
      lines: [theme === "light" ? lightLine : darkLine],
    });

    const resolved = resolveMultiTheme(
      "a🦀b",
      { lang: "text", themes: { light: "light", dark: "dark" } },
      fakeTokenize,
    );

    const splitLine = resolved.primaryTokens[0];
    expect(splitLine).toHaveLength(3);
    expect(
      splitLine?.map((tok) => ({
        content: tok.content,
        offset: tok.offset,
        byteStart: tok.byteStart,
        byteEnd: tok.byteEnd,
      })),
    ).toEqual([
      { content: "a", offset: 0, byteStart: 0, byteEnd: 1 },
      { content: "🦀", offset: 1, byteStart: 1, byteEnd: 5 },
      { content: "b", offset: 3, byteStart: 5, byteEnd: 6 },
    ]);
  });

  test("preserves trailing newline across codeToHast, codeToHtml HAST path, and ANSI", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });

    const hast = codeToHast("fn main\n", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
    });
    const pre = hast.children[0];
    expect(pre?.type).toBe("element");
    if (pre?.type !== "element") {
      throw new Error("expected pre");
    }
    const codeEl = pre.children[0];
    expect(codeEl?.type).toBe("element");
    if (codeEl?.type !== "element") {
      throw new Error("expected code");
    }
    expect(codeEl.children).toHaveLength(2);
    expect(codeEl.children[1]).toEqual({ type: "text", value: "\n" });
    expect(hastToHtml(hast)).toEndWith("</span>\n</code></pre>");

    const dualHtml = hl.codeToHtml("fn main\n", {
      lang: "rust",
      themes: { light: "github-light", dark: "github-dark" },
    });
    expect(dualHtml).toEndWith("</span>\n</code></pre>");

    const ansi = codeToAnsi("fn main\n", {
      lang: "rust",
      theme: "tokyo-night",
      highlighter: hl,
    });
    expect(ansi).toEndWith("\n");

    const syntheticTokens = hl.codeToTokens("fn main\n", {
      lang: "rust",
      theme: "tokyo-night",
    });
    expect(syntheticTokens.trailingNewline).toBe(true);
    expect(tokensToAnsi(syntheticTokens)).toEndWith("\n");
    expect(tokensToAnsi(syntheticTokens, { trailingNewline: false })).not.toEndWith("\n");
  });

  test("ThemeInput accepts imported JSON objects with string type without casts", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });

    const importedTheme: {
      readonly name: string;
      readonly type: string;
      readonly colors: Readonly<Record<string, string>>;
      readonly tokenColors: ReadonlyArray<{
        readonly scope: string;
        readonly settings: { readonly foreground: string };
      }>;
    } = {
      name: "imported-theme",
      type: "hc-black",
      colors: { "editor.background": "#000000" },
      tokenColors: [{ scope: "keyword", settings: { foreground: "#ff00ff" } }],
    };

    const json = normalizeThemeJson(importedTheme);
    expect(json).toContain('"type":"hc-black"');
    expect(registerTheme("imported-theme", importedTheme, hl)).toBeGreaterThan(0);
  });
});
