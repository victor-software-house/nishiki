/**
 * Zero-copy WebAssembly linear-memory bridge for `nishiki-sdk-wasm`.
 */

/** Binary ABI version expected from `nk_abi_version()`. */
export const ABI_VERSION = 4;

/** Sentinel ID returned when a language, theme, or registration fails. */
export const NOT_FOUND = 0xff_ff_ff_ff;

/** Base ID assigned to custom runtime-registered themes and grammars. */
export const CUSTOM_ID_BASE = 0x80_00_00_00;

/**
 * Number of `u32` words per token record:
 * `[byte_start, byte_end, fg_rgba, style_flags, bg_rgba]`.
 */
export const TOKEN_STRIDE = 5;

/**
 * Number of `u32` words per diff line record:
 * `[op_and_flags, old_line, new_line, byte_start, byte_len, span_start_idx,
 * span_count, old_byte_start, old_byte_len]`.
 *
 * `op_and_flags` stores the op code (`0` = equal, `1` = delete, `2` = insert)
 * in bits `0..2` (`DIFF_LINE_OP_MASK`), `DIFF_LINE_FLAG_OLD_MISSING_NEWLINE`
 * in bit `2`, and `DIFF_LINE_FLAG_NEW_MISSING_NEWLINE` in bit `3`.
 */
export const DIFF_LINE_STRIDE = 9;

/** Bitmask extracting the edit op code (`0..2`) from word 0 of a diff line record. */
export const DIFF_LINE_OP_MASK = 0b11;

/** Flag bit opting into packed per-side EOF missing-newline flags in word 0 (`1 << 8`). */
export const DIFF_FLAG_INCLUDE_EOF_FLAGS = 1 << 8;

/** Flag bit in word 0 of a diff line record: final line lacked `\n` in old input (`1 << 2`). */
export const DIFF_LINE_FLAG_OLD_MISSING_NEWLINE = 1 << 2;

/** Flag bit in word 0 of a diff line record: final line lacked `\n` in new input (`1 << 3`). */
export const DIFF_LINE_FLAG_NEW_MISSING_NEWLINE = 1 << 3;

/**
 * Number of `u32` words per diff hunk record:
 * `[old_start, old_count, new_start, new_count, line_start_idx, line_count]`.
 */
export const DIFF_HUNK_STRIDE = 6;

/** Number of `u32` words for each intraline byte span: `[start, end]`. */
export const DIFF_SPAN_STRIDE = 2;

/** Number of `u32` words per moved block record: `[old_start, new_start, line_count]`. */
export const DIFF_MOVE_STRIDE = 3;

/** Number of `u32` words in the diff stats summary: `[additions, deletions, unchanged, hunks]`. */
export const DIFF_STATS_LEN = 4;

/** Style flag bit for italic font style (`1 << 0`). */
export const STYLE_FLAG_ITALIC = 1 << 0;

/** Style flag bit for bold font style (`1 << 1`). */
export const STYLE_FLAG_BOLD = 1 << 1;

/** Style flag bit for underline text decoration (`1 << 2`). */
export const STYLE_FLAG_UNDERLINE = 1 << 2;

/** Style flag bit for strikethrough text decoration (`1 << 3`). */
export const STYLE_FLAG_STRIKETHROUGH = 1 << 3;

/** Style flag bit indicating a non-default background colour (`1 << 4`). */
export const STYLE_FLAG_HAS_BG = 1 << 4;

/** Core WebAssembly exports present in every `nishiki-sdk-wasm` build. */
export interface CoreWasmExports {
  readonly memory: WebAssembly.Memory;
  nk_abi_version(): number;
  nk_input_a_ptr(cap: number): number;
  nk_input_b_ptr(cap: number): number;
  nk_output_ptr(): number;
}

/** Highlighting and language-detection exports (feature `highlight`). */
export interface HighlightWasmExports {
  nk_tokens_ptr(): number;
  nk_line_offsets_ptr(): number;
  nk_line_count(): number;
  nk_lang_id(len: number): number;
  nk_lang_name(langId: number): number;
  nk_theme_id(len: number): number;
  nk_theme_colors(themeId: number): bigint;
  nk_detect_lang(filenameLen: number, contentLen: number): number;
  nk_register_theme(nameLen: number, jsonLen: number): number;
  nk_register_grammar(nameLen: number, jsonLen: number): number;
  nk_highlight_tokens(langId: number, themeId: number, len: number): number;
  nk_highlight_html(langId: number, themeId: number, len: number): number;
}

/** Line-diff exports (feature `diff`). */
export interface DiffWasmExports {
  nk_diff_lines_ptr(): number;
  nk_diff_hunks_ptr(): number;
  nk_diff_hunk_count(): number;
  nk_diff_spans_ptr(): number;
  nk_diff_moves_ptr(): number;
  nk_diff_move_count(): number;
  nk_diff_stats_ptr(): number;
  nk_diff_lines(oldLen: number, newLen: number, flags: number, contextLines: number): number;
  nk_diff_unified(oldLen: number, newLen: number, flags: number, contextLines: number): number;
}

/** Syntax-token-aware line-diff exports (features `highlight` + `diff`). */
export interface DiffWithLangWasmExports {
  nk_diff_lines_with_lang(
    oldLen: number,
    newLen: number,
    langId: number,
    flags: number,
    contextLines: number,
  ): number;
}

/** Full WebAssembly exports combining core, highlight, and diff capabilities. */
export type FullWasmExports = CoreWasmExports &
  HighlightWasmExports &
  DiffWasmExports &
  DiffWithLangWasmExports;

/**
 * Raw WebAssembly exports for a full, highlight-only, or diff-only
 * `nishiki-sdk-wasm` binary.
 */
export type WasmExports = CoreWasmExports &
  Partial<HighlightWasmExports> &
  Partial<DiffWasmExports> &
  Partial<DiffWithLangWasmExports>;

/** Supported sources for loading a `nishiki-sdk-wasm` binary. */
export type WasmSource = WebAssembly.Module | ArrayBuffer | Uint8Array | Response | URL;

/** Unpacked default foreground and background colours for a theme. */
export interface ThemeColors {
  readonly fg: string;
  readonly bg: string;
  readonly fgRgba: number;
  readonly bgRgba: number;
}

/** Zero-copy `Uint32Array` views returned by `highlightTokensRaw`. */
export interface RawTokensResult {
  readonly tokens: Uint32Array;
  readonly lineOffsets: Uint32Array;
  readonly tokenCount: number;
  readonly lineCount: number;
}

/** Zero-copy `Uint32Array` views returned by `diffLinesRaw`. */
export interface RawDiffResult {
  readonly lineCount: number;
  readonly lines: Uint32Array;
  readonly hunks: Uint32Array;
  readonly spans: Uint32Array;
  readonly moves: Uint32Array;
  readonly stats: Uint32Array;
}

/** Converts a packed `0xRRGGBBAA` colour into `#rrggbb` or `#rrggbbaa`. */
export function rgbaToCssHex(rgba: number): string {
  const unsigned = rgba >>> 0;
  const r = (unsigned >>> 24) & 0xff;
  const g = (unsigned >>> 16) & 0xff;
  const b = (unsigned >>> 8) & 0xff;
  const a = unsigned & 0xff;
  const rgb =
    r.toString(16).padStart(2, "0") +
    g.toString(16).padStart(2, "0") +
    b.toString(16).padStart(2, "0");
  if (a === 0xff) {
    return `#${rgb}`;
  }
  return `#${rgb}${a.toString(16).padStart(2, "0")}`;
}

/**
 * Builds a lookup table mapping UTF-8 byte offsets to UTF-16 code unit indices.
 * Returns `undefined` when `text` is pure ASCII (1 byte === 1 UTF-16 code unit).
 */
export function buildUtf8ToUtf16Map(text: string): Uint32Array | undefined {
  let ascii = true;
  for (let i = 0; i < text.length; i += 1) {
    if (text.charCodeAt(i) >= 0x80) {
      ascii = false;
      break;
    }
  }
  if (ascii) {
    return undefined;
  }

  const encoder = new TextEncoder();
  const totalBytes = encoder.encode(text).length;
  const map = new Uint32Array(totalBytes + 1);
  let byteOffset = 0;
  let utf16Index = 0;

  while (utf16Index < text.length) {
    const codePoint = text.codePointAt(utf16Index) ?? 0;
    const utf16Width = codePoint > 0xff_ff ? 2 : 1;
    let utf8Width = 1;
    if (codePoint > 0xff_ff) {
      utf8Width = 4;
    } else if (codePoint > 0x7_ff) {
      utf8Width = 3;
    } else if (codePoint > 0x7f) {
      utf8Width = 2;
    }
    for (let b = 0; b < utf8Width; b += 1) {
      map[byteOffset + b] = utf16Index;
    }
    byteOffset += utf8Width;
    utf16Index += utf16Width;
  }
  map[byteOffset] = text.length;
  return map;
}

/** Translates a UTF-8 byte offset into a UTF-16 code unit index. */
export function byteOffsetToUtf16(
  byteOffset: number,
  map: Uint32Array | undefined,
  textLength: number,
): number {
  if (map === undefined) {
    return byteOffset <= textLength ? byteOffset : textLength;
  }
  if (byteOffset < map.length) {
    return map[byteOffset] ?? textLength;
  }
  return textLength;
}

const CORE_EXPORT_NAMES = [
  "nk_abi_version",
  "nk_input_a_ptr",
  "nk_input_b_ptr",
  "nk_output_ptr",
] as const;

const HIGHLIGHT_EXPORT_NAMES = [
  "nk_tokens_ptr",
  "nk_line_offsets_ptr",
  "nk_line_count",
  "nk_lang_id",
  "nk_lang_name",
  "nk_theme_id",
  "nk_theme_colors",
  "nk_detect_lang",
  "nk_register_theme",
  "nk_register_grammar",
  "nk_highlight_tokens",
  "nk_highlight_html",
] as const;

const DIFF_EXPORT_NAMES = [
  "nk_diff_lines_ptr",
  "nk_diff_hunks_ptr",
  "nk_diff_hunk_count",
  "nk_diff_spans_ptr",
  "nk_diff_moves_ptr",
  "nk_diff_move_count",
  "nk_diff_stats_ptr",
  "nk_diff_lines",
  "nk_diff_unified",
] as const;

const DIFF_WITH_LANG_EXPORT_NAMES = ["nk_diff_lines_with_lang"] as const;

function hasFunctionExports<K extends string>(
  candidate: Partial<Record<K, WebAssembly.ExportValue>>,
  names: ReadonlyArray<K>,
): boolean {
  for (const name of names) {
    if (typeof candidate[name] !== "function") {
      return false;
    }
  }
  return true;
}

function hasWebAssemblyMemory(
  value: WebAssembly.ExportValue | undefined,
): value is WebAssembly.Memory {
  // oxlint-disable-next-line @nkzw/no-instanceof -- runtime brand check for WebAssembly.Memory
  if (value instanceof WebAssembly.Memory) {
    return true;
  }
  if (typeof value !== "object" || value === null || !("buffer" in value) || !("grow" in value)) {
    return false;
  }
  const bufferTag = Object.prototype.toString.call(value.buffer);
  return (
    (bufferTag === "[object ArrayBuffer]" || bufferTag === "[object SharedArrayBuffer]") &&
    typeof value.grow === "function"
  );
}

function hasCoreExports(
  candidate: WebAssembly.Exports,
): candidate is WebAssembly.Exports & CoreWasmExports {
  return (
    hasWebAssemblyMemory(candidate["memory"]) && hasFunctionExports(candidate, CORE_EXPORT_NAMES)
  );
}

function hasHighlightExports<T extends WebAssembly.Exports | WasmExports>(
  candidate: T,
): candidate is T & HighlightWasmExports {
  return hasFunctionExports(candidate, HIGHLIGHT_EXPORT_NAMES);
}

function hasDiffExports<T extends WebAssembly.Exports | WasmExports>(
  candidate: T,
): candidate is T & DiffWasmExports {
  return hasFunctionExports(candidate, DIFF_EXPORT_NAMES);
}

function hasDiffWithLangExports<T extends WebAssembly.Exports | WasmExports>(
  candidate: T,
): candidate is T & DiffWithLangWasmExports {
  return hasFunctionExports(candidate, DIFF_WITH_LANG_EXPORT_NAMES);
}

function isWasmExports(
  candidate: WebAssembly.Exports,
): candidate is WebAssembly.Exports & WasmExports {
  return hasCoreExports(candidate) && (hasHighlightExports(candidate) || hasDiffExports(candidate));
}

async function instantiateFromResponse(
  response: Response,
  imports: WebAssembly.Imports,
): Promise<WebAssembly.Instance> {
  if (typeof WebAssembly.instantiateStreaming === "function") {
    try {
      const result = await WebAssembly.instantiateStreaming(response.clone(), imports);
      return result.instance;
    } catch {
      // Fall back to ArrayBuffer instantiation when streaming fails.
    }
  }
  const bytes = await response.arrayBuffer();
  const result = await WebAssembly.instantiate(bytes, imports);
  return result.instance;
}

/**
 * Loads and instantiates a `nishiki-sdk-wasm` binary from a module, buffer,
 * typed array, fetch `Response`, or `URL`.
 */
export async function loadWasm(
  source: WasmSource,
  imports: WebAssembly.Imports = {},
): Promise<NishikiWasmBridge> {
  let instance: WebAssembly.Instance;

  if (ArrayBuffer.isView(source)) {
    const view = new Uint8Array(source.buffer, source.byteOffset, source.byteLength);
    const buffer = new Uint8Array(view.byteLength);
    buffer.set(view);
    const result = await WebAssembly.instantiate(buffer, imports);
    instance = result.instance;
  } else if ("arrayBuffer" in source && "clone" in source) {
    instance = await instantiateFromResponse(source, imports);
  } else if ("href" in source && "protocol" in source) {
    const response = await fetch(source);
    if (!response.ok) {
      throw new Error(`Failed to fetch nishiki wasm (${response.status}): ${source.href}`);
    }
    instance = await instantiateFromResponse(response, imports);
  } else if ("byteLength" in source) {
    const result = await WebAssembly.instantiate(source, imports);
    instance = result.instance;
  } else {
    instance = await WebAssembly.instantiate(source, imports);
  }

  if (!isWasmExports(instance.exports)) {
    throw new Error("WebAssembly module does not export the nishiki-sdk-wasm ABI");
  }

  return new NishikiWasmBridge(instance.exports);
}

/**
 * Zero-copy linear-memory bridge over a `nishiki-sdk-wasm` instance.
 *
 * Uses reusable `TextEncoder.encodeInto` writes into `nk_input_a_ptr` and
 * `nk_input_b_ptr`, and exposes direct `Uint32Array` views over output buffers.
 */
export class NishikiWasmBridge {
  readonly exports: WasmExports;
  readonly #encoder = new TextEncoder();
  readonly #decoder = new TextDecoder();

  constructor(exports: WasmExports) {
    const version = exports.nk_abi_version() >>> 0;
    if (version !== ABI_VERSION) {
      throw new Error(
        `Unsupported nishiki-sdk-wasm ABI version ${version} (expected ${ABI_VERSION})`,
      );
    }
    this.exports = exports;
  }

  /** Encodes `text` directly into `input_a` in linear memory and returns byte length. */
  writeInputA(text: string): number {
    if (text.length === 0) {
      return 0;
    }
    const maxBytes = text.length * 3;
    const ptr = this.exports.nk_input_a_ptr(maxBytes) >>> 0;
    const target = new Uint8Array(this.exports.memory.buffer, ptr, maxBytes);
    const { written } = this.#encoder.encodeInto(text, target);
    return written;
  }

  /** Encodes `text` directly into `input_b` in linear memory and returns byte length. */
  writeInputB(text: string): number {
    if (text.length === 0) {
      return 0;
    }
    const maxBytes = text.length * 3;
    const ptr = this.exports.nk_input_b_ptr(maxBytes) >>> 0;
    const target = new Uint8Array(this.exports.memory.buffer, ptr, maxBytes);
    const { written } = this.#encoder.encodeInto(text, target);
    return written;
  }

  /** Decodes `byteLen` UTF-8 bytes from `nk_output_ptr()`. */
  readOutputString(byteLen: number): string {
    if (byteLen === 0) {
      return "";
    }
    const ptr = this.exports.nk_output_ptr() >>> 0;
    const bytes = new Uint8Array(this.exports.memory.buffer, ptr, byteLen);
    return this.#decoder.decode(bytes);
  }

  /** Returns whether the loaded WASM binary includes highlight exports. */
  hasHighlight(): boolean {
    return hasHighlightExports(this.exports);
  }

  /** Returns whether the loaded WASM binary includes diff exports. */
  hasDiff(): boolean {
    return hasDiffExports(this.exports);
  }

  /** Returns whether the loaded WASM binary includes syntax-token-aware diff exports. */
  hasDiffWithLang(): boolean {
    return hasDiffExports(this.exports) && hasDiffWithLangExports(this.exports);
  }

  #requireHighlight(): HighlightWasmExports {
    if (!hasHighlightExports(this.exports)) {
      throw new Error("Loaded nishiki-sdk-wasm binary does not include highlight exports");
    }
    return this.exports;
  }

  #requireDiff(): DiffWasmExports {
    if (!hasDiffExports(this.exports)) {
      throw new Error("Loaded nishiki-sdk-wasm binary does not include diff exports");
    }
    return this.exports;
  }

  #requireDiffWithLang(): DiffWasmExports & DiffWithLangWasmExports {
    if (!hasDiffExports(this.exports) || !hasDiffWithLangExports(this.exports)) {
      throw new Error(
        "Loaded nishiki-sdk-wasm binary does not include syntax-token-aware diff exports",
      );
    }
    return this.exports;
  }

  /** Returns a zero-copy `Uint32Array` view over `nk_tokens_ptr()`. */
  tokensView(tokenCount: number): Uint32Array {
    const hl = this.#requireHighlight();
    if (tokenCount === 0) {
      return new Uint32Array(0);
    }
    const ptr = hl.nk_tokens_ptr() >>> 0;
    return new Uint32Array(this.exports.memory.buffer, ptr, tokenCount * TOKEN_STRIDE);
  }

  /** Returns a zero-copy `Uint32Array` view over `nk_line_offsets_ptr()`. */
  lineOffsetsView(lineCount?: number): Uint32Array {
    const hl = this.#requireHighlight();
    const count = lineCount ?? hl.nk_line_count() >>> 0;
    if (count === 0) {
      return new Uint32Array(0);
    }
    const ptr = hl.nk_line_offsets_ptr() >>> 0;
    return new Uint32Array(this.exports.memory.buffer, ptr, count);
  }

  /** Returns a zero-copy `Uint32Array` view over `nk_diff_lines_ptr()`. */
  diffLinesView(lineCount: number): Uint32Array {
    const diff = this.#requireDiff();
    if (lineCount === 0) {
      return new Uint32Array(0);
    }
    const ptr = diff.nk_diff_lines_ptr() >>> 0;
    return new Uint32Array(this.exports.memory.buffer, ptr, lineCount * DIFF_LINE_STRIDE);
  }

  /** Returns a zero-copy `Uint32Array` view over `nk_diff_hunks_ptr()`. */
  diffHunksView(hunkCount?: number): Uint32Array {
    const diff = this.#requireDiff();
    const count = hunkCount ?? diff.nk_diff_hunk_count() >>> 0;
    if (count === 0) {
      return new Uint32Array(0);
    }
    const ptr = diff.nk_diff_hunks_ptr() >>> 0;
    return new Uint32Array(this.exports.memory.buffer, ptr, count * DIFF_HUNK_STRIDE);
  }

  /** Returns a zero-copy `Uint32Array` view over `nk_diff_spans_ptr()`. */
  diffSpansView(spanCount: number): Uint32Array {
    const diff = this.#requireDiff();
    if (spanCount === 0) {
      return new Uint32Array(0);
    }
    const ptr = diff.nk_diff_spans_ptr() >>> 0;
    return new Uint32Array(this.exports.memory.buffer, ptr, spanCount * DIFF_SPAN_STRIDE);
  }

  /** Returns a zero-copy `Uint32Array` view over `nk_diff_moves_ptr()`. */
  diffMovesView(moveCount?: number): Uint32Array {
    const diff = this.#requireDiff();
    const count = moveCount ?? diff.nk_diff_move_count() >>> 0;
    if (count === 0) {
      return new Uint32Array(0);
    }
    const ptr = diff.nk_diff_moves_ptr() >>> 0;
    return new Uint32Array(this.exports.memory.buffer, ptr, count * DIFF_MOVE_STRIDE);
  }

  /** Returns a zero-copy `Uint32Array` view over `nk_diff_stats_ptr()`. */
  diffStatsView(): Uint32Array {
    const diff = this.#requireDiff();
    const ptr = diff.nk_diff_stats_ptr() >>> 0;
    return new Uint32Array(this.exports.memory.buffer, ptr, DIFF_STATS_LEN);
  }

  /** Resolves a language name or alias to its `u32` ID, or `undefined` when unknown. */
  langId(name: string): number | undefined {
    const hl = this.#requireHighlight();
    const len = this.writeInputA(name);
    const id = hl.nk_lang_id(len) >>> 0;
    return id === NOT_FOUND ? undefined : id;
  }

  /** Resolves a language `u32` ID back to its canonical name, or `undefined` when invalid. */
  langName(langId: number): string | undefined {
    const hl = this.#requireHighlight();
    const len = hl.nk_lang_name(langId >>> 0) >>> 0;
    return len === 0 ? undefined : this.readOutputString(len);
  }

  /** Resolves a theme name to its `u32` ID, or `undefined` when unknown. */
  themeId(name: string): number | undefined {
    const hl = this.#requireHighlight();
    const len = this.writeInputA(name);
    const id = hl.nk_theme_id(len) >>> 0;
    return id === NOT_FOUND ? undefined : id;
  }

  /** Returns the default foreground and background colours for `themeId`. */
  themeColors(themeId: number): ThemeColors | undefined {
    const hl = this.#requireHighlight();
    const packed = hl.nk_theme_colors(themeId >>> 0);
    if (packed === 0n) {
      return undefined;
    }
    const fgRgba = Number((packed >> 32n) & 0xff_ff_ff_ffn) >>> 0;
    const bgRgba = Number(packed & 0xff_ff_ff_ffn) >>> 0;
    return {
      fg: rgbaToCssHex(fgRgba),
      bg: rgbaToCssHex(bgRgba),
      fgRgba,
      bgRgba,
    };
  }

  /** Detects the language ID from optional `filename` and `content`. */
  detectLangId(filename: string | undefined, content: string): number | undefined {
    const hl = this.#requireHighlight();
    const filenameLen =
      filename !== undefined && filename.length > 0 ? this.writeInputA(filename) : 0;
    const contentLen = this.writeInputB(content);
    const id = hl.nk_detect_lang(filenameLen, contentLen) >>> 0;
    return id === NOT_FOUND ? undefined : id;
  }

  /** Registers a custom TextMate JSON theme and returns its custom `u32` ID. */
  registerTheme(name: string, json: string): number {
    const hl = this.#requireHighlight();
    const nameLen = this.writeInputA(name);
    const jsonLen = this.writeInputB(json);
    const id = hl.nk_register_theme(nameLen, jsonLen) >>> 0;
    if (id === NOT_FOUND) {
      throw new Error(`Failed to register custom theme "${name}"`);
    }
    return id;
  }

  /** Registers a custom TextMate JSON grammar and returns its custom `u32` ID. */
  registerGrammar(name: string, json: string): number {
    const hl = this.#requireHighlight();
    const nameLen = this.writeInputA(name);
    const jsonLen = this.writeInputB(json);
    const id = hl.nk_register_grammar(nameLen, jsonLen) >>> 0;
    if (id === NOT_FOUND) {
      throw new Error(`Failed to register custom grammar "${name}"`);
    }
    return id;
  }

  /** Highlights `code` into packed `u32` token and line-offset views. */
  highlightTokensRaw(langId: number, themeId: number, code: string): RawTokensResult {
    const hl = this.#requireHighlight();
    const len = this.writeInputA(code);
    const tokenCount = hl.nk_highlight_tokens(langId >>> 0, themeId >>> 0, len) >>> 0;
    const lineCount = hl.nk_line_count() >>> 0;
    return {
      tokens: this.tokensView(tokenCount),
      lineOffsets: this.lineOffsetsView(lineCount),
      tokenCount,
      lineCount,
    };
  }

  /** Highlights `code` into Shiki-compatible HTML. */
  highlightHtml(langId: number, themeId: number, code: string): string {
    const hl = this.#requireHighlight();
    const len = this.writeInputA(code);
    const outLen = hl.nk_highlight_html(langId >>> 0, themeId >>> 0, len) >>> 0;
    return this.readOutputString(outLen);
  }

  #collectDiffResult(lineCount: number): RawDiffResult {
    const lines = this.diffLinesView(lineCount);
    let maxSpanEnd = 0;
    for (let i = 0; i < lineCount; i += 1) {
      const base = i * DIFF_LINE_STRIDE;
      const spanStart = lines[base + 5] ?? 0;
      const spanCount = lines[base + 6] ?? 0;
      const spanEnd = spanStart + spanCount;
      if (spanEnd > maxSpanEnd) {
        maxSpanEnd = spanEnd;
      }
    }
    return {
      lineCount,
      lines,
      hunks: this.diffHunksView(),
      spans: this.diffSpansView(maxSpanEnd),
      moves: this.diffMovesView(),
      stats: this.diffStatsView(),
    };
  }

  /** Computes a packed line diff and returns zero-copy `Uint32Array` views. */
  diffLinesRaw(
    oldText: string,
    newText: string,
    flags: number,
    contextLines: number,
  ): RawDiffResult {
    const diff = this.#requireDiff();
    const oldLen = this.writeInputA(oldText);
    const newLen = this.writeInputB(newText);
    const lineCount = diff.nk_diff_lines(oldLen, newLen, flags >>> 0, contextLines >>> 0) >>> 0;
    return this.#collectDiffResult(lineCount);
  }

  /**
   * Computes a packed line diff with syntax-token-aware intraline highlights
   * for `langId` and returns zero-copy `Uint32Array` views.
   */
  diffLinesWithLangRaw(
    oldText: string,
    newText: string,
    langId: number,
    flags: number,
    contextLines: number,
  ): RawDiffResult {
    const diff = this.#requireDiffWithLang();
    const oldLen = this.writeInputA(oldText);
    const newLen = this.writeInputB(newText);
    const lineCount =
      diff.nk_diff_lines_with_lang(
        oldLen,
        newLen,
        langId >>> 0,
        flags >>> 0,
        contextLines >>> 0,
      ) >>> 0;
    return this.#collectDiffResult(lineCount);
  }

  /** Computes a unified diff string between `oldText` and `newText`. */
  diffUnified(oldText: string, newText: string, flags: number, contextLines: number): string {
    const diff = this.#requireDiff();
    const oldLen = this.writeInputA(oldText);
    const newLen = this.writeInputB(newText);
    const outLen = diff.nk_diff_unified(oldLen, newLen, flags >>> 0, contextLines >>> 0) >>> 0;
    return this.readOutputString(outLen);
  }
}
