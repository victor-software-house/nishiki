import { Schema } from "effect";
import type { CompareFrame } from "@/stream/store";
import { CompareFrameSchema } from "@/stream/store";

export const LanguageEntrySchema = Schema.Struct({
  id: Schema.String,
  aliases: Schema.Array(Schema.String),
  tier: Schema.Literals(["compiled", "textmate", "custom"]),
});
export type LanguageEntry = typeof LanguageEntrySchema.Type;

export const ThemeEntrySchema = Schema.Struct({
  name: Schema.String,
  scheme: Schema.Literals(["dark", "light"]),
  fg: Schema.String,
  bg: Schema.String,
  swatches: Schema.Tuple([Schema.String, Schema.String, Schema.String, Schema.String]),
});
export type ThemeEntry = typeof ThemeEntrySchema.Type;

export const WasmScenarioSchema = Schema.Struct({
  id: Schema.String,
  group: Schema.Literals(["corpus", "probe"]),
  label: Schema.String,
  language: Schema.String,
});
export type WasmScenario = typeof WasmScenarioSchema.Type;

export const MetaResponseSchema = Schema.Struct({
  languages: Schema.Array(LanguageEntrySchema),
  themes: Schema.Array(ThemeEntrySchema),
  scenarios: Schema.Array(WasmScenarioSchema),
});
export type MetaResponse = typeof MetaResponseSchema.Type;

export const DetectResponseSchema = Schema.Struct({
  language: Schema.String,
  scope: Schema.NullOr(Schema.String),
  confidence: Schema.Number,
  margin: Schema.Number,
  source: Schema.String,
});
export type DetectResponse = typeof DetectResponseSchema.Type;

export const StyleEntrySchema = Schema.Struct({
  id: Schema.Number,
  fg: Schema.String,
  bg: Schema.NullOr(Schema.String),
  bold: Schema.Boolean,
  italic: Schema.Boolean,
  underline: Schema.Boolean,
  strike: Schema.Boolean,
});
export type StyleEntry = typeof StyleEntrySchema.Type;

export const HighlightRangeSchema = Schema.Struct({
  startUtf16: Schema.Number,
  endUtf16: Schema.Number,
  styleId: Schema.Number,
});
export type HighlightRange = typeof HighlightRangeSchema.Type;

export const TokenInfoSchema = Schema.Struct({
  startByte: Schema.Number,
  endByte: Schema.Number,
  startUtf16: Schema.Number,
  endUtf16: Schema.Number,
  stackId: Schema.Number,
  styleId: Schema.Number,
  scopes: Schema.Array(Schema.String),
  fg: Schema.String,
  bg: Schema.NullOr(Schema.String),
  font: Schema.Array(Schema.String),
  fgSelector: Schema.NullOr(Schema.String),
  bgSelector: Schema.NullOr(Schema.String),
  fontSelector: Schema.NullOr(Schema.String),
});
export type TokenInfo = typeof TokenInfoSchema.Type;

export const LineInfoSchema = Schema.Struct({
  text: Schema.String,
  runs: Schema.Array(HighlightRangeSchema),
  tokens: Schema.Array(TokenInfoSchema),
});
export type LineInfo = typeof LineInfoSchema.Type;

export const HighlightResponseSchema = Schema.Struct({
  resolvedLanguage: Schema.String,
  tier: Schema.Literals(["compiled", "textmate", "custom"]),
  detection: Schema.NullOr(DetectResponseSchema),
  themeName: Schema.String,
  themeScheme: Schema.Literals(["dark", "light"]),
  themeFg: Schema.String,
  themeBg: Schema.String,
  html: Schema.String,
  styles: Schema.Array(StyleEntrySchema),
  lines: Schema.Array(LineInfoSchema),
  spanCount: Schema.Number,
  tokenCount: Schema.Number,
  uniqueStacks: Schema.Number,
});
export type HighlightResponse = typeof HighlightResponseSchema.Type;

export const AnsiResponseSchema = Schema.Struct({
  resolvedLanguage: Schema.String,
  ansi: Schema.String,
  lines: Schema.Number,
});
export type AnsiResponse = typeof AnsiResponseSchema.Type;

export const RegisterThemeResponseSchema = Schema.Struct({
  ok: Schema.Boolean,
  name: Schema.NullOr(Schema.String),
  scheme: Schema.NullOr(Schema.Literals(["dark", "light"])),
  fg: Schema.NullOr(Schema.String),
  bg: Schema.NullOr(Schema.String),
  swatches: Schema.NullOr(
    Schema.Tuple([Schema.String, Schema.String, Schema.String, Schema.String]),
  ),
  error: Schema.NullOr(Schema.String),
});
export type RegisterThemeResponse = typeof RegisterThemeResponseSchema.Type;

export const RegisterGrammarResponseSchema = Schema.Struct({
  ok: Schema.Boolean,
  name: Schema.NullOr(Schema.String),
  scope: Schema.NullOr(Schema.String),
  error: Schema.NullOr(Schema.String),
});
export type RegisterGrammarResponse = typeof RegisterGrammarResponseSchema.Type;

const CompareFramesSchema = Schema.Array(CompareFrameSchema);

interface WasmExports {
  readonly memory: WebAssembly.Memory;
  readonly nk_alloc: (len: number) => number;
  readonly nk_dealloc: (ptr: number, len: number) => void;
  readonly nk_result_ptr: () => number;
  readonly nk_result_len: () => number;
  readonly nk_meta: () => number;
  readonly nk_highlight: (ptr: number, len: number) => number;
  readonly nk_stream_replay: (ptr: number, len: number) => number;
  readonly nk_ansi: (ptr: number, len: number) => number;
  readonly nk_register_theme: (ptr: number, len: number) => number;
  readonly nk_register_grammar: (ptr: number, len: number) => number;
}

function isWasmMemory(val: unknown): val is WebAssembly.Memory {
  return (
    typeof val === "object" &&
    val !== null &&
    "buffer" in val &&
    Object.prototype.toString.call(val.buffer) === "[object ArrayBuffer]"
  );
}

function isFn(val: unknown): val is (...args: ReadonlyArray<number>) => number {
  return typeof val === "function";
}

function extractExports(raw: WebAssembly.Exports): WasmExports {
  const mem = raw["memory"];
  const nk_alloc = raw["nk_alloc"];
  const nk_dealloc = raw["nk_dealloc"];
  const nk_result_ptr = raw["nk_result_ptr"];
  const nk_result_len = raw["nk_result_len"];
  const nk_meta = raw["nk_meta"];
  const nk_highlight = raw["nk_highlight"];
  const nk_stream_replay = raw["nk_stream_replay"];
  const nk_ansi = raw["nk_ansi"];
  const nk_register_theme = raw["nk_register_theme"];
  const nk_register_grammar = raw["nk_register_grammar"];

  if (
    !isWasmMemory(mem) ||
    !isFn(nk_alloc) ||
    !isFn(nk_dealloc) ||
    !isFn(nk_result_ptr) ||
    !isFn(nk_result_len) ||
    !isFn(nk_meta) ||
    !isFn(nk_highlight) ||
    !isFn(nk_stream_replay) ||
    !isFn(nk_ansi) ||
    !isFn(nk_register_theme) ||
    !isFn(nk_register_grammar)
  ) {
    throw new Error("nishiki.wasm is missing required C ABI exports");
  }
  return {
    memory: mem,
    nk_alloc,
    nk_dealloc,
    nk_result_ptr,
    nk_result_len,
    nk_meta,
    nk_highlight,
    nk_stream_replay,
    nk_ansi,
    nk_register_theme,
    nk_register_grammar,
  };
}

const encoder = new TextEncoder();
const decoder = new TextDecoder();

export interface HighlightParams {
  readonly code: string;
  readonly language: string;
  readonly theme: string;
  readonly filename?: string;
  readonly stability?: "fast" | "balanced" | "zero-flicker";
  readonly provisional?: boolean;
}

export interface StreamReplayParams {
  readonly scenario?: string;
  readonly code?: string;
  readonly language?: string;
  readonly theme: string;
  readonly depth: "truecolor" | "256" | "16";
  readonly cadence: "llm" | "steady" | "firehose";
  readonly durationS: number;
  readonly cols: number;
  readonly rows: number;
}

export interface AnsiParams {
  readonly code: string;
  readonly language: string;
  readonly theme: string;
  readonly depth: "truecolor" | "256" | "16";
  readonly filename?: string;
}

export class NishikiWasm {
  private readonly api: WasmExports;

  constructor(exports: WasmExports) {
    this.api = exports;
  }

  private readResultText(): string {
    const ptr = this.api.nk_result_ptr();
    const len = this.api.nk_result_len();
    const slice = new Uint8Array(this.api.memory.buffer, ptr, len);
    return decoder.decode(slice);
  }

  private callJsonText(fn: (ptr: number, len: number) => number, payload: unknown): string {
    const encoded = encoder.encode(JSON.stringify(payload));
    const ptr = this.api.nk_alloc(encoded.length);
    try {
      new Uint8Array(this.api.memory.buffer, ptr, encoded.length).set(encoded);
      fn(ptr, encoded.length);
      return this.readResultText();
    } finally {
      this.api.nk_dealloc(ptr, encoded.length);
    }
  }

  meta(): MetaResponse {
    this.api.nk_meta();
    const parsed: unknown = JSON.parse(this.readResultText());
    return Schema.decodeUnknownSync(MetaResponseSchema)(parsed);
  }

  highlight(params: HighlightParams): HighlightResponse {
    const text = this.callJsonText((ptr, len) => this.api.nk_highlight(ptr, len), params);
    const parsed: unknown = JSON.parse(text);
    return Schema.decodeUnknownSync(HighlightResponseSchema)(parsed);
  }

  streamReplay(params: StreamReplayParams): ReadonlyArray<CompareFrame> {
    const text = this.callJsonText((ptr, len) => this.api.nk_stream_replay(ptr, len), params);
    const parsed: unknown = JSON.parse(text);
    return Schema.decodeUnknownSync(CompareFramesSchema)(parsed);
  }

  ansi(params: AnsiParams): AnsiResponse {
    const text = this.callJsonText((ptr, len) => this.api.nk_ansi(ptr, len), params);
    const parsed: unknown = JSON.parse(text);
    return Schema.decodeUnknownSync(AnsiResponseSchema)(parsed);
  }

  registerTheme(name: string, json: string): RegisterThemeResponse {
    const text = this.callJsonText((ptr, len) => this.api.nk_register_theme(ptr, len), {
      name,
      json,
    });
    const parsed: unknown = JSON.parse(text);
    return Schema.decodeUnknownSync(RegisterThemeResponseSchema)(parsed);
  }

  registerGrammar(name: string, json: string): RegisterGrammarResponse {
    const text = this.callJsonText((ptr, len) => this.api.nk_register_grammar(ptr, len), {
      name,
      json,
    });
    const parsed: unknown = JSON.parse(text);
    return Schema.decodeUnknownSync(RegisterGrammarResponseSchema)(parsed);
  }
}

let cachedPromise: Promise<NishikiWasm> | null = null;
let cachedInstance: NishikiWasm | null = null;
let sandboxPreloadPromise: Promise<unknown> | null = null;

function wasmImports(): WebAssembly.Imports {
  return {
    env: {
      nk_now_us: () => performance.now() * 1000,
    },
  };
}

async function instantiateWasm(): Promise<NishikiWasm> {
  const hash = typeof __WASM_HASH__ === "string" ? __WASM_HASH__ : "dev";
  const url = `${import.meta.env.BASE_URL}nishiki.wasm?v=${encodeURIComponent(hash)}`;
  const resp = await fetch(url);
  if (!resp.ok) {
    throw new Error(`Failed to fetch ${url} (HTTP ${resp.status})`);
  }
  const imports = wasmImports();
  let result: WebAssembly.WebAssemblyInstantiatedSource;
  if (typeof WebAssembly.instantiateStreaming === "function") {
    try {
      result = await WebAssembly.instantiateStreaming(resp.clone(), imports);
    } catch {
      const bytes = await resp.arrayBuffer();
      result = await WebAssembly.instantiate(bytes, imports);
    }
  } else {
    const bytes = await resp.arrayBuffer();
    result = await WebAssembly.instantiate(bytes, imports);
  }
  const instance = new NishikiWasm(extractExports(result.instance.exports));
  cachedInstance = instance;
  return instance;
}

export function loadNishikiWasm(): Promise<NishikiWasm> {
  if (!cachedPromise) {
    cachedPromise = instantiateWasm().catch((error: unknown) => {
      cachedPromise = null;
      throw error;
    });
  }
  return cachedPromise;
}

export function getNishikiWasmSync(): NishikiWasm | null {
  return cachedInstance;
}

/**
 * Optimistically preloads the `unkernel/web` module chunk during browser idle
 * time or on tab hover so booting the Linux 7.x sandbox feels instant.
 */
export function preloadSandboxModule(): void {
  if (!sandboxPreloadPromise) {
    sandboxPreloadPromise = import("unkernel/web").catch(() => {
      sandboxPreloadPromise = null;
    });
  }
}
