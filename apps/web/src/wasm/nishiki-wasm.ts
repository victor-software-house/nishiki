import { Schema } from "effect";

const LaneMetricsSchema = Schema.Struct({
  mib_s: Schema.Number,
  chunks_s: Schema.Number,
  p99_us: Schema.Number,
  flickers: Schema.Number,
  ansi_bytes: Schema.Number,
  ansi: Schema.String,
});

const RawFlickerSchema = Schema.Struct({
  side: Schema.String,
  chunk: Schema.Number,
  line: Schema.Number,
  cells: Schema.Number,
  text: Schema.String,
  preview: Schema.String,
});

export const CompareFrameSchema = Schema.Struct({
  seq: Schema.Number,
  pass: Schema.Number,
  t_ms: Schema.Number,
  chunks: Schema.Number,
  total_chunks: Schema.Number,
  bytes: Schema.Number,
  total_bytes: Schema.Number,
  total_lines: Schema.Number,
  done: Schema.Boolean,
  fast: LaneMetricsSchema,
  zero: LaneMetricsSchema,
  new_flickers: Schema.Array(RawFlickerSchema),
});

export type CompareFrame = typeof CompareFrameSchema.Type;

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

export const CliResponseSchema = Schema.Struct({
  output: Schema.String,
  exitCode: Schema.Number,
  needsStdin: Schema.Boolean,
});
export type CliResponse = typeof CliResponseSchema.Type;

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
  readonly nk_stream_open: (ptr: number, len: number) => number;
  readonly nk_stream_step: (ptr: number, len: number) => number;
  readonly nk_stream_replay: (ptr: number, len: number) => number;
  readonly nk_ansi: (ptr: number, len: number) => number;
  readonly nk_cli: (ptr: number, len: number) => number;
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
  const nk_stream_open = raw["nk_stream_open"];
  const nk_stream_step = raw["nk_stream_step"];
  const nk_stream_replay = raw["nk_stream_replay"];
  const nk_ansi = raw["nk_ansi"];
  const nk_cli = raw["nk_cli"];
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
    !isFn(nk_stream_open) ||
    !isFn(nk_stream_step) ||
    !isFn(nk_stream_replay) ||
    !isFn(nk_ansi) ||
    !isFn(nk_cli) ||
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
    nk_stream_open,
    nk_stream_step,
    nk_stream_replay,
    nk_ansi,
    nk_cli,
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
  /** Paint each token's own theme background, off by default as in Shiki. */
  readonly tokenBackgrounds?: boolean;
}

export interface StreamOpenParams {
  readonly scenario?: string;
  readonly theme: string;
  readonly depth: "truecolor" | "256" | "16";
  readonly tps: number;
  readonly cols: number;
  readonly rows: number;
}

export interface StreamOpenResult {
  readonly totalChunks: number;
  readonly totalBytes: number;
  readonly totalDurationMs: number;
}

export interface StreamStepParams {
  readonly targetMs: number;
  readonly deadlineMode: "raw-delta" | "wait";
  readonly budgetUs: number;
  readonly simLagUs: number;
  readonly forceRender?: boolean;
}

export interface LiveLaneResult {
  readonly mibS: number;
  readonly chunksS: number;
  readonly p99Us: number;
  readonly flickers: number;
  readonly ansiBytes: number;
  readonly staleLines: number;
  readonly ansi: string;
}

export interface LiveFlickerOut {
  readonly side: string;
  readonly chunk: number;
  readonly line: number;
  readonly cells: number;
  readonly text: string;
  readonly preview: string;
}

export interface StreamStepResult {
  readonly dirty: boolean;
  readonly resetTerminal: boolean;
  readonly resetFlickers: boolean;
  readonly tMs: number;
  readonly totalDurationMs: number;
  readonly chunks: number;
  readonly totalChunks: number;
  readonly bytes: number;
  readonly totalBytes: number;
  readonly done: boolean;
  readonly frameLexUs: number;
  readonly fast: LiveLaneResult;
  readonly zero: LiveLaneResult;
  readonly newFlickers: ReadonlyArray<LiveFlickerOut>;
}

const StreamOpenResultSchema = Schema.Struct({
  totalChunks: Schema.Number,
  totalBytes: Schema.Number,
  totalDurationMs: Schema.Number,
});

const LiveLaneResultSchema = Schema.Struct({
  mibS: Schema.Number,
  chunksS: Schema.Number,
  p99Us: Schema.Number,
  flickers: Schema.Number,
  ansiBytes: Schema.Number,
  staleLines: Schema.Number,
  ansi: Schema.String,
});

const LiveFlickerOutSchema = Schema.Struct({
  side: Schema.String,
  chunk: Schema.Number,
  line: Schema.Number,
  cells: Schema.Number,
  text: Schema.String,
  preview: Schema.String,
});

const StreamStepResultSchema = Schema.Struct({
  dirty: Schema.Boolean,
  resetTerminal: Schema.Boolean,
  resetFlickers: Schema.Boolean,
  tMs: Schema.Number,
  totalDurationMs: Schema.Number,
  chunks: Schema.Number,
  totalChunks: Schema.Number,
  bytes: Schema.Number,
  totalBytes: Schema.Number,
  done: Schema.Boolean,
  frameLexUs: Schema.Number,
  fast: LiveLaneResultSchema,
  zero: LiveLaneResultSchema,
  newFlickers: Schema.Array(LiveFlickerOutSchema),
});

export interface StreamReplayParams {
  readonly scenario?: string;
  readonly code?: string;
  readonly language?: string;
  readonly theme: string;
  readonly depth: "truecolor" | "256" | "16";
  readonly tps: number;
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

export interface CliParams {
  readonly args: ReadonlyArray<string>;
  readonly cols: number;
  readonly cwd: string;
  readonly files: Readonly<Record<string, string>>;
  readonly stdin?: string;
  readonly isStdinTty: boolean;
  readonly defaultTheme?: string;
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

  streamOpen(params: StreamOpenParams): StreamOpenResult {
    const text = this.callJsonText((ptr, len) => this.api.nk_stream_open(ptr, len), params);
    const parsed: unknown = JSON.parse(text);
    return Schema.decodeUnknownSync(StreamOpenResultSchema)(parsed);
  }

  streamStep(params: StreamStepParams): StreamStepResult {
    const text = this.callJsonText((ptr, len) => this.api.nk_stream_step(ptr, len), params);
    const parsed: unknown = JSON.parse(text);
    return Schema.decodeUnknownSync(StreamStepResultSchema)(parsed);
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

  cli(params: CliParams): CliResponse {
    const text = this.callJsonText((ptr, len) => this.api.nk_cli(ptr, len), params);
    const parsed: unknown = JSON.parse(text);
    return Schema.decodeUnknownSync(CliResponseSchema)(parsed);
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
  const url = new URL(
    "../../wasm/target/wasm32-unknown-unknown/wasm-release/nishiki_wasm.wasm",
    import.meta.url,
  );
  const resp = await fetch(url);
  if (!resp.ok) {
    throw new Error(`Failed to fetch ${url.href} (HTTP ${resp.status})`);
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

let preloadedKernelPromise: Promise<WebAssembly.Module> | null = null;

/**
 * Imports `unkernel/web` and compiles `bundledKernelUrl` while idle.
 * Booting the Linux sandbox then starts immediately on click.
 */
export function preloadSandboxModule(): void {
  if (!sandboxPreloadPromise) {
    sandboxPreloadPromise = import("unkernel/web")
      .then((mod) => {
        if (!preloadedKernelPromise) {
          preloadedKernelPromise = mod
            .loadKernelModule(mod.bundledKernelUrl)
            .catch((error_: unknown) => {
              preloadedKernelPromise = null;
              throw error_;
            });
          void preloadedKernelPromise.catch(() => undefined);
        }
        return mod;
      })
      .catch(() => {
        sandboxPreloadPromise = null;
      });
  }
}

export function getPreloadedKernelModule(): Promise<WebAssembly.Module> | null {
  return preloadedKernelPromise;
}
