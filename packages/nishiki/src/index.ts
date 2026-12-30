/**
 * `@victor-software-house/nishiki`: Shiki v4 replacement API backed by
 * zero-copy `nishiki-sdk-wasm` linear memory.
 */

import { tokensToAnsi } from "./ansi.ts";
import { normalizeGrammarJson } from "./grammars.ts";
import type { CustomGrammarRegistration, GrammarInput } from "./grammars.ts";
import { addClassToHast, applyPostprocess, buildHast, hastToHtml } from "./hast.ts";
import { normalizeThemeJson } from "./themes.ts";
import type { CustomThemeRegistration, ThemeInput } from "./themes.ts";
import type {
  CodeToAnsiOptions,
  CodeToHastOptions,
  CodeToHtmlOptions,
  CodeToTokensOptions,
  HastChild,
  HastElement,
  HastProperties,
  HastPropertyValue,
  HastRoot,
  HastText,
  MultiThemeOptions,
  NishikiTransformer,
  NishikiTransformerContext,
  SingleThemeOptions,
  ThemedToken,
  ThemeOptions,
  TokensResult,
} from "./types.ts";
import {
  buildUtf8ToUtf16Map,
  byteOffsetToUtf16,
  loadWasm,
  NishikiWasmBridge,
  rgbaToCssHex,
  STYLE_FLAG_HAS_BG,
  TOKEN_STRIDE,
} from "./wasm.ts";
import type { WasmSource } from "./wasm.ts";

export { addClassToHast, hastToHtml, tokensToAnsi };
export type {
  CodeToAnsiOptions,
  CodeToHastOptions,
  CodeToHtmlOptions,
  CodeToTokensOptions,
  HastChild,
  HastElement,
  HastProperties,
  HastPropertyValue,
  HastRoot,
  HastText,
  MultiThemeOptions,
  NishikiTransformer,
  NishikiTransformerContext,
  SingleThemeOptions,
  ThemedToken,
  ThemeOptions,
  TokensResult,
};

/** Options for `createHighlighter`. */
export interface CreateHighlighterOptions {
  readonly wasm: WasmSource | NishikiWasmBridge;
  readonly wasmImports?: WebAssembly.Imports;
  readonly themes?: ReadonlyArray<CustomThemeRegistration>;
  readonly grammars?: ReadonlyArray<CustomGrammarRegistration>;
}

/**
 * Stateful highlighter wrapping a `NishikiWasmBridge` with Shiki v4 ergonomics.
 */
export class NishikiHighlighter {
  readonly #bridge: NishikiWasmBridge;
  readonly #langNameById = new Map<number, string>();

  constructor(bridge: NishikiWasmBridge) {
    this.#bridge = bridge;
  }

  /** Returns the underlying zero-copy WebAssembly bridge. */
  getBridge(): NishikiWasmBridge {
    return this.#bridge;
  }

  /** Resolves a language name to its numeric ID or throws. */
  resolveLangId(lang: string): number {
    const id = this.#bridge.langId(lang);
    if (id === undefined) {
      throw new Error(`Unknown nishiki language: "${lang}"`);
    }
    return id;
  }

  /** Resolves a theme name to its numeric ID or throws. */
  resolveThemeId(theme: string): number {
    const id = this.#bridge.themeId(theme);
    if (id === undefined) {
      throw new Error(`Unknown nishiki theme: "${theme}"`);
    }
    return id;
  }

  /** Registers a custom TextMate theme JSON string or object. */
  registerTheme(name: string, json: string | ThemeInput): number {
    return this.#bridge.registerTheme(name, normalizeThemeJson(json));
  }

  /** Registers a custom TextMate grammar JSON string or object. */
  registerGrammar(name: string, json: string | GrammarInput): number {
    const id = this.#bridge.registerGrammar(name, normalizeGrammarJson(json));
    this.#langNameById.set(id, name);
    return id;
  }

  /** Detects the canonical language ID from optional `filename` and `content`. */
  detectLanguage(filename: string | undefined, content: string): string | undefined {
    const id = this.#bridge.detectLangId(filename, content);
    if (id === undefined) {
      return undefined;
    }
    const existing = this.#langNameById.get(id);
    if (existing !== undefined) {
      return existing;
    }
    const resolved = this.#bridge.langName(id);
    if (resolved !== undefined) {
      this.#langNameById.set(id, resolved);
    }
    return resolved;
  }

  /**
   * Tokenizes and styles `code`, decoding directly from zero-copy `Uint32Array`
   * views over `nishiki-sdk-wasm` linear memory.
   */
  codeToTokens(code: string, options: CodeToTokensOptions): TokensResult {
    const langId = this.resolveLangId(options.lang);
    const themeId = this.resolveThemeId(options.theme);
    const colors = this.#bridge.themeColors(themeId);
    const raw = this.#bridge.highlightTokensRaw(langId, themeId, code);
    const fg = colors?.fg ?? "#000000";
    const bg = colors?.bg ?? "#ffffff";

    const lines: Array<Array<ThemedToken>> = [];
    for (let i = 0; i < raw.lineCount; i += 1) {
      lines.push([]);
    }
    if (raw.lineCount === 0 && code.length === 0) {
      return {
        tokens: lines,
        lines,
        fg,
        bg,
        themeName: options.theme,
        lang: options.lang,
        trailingNewline: false,
      };
    }

    const utf16Map = buildUtf8ToUtf16Map(code);
    let lineIdx = 0;

    for (let t = 0; t < raw.tokenCount; t += 1) {
      const base = t * TOKEN_STRIDE;
      const byteStart = raw.tokens[base] ?? 0;
      const byteEnd = raw.tokens[base + 1] ?? byteStart;
      const fgRgba = (raw.tokens[base + 2] ?? 0) >>> 0;
      const styleFlags = (raw.tokens[base + 3] ?? 0) >>> 0;
      const bgRgba = (raw.tokens[base + 4] ?? 0) >>> 0;

      while (
        lineIdx + 1 < raw.lineCount &&
        byteStart >= (raw.lineOffsets[lineIdx + 1] ?? Number.MAX_SAFE_INTEGER)
      ) {
        lineIdx += 1;
      }

      const utf16Start = byteOffsetToUtf16(byteStart, utf16Map, code.length);
      const utf16End = byteOffsetToUtf16(byteEnd, utf16Map, code.length);
      const content = code.slice(utf16Start, utf16End);
      const fontStyle = styleFlags & ~STYLE_FLAG_HAS_BG;
      const hasBg = bgRgba !== 0 || (styleFlags & STYLE_FLAG_HAS_BG) !== 0;

      const token: ThemedToken = {
        content,
        offset: utf16Start,
        byteStart,
        byteEnd,
        ...(fgRgba !== 0 ? { color: rgbaToCssHex(fgRgba) } : null),
        ...(bgRgba !== 0 ? { bgColor: rgbaToCssHex(bgRgba) } : null),
        fgRgba,
        bgRgba,
        fontStyle,
        hasBg,
      };

      const lineBucket = lines[lineIdx];
      if (lineBucket !== undefined) {
        lineBucket.push(token);
      }
    }

    return {
      tokens: lines,
      lines,
      fg,
      bg,
      themeName: options.theme,
      lang: options.lang,
      trailingNewline: code.endsWith("\n"),
    };
  }

  /**
   * Renders `code` into a Shiki v4-compatible HAST tree, supporting dual/multi
   * themes and `transformers`.
   */
  codeToHast(code: string, options: CodeToHastOptions): HastRoot {
    const { root } = buildHast(code, options, (src, lang, theme) =>
      this.codeToTokens(src, { lang, theme }),
    );
    return root;
  }

  /**
   * Renders `code` to Shiki-compatible HTML, supporting single theme,
   * dual/multi-theme CSS variables (`themes` + `defaultColor`), and
   * `transformers`.
   */
  codeToHtml(code: string, options: CodeToHtmlOptions): string {
    const hasTransformers = options.transformers !== undefined && options.transformers.length > 0;
    if (
      options.themes === undefined &&
      !hasTransformers &&
      options.rootStyle === undefined &&
      options.tabindex === undefined
    ) {
      const langId = this.resolveLangId(options.lang);
      const themeId = this.resolveThemeId(options.theme);
      return this.#bridge.highlightHtml(langId, themeId, code);
    }

    const { root, context } = buildHast(code, options, (src, lang, theme) =>
      this.codeToTokens(src, { lang, theme }),
    );
    const html = hastToHtml(root);
    return applyPostprocess(html, options, context);
  }

  /** Renders `code` to 24-bit truecolor ANSI escape sequences. */
  codeToAnsi(code: string, options: CodeToAnsiOptions): string {
    const result = this.codeToTokens(code, { lang: options.lang, theme: options.theme });
    return tokensToAnsi(
      result,
      options.includeBackground !== undefined
        ? { includeBackground: options.includeBackground }
        : undefined,
    );
  }
}

let defaultHighlighter: NishikiHighlighter | undefined;

/** Sets or clears the default highlighter used by top-level shorthand helpers. */
export function setDefaultHighlighter(highlighter: NishikiHighlighter | undefined): void {
  defaultHighlighter = highlighter;
}

function requireHighlighter(provided: NishikiHighlighter | undefined): NishikiHighlighter {
  const active = provided ?? defaultHighlighter;
  if (active === undefined) {
    throw new Error(
      "No nishiki highlighter configured. Call createHighlighter() or pass { highlighter }.",
    );
  }
  return active;
}

/**
 * Creates a `NishikiHighlighter` from a wasm source or existing bridge and
 * optionally registers custom themes and grammars.
 */
export async function createHighlighter(
  options: CreateHighlighterOptions,
): Promise<NishikiHighlighter> {
  const bridge =
    // oxlint-disable-next-line @nkzw/no-instanceof -- runtime brand check for NishikiWasmBridge
    options.wasm instanceof NishikiWasmBridge
      ? options.wasm
      : await loadWasm(options.wasm, options.wasmImports);
  const highlighter = new NishikiHighlighter(bridge);

  if (options.themes !== undefined) {
    for (const entry of options.themes) {
      highlighter.registerTheme(entry.name, entry.theme);
    }
  }
  if (options.grammars !== undefined) {
    for (const entry of options.grammars) {
      highlighter.registerGrammar(entry.name, entry.grammar);
    }
  }

  defaultHighlighter = highlighter;
  return highlighter;
}

/** Shiki v4 shorthand for tokenizing `code`. */
export function codeToTokens(
  code: string,
  options: CodeToTokensOptions & { readonly highlighter?: NishikiHighlighter },
): TokensResult {
  return requireHighlighter(options.highlighter).codeToTokens(code, options);
}

/** Shiki v4 shorthand for rendering `code` to a HAST tree. */
export function codeToHast(
  code: string,
  options: CodeToHastOptions & { readonly highlighter?: NishikiHighlighter },
): HastRoot {
  return requireHighlighter(options.highlighter).codeToHast(code, options);
}

/** Shiki v4 shorthand for rendering `code` to HTML. */
export function codeToHtml(
  code: string,
  options: CodeToHtmlOptions & { readonly highlighter?: NishikiHighlighter },
): string {
  return requireHighlighter(options.highlighter).codeToHtml(code, options);
}

/** Shiki v4 shorthand for rendering `code` to 24-bit ANSI escape sequences. */
export function codeToAnsi(
  code: string,
  options: CodeToAnsiOptions & { readonly highlighter?: NishikiHighlighter },
): string {
  return requireHighlighter(options.highlighter).codeToAnsi(code, options);
}

/** Shorthand for detecting the language of `filename` and `content`. */
export function detectLanguage(
  filename: string | undefined,
  content: string,
  highlighter?: NishikiHighlighter,
): string | undefined {
  return requireHighlighter(highlighter).detectLanguage(filename, content);
}

/** Shorthand for registering a custom TextMate theme JSON string or object. */
export function registerTheme(
  name: string,
  json: string | ThemeInput,
  highlighter?: NishikiHighlighter,
): number {
  return requireHighlighter(highlighter).registerTheme(name, json);
}

/** Shorthand for registering a custom TextMate grammar JSON string or object. */
export function registerGrammar(
  name: string,
  json: string | GrammarInput,
  highlighter?: NishikiHighlighter,
): number {
  return requireHighlighter(highlighter).registerGrammar(name, json);
}
