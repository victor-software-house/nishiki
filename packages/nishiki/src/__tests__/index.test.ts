import { describe, expect, test } from "bun:test";
import {
  COMPILED_LANGUAGES,
  getLanguageInfo,
  isCompiledLanguage,
  normalizeGrammarJson,
} from "../grammars.ts";
import {
  codeToHtml,
  codeToTokens,
  createHighlighter,
  detectLanguage,
  registerGrammar,
  registerTheme,
  setDefaultHighlighter,
} from "../index.ts";
import { BUNDLED_THEMES, getThemeInfo, isBundledTheme, normalizeThemeJson } from "../themes.ts";
import { CUSTOM_ID_BASE, NishikiWasmBridge } from "../wasm.ts";
import { createMockWasm } from "./mock-wasm.ts";

describe("@victor-software-house/nishiki core API", () => {
  test("createHighlighter + codeToTokens decodes multibyte lines accurately", async () => {
    const mock = createMockWasm();
    const bridge = new NishikiWasmBridge(mock.exports);
    const hl = await createHighlighter({ wasm: bridge });

    const code = `fn 🦀\nlet x`;
    const result = codeToTokens(code, { lang: "rust", theme: "tokyo-night", highlighter: hl });

    expect(result.fg).toBe("#c0caf5");
    expect(result.bg).toBe("#1a1b26");
    expect(result.lines).toHaveLength(2);
    expect(result.tokens).toBe(result.lines);
    expect(result.lines[0]?.map((t) => t.content)).toEqual(["fn", " ", "🦀"]);
    expect(result.lines[0]?.[2]?.offset).toBe(3);
    expect(result.lines[0]?.[2]?.byteStart).toBe(3);
    expect(result.lines[0]?.[2]?.byteEnd).toBe(7);
    expect(result.lines[0]?.[2]?.bgColor).toBe("#283457");
    expect(result.lines[0]?.[2]?.hasBg).toBe(true);
    expect(result.lines[1]?.map((t) => t.content)).toEqual(["let", " ", "x"]);

    setDefaultHighlighter(undefined);
  });

  test("codeToHtml and detectLanguage work through highlighter", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });

    const html = codeToHtml("let a = 1 < 2;", { lang: "rust", theme: "tokyo-night" });
    expect(html).toContain("&lt;");
    expect(html).toContain('class="shiki"');

    // Highlighting with alias "ts" must not pollute canonical detectLanguage("app.ts").
    hl.codeToHtml("const x = 1;", { lang: "ts", theme: "tokyo-night" });

    expect(detectLanguage("main.rs", "fn main() {}")).toBe("rust");
    expect(detectLanguage("app.ts", "const x = 1;")).toBe("typescript");
    expect(detectLanguage("schema.cue", "package demo")).toBe("cue");
    expect(detectLanguage("script.nu", "def main [] {}")).toBe("nushell");
    expect(detectLanguage(undefined, "#!/usr/bin/env python3")).toBe("python");
    expect(detectLanguage("unknown.bin", "???")).toBeUndefined();

    setDefaultHighlighter(undefined);
  });

  test("registerTheme and registerGrammar support JSON objects", async () => {
    const mock = createMockWasm();
    const hl = await createHighlighter({ wasm: new NishikiWasmBridge(mock.exports) });

    const themeId = registerTheme("my-theme", { name: "my-theme", tokenColors: [] }, hl);
    expect(themeId).toBe(CUSTOM_ID_BASE);

    const langId = registerGrammar("my-lang", { scopeName: "source.my-lang", patterns: [] }, hl);
    expect(langId).toBe(CUSTOM_ID_BASE);

    setDefaultHighlighter(undefined);
  });

  test("theme and grammar metadata helpers validate inputs", () => {
    expect(BUNDLED_THEMES.length).toBe(64);
    expect(isBundledTheme("Tokyo-Night")).toBe(true);
    expect(getThemeInfo("github-light")?.appearance).toBe("light");
    expect(getThemeInfo("tokyo-night")?.appearance).toBe("dark");
    expect(getThemeInfo("nonexistent")).toBeUndefined();
    expect(() => normalizeThemeJson("   ")).toThrow();

    expect(COMPILED_LANGUAGES.length).toBe(85);
    expect(isCompiledLanguage("git-commit")).toBe(true);
    expect(isCompiledLanguage("git-rebase")).toBe(true);
    expect(isCompiledLanguage("Rust")).toBe(true);
    expect(isCompiledLanguage("csv")).toBe(true);
    expect(isCompiledLanguage("cue")).toBe(true);
    expect(isCompiledLanguage("dotenv")).toBe(true);
    expect(isCompiledLanguage("env")).toBe(true);
    expect(getLanguageInfo("env")).toEqual({ id: "dotenv", tier: "compiled" });
    expect(isCompiledLanguage("json5")).toBe(true);
    expect(isCompiledLanguage("kdl")).toBe(true);
    expect(isCompiledLanguage("log")).toBe(true);
    expect(isCompiledLanguage("tsv")).toBe(true);
    expect(getLanguageInfo("tsv")).toEqual({ id: "tsv", tier: "compiled" });
    expect(isCompiledLanguage("nushell")).toBe(true);
    expect(isCompiledLanguage("ssh-config")).toBe(true);
    expect(isCompiledLanguage("systemd")).toBe(true);
    expect(isCompiledLanguage("docker")).toBe(true);
    expect(isCompiledLanguage("dockerfile")).toBe(true);
    expect(getLanguageInfo("dockerfile")).toEqual({ id: "docker", tier: "compiled" });
    expect(isCompiledLanguage("shellscript")).toBe(true);
    expect(isCompiledLanguage("shell")).toBe(true);
    expect(getLanguageInfo("shell")).toEqual({ id: "shellscript", tier: "compiled" });
    expect(isCompiledLanguage("jsonc")).toBe(true);
    expect(isCompiledLanguage("jsonl")).toBe(true);
    expect(getLanguageInfo("typescript")).toEqual({ id: "typescript", tier: "compiled" });
    expect(() => normalizeGrammarJson({ patterns: [] })).toThrow(/scopeName/);
  });
});
