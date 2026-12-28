import wasmUrl from "@wasm/target/wasm32-unknown-unknown/wasm-release/nishiki_wasm.wasm?url";
import type { Catalog } from "@/engine/protocol";

interface Exports {
  readonly memory: WebAssembly.Memory;
  readonly nk_alloc: (len: number) => number;
  readonly nk_dealloc: (ptr: number, len: number) => void;
  readonly nk_result_ptr: () => number;
  readonly nk_result_len: () => number;
  readonly nk_meta: () => number;
  readonly nk_cli: (ptr: number, len: number) => number;
  readonly nk_highlight: (ptr: number, len: number) => number;
  readonly nk_stream_open: (ptr: number, len: number) => number;
  readonly nk_stream_step: (ptr: number, len: number) => number;
}
export interface Style {
  readonly id: number;
  readonly fg: string;
  readonly bold: boolean;
  readonly italic: boolean;
  readonly underline: boolean;
  readonly strike: boolean;
}
export interface Token {
  readonly startUtf16: number;
  readonly endUtf16: number;
  readonly scopes: ReadonlyArray<string>;
  readonly fg: string;
  readonly fgSelector: string | null;
}
export interface Line {
  readonly text: string;
  readonly runs: ReadonlyArray<{
    readonly startUtf16: number;
    readonly endUtf16: number;
    readonly styleId: number;
  }>;
  readonly tokens: ReadonlyArray<Token>;
}
export interface Highlighted {
  readonly resolvedLanguage: string;
  /** How `auto` found the language. Null when nothing pointed to one. */
  readonly detection?: { readonly source: string } | null;
  readonly themeFg: string;
  readonly themeBg: string;
  readonly styles: ReadonlyArray<Style>;
  readonly lines: ReadonlyArray<Line>;
  readonly tokenCount: number;
}
export interface Step {
  readonly tMs: number;
  readonly bytes: number;
  readonly totalBytes: number;
  readonly totalDurationMs: number;
  readonly done: boolean;
  readonly frameLexUs: number;
}

export interface CliArgs {
  readonly args: ReadonlyArray<string>;
  readonly cols: number;
  readonly cwd: string;
  readonly files: Readonly<Record<string, string>>;
  readonly stdin?: string;
  readonly isStdinTty: boolean;
  readonly defaultTheme: string;
}
export interface CliResult {
  readonly exitCode: number;
  readonly output: string;
  readonly needsStdin?: boolean;
}

interface OpenResult {
  readonly totalBytes: number;
  readonly totalDurationMs: number;
}

const isObj = (value: unknown): value is object => typeof value === "object" && value !== null;

function isExports(raw: WebAssembly.Exports): raw is WebAssembly.Exports & Exports {
  const mem = raw["memory"];
  return (
    isObj(mem) &&
    "buffer" in mem &&
    typeof raw["nk_alloc"] === "function" &&
    typeof raw["nk_dealloc"] === "function" &&
    typeof raw["nk_result_ptr"] === "function" &&
    typeof raw["nk_result_len"] === "function" &&
    typeof raw["nk_meta"] === "function" &&
    typeof raw["nk_cli"] === "function" &&
    typeof raw["nk_highlight"] === "function" &&
    typeof raw["nk_stream_open"] === "function" &&
    typeof raw["nk_stream_step"] === "function"
  );
}

function isCatalog(value: unknown): value is Catalog {
  return (
    isObj(value) &&
    "themes" in value &&
    Array.isArray(value.themes) &&
    "scenarios" in value &&
    Array.isArray(value.scenarios) &&
    "languages" in value &&
    Array.isArray(value.languages)
  );
}

function isHighlighted(value: unknown): value is Highlighted {
  return (
    isObj(value) &&
    "resolvedLanguage" in value &&
    typeof value.resolvedLanguage === "string" &&
    "themeFg" in value &&
    typeof value.themeFg === "string" &&
    "themeBg" in value &&
    typeof value.themeBg === "string" &&
    "styles" in value &&
    Array.isArray(value.styles) &&
    "lines" in value &&
    Array.isArray(value.lines) &&
    "tokenCount" in value &&
    typeof value.tokenCount === "number"
  );
}

function isCliResult(value: unknown): value is CliResult {
  return (
    isObj(value) &&
    "exitCode" in value &&
    typeof value.exitCode === "number" &&
    "output" in value &&
    typeof value.output === "string"
  );
}

function isOpenResult(value: unknown): value is OpenResult {
  return (
    isObj(value) &&
    "totalBytes" in value &&
    typeof value.totalBytes === "number" &&
    "totalDurationMs" in value &&
    typeof value.totalDurationMs === "number"
  );
}

function isStep(value: unknown): value is Step {
  return (
    isObj(value) &&
    "tMs" in value &&
    typeof value.tMs === "number" &&
    "bytes" in value &&
    typeof value.bytes === "number" &&
    "totalBytes" in value &&
    typeof value.totalBytes === "number" &&
    "totalDurationMs" in value &&
    typeof value.totalDurationMs === "number" &&
    "done" in value &&
    typeof value.done === "boolean" &&
    "frameLexUs" in value &&
    typeof value.frameLexUs === "number"
  );
}

/** The real nishiki engine. Works on the page and in a worker. */
export class Nishiki {
  private readonly api: Exports;

  private constructor(api: Exports) {
    this.api = api;
  }

  /** Compiles once so the worker and page share one module without downloading twice. */
  static async compile(base: string): Promise<WebAssembly.Module> {
    const response = await fetch(new URL(wasmUrl, base));
    return WebAssembly.compile(await response.arrayBuffer());
  }
  static async from(module: WebAssembly.Module): Promise<Nishiki> {
    const instance = await WebAssembly.instantiate(module, {
      env: { nk_now_us: () => performance.now() * 1000 },
    });
    if (!isExports(instance.exports)) {
      throw new Error("Invalid nishiki WASM exports");
    }
    return new Nishiki(instance.exports);
  }

  private read<T>(guard: (value: unknown) => value is T): T {
    const bytes = new Uint8Array(
      this.api.memory.buffer,
      this.api.nk_result_ptr(),
      this.api.nk_result_len(),
    );
    const value: unknown = JSON.parse(new TextDecoder().decode(bytes));
    if (
      isObj(value) &&
      "error" in value &&
      value.error !== undefined &&
      value.error !== null &&
      value.error !== ""
    ) {
      throw new Error(String(value.error));
    }
    if (!guard(value)) {
      throw new Error("Unexpected nishiki WASM response");
    }
    return value;
  }

  private call<T>(
    fn: (ptr: number, len: number) => number,
    args: unknown,
    guard: (value: unknown) => value is T,
  ): T {
    const bytes = new TextEncoder().encode(JSON.stringify(args));
    const ptr = this.api.nk_alloc(bytes.length);
    new Uint8Array(this.api.memory.buffer, ptr, bytes.length).set(bytes);
    fn(ptr, bytes.length);
    this.api.nk_dealloc(ptr, bytes.length);
    return this.read(guard);
  }

  catalog(): Catalog {
    this.api.nk_meta();
    return this.read(isCatalog);
  }
  highlight(args: {
    code: string;
    language: string;
    theme: string;
    filename?: string;
  }): Highlighted {
    return this.call(this.api.nk_highlight, args, isHighlighted);
  }
  /** Runs the `nishiki` command over the files of the browser Linux. */
  cli(args: CliArgs): CliResult {
    return this.call(this.api.nk_cli, args, isCliResult);
  }
  open(args: { scenario: string; theme: string; tps: number }): OpenResult {
    return this.call(
      this.api.nk_stream_open,
      { ...args, depth: "truecolor", cols: 100, rows: 30 },
      isOpenResult,
    );
  }
  step(targetMs: number): Step {
    return this.call(
      this.api.nk_stream_step,
      {
        targetMs,
        deadlineMode: "wait",
        budgetUs: 0,
        simLagUs: 0,
      },
      isStep,
    );
  }
}

/** The sample behind each scenario, in the order the full stream plays them. */
export const SAMPLES: ReadonlyArray<{ readonly scenario: string; readonly file: string }> = [
  { scenario: "polyglot-md", file: "polyglot.md" },
  { scenario: "rust-deep", file: "rust-deep.rs" },
  { scenario: "agent-hono-workers", file: "hono-cloudflare-workers.md" },
  { scenario: "recolor-stress", file: "recolor-stress.rs" },
  { scenario: "agent-uv-docker", file: "uv-docker.md" },
];
