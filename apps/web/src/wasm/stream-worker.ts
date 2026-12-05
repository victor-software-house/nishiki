import type { CompareFrame } from "@/stream/store";
import type { StreamReplayParams } from "@/wasm/nishiki-wasm";

export interface StreamWorkerRequest {
  readonly id: number;
  readonly params: StreamReplayParams;
}

export type StreamWorkerResponse =
  | {
      readonly id: number;
      readonly ok: true;
      readonly frames: ReadonlyArray<CompareFrame>;
      readonly computeMs: number;
    }
  | {
      readonly id: number;
      readonly ok: false;
      readonly error: string;
    };

interface MinimalWasmExports {
  readonly memory: WebAssembly.Memory;
  readonly nk_alloc: (len: number) => number;
  readonly nk_dealloc: (ptr: number, len: number) => void;
  readonly nk_result_ptr: () => number;
  readonly nk_result_len: () => number;
  readonly nk_stream_replay: (ptr: number, len: number) => number;
}

const encoder = new TextEncoder();
const decoder = new TextDecoder();
let cachedExports: Promise<MinimalWasmExports> | null = null;

function isMemory(v: unknown): v is WebAssembly.Memory {
  return (
    typeof v === "object" &&
    v !== null &&
    "buffer" in v &&
    Object.prototype.toString.call(v.buffer) === "[object ArrayBuffer]"
  );
}

function isFn(v: unknown): v is (...args: ReadonlyArray<number>) => number {
  return typeof v === "function";
}

function parseExports(raw: WebAssembly.Exports): MinimalWasmExports {
  const memory = raw["memory"];
  const nk_alloc = raw["nk_alloc"];
  const nk_dealloc = raw["nk_dealloc"];
  const nk_result_ptr = raw["nk_result_ptr"];
  const nk_result_len = raw["nk_result_len"];
  const nk_stream_replay = raw["nk_stream_replay"];
  if (
    !isMemory(memory) ||
    !isFn(nk_alloc) ||
    !isFn(nk_dealloc) ||
    !isFn(nk_result_ptr) ||
    !isFn(nk_result_len) ||
    !isFn(nk_stream_replay)
  ) {
    throw new Error("nishiki.wasm missing stream replay exports");
  }
  return { memory, nk_alloc, nk_dealloc, nk_result_ptr, nk_result_len, nk_stream_replay };
}

function loadWorkerWasm(): Promise<MinimalWasmExports> {
  if (!cachedExports) {
    const hash = typeof __WASM_HASH__ === "string" ? __WASM_HASH__ : "dev";
    const url = `${import.meta.env.BASE_URL}nishiki.wasm?v=${encodeURIComponent(hash)}`;
    const imports: WebAssembly.Imports = {
      env: { nk_now_us: () => performance.now() * 1000 },
    };
    cachedExports = fetch(url)
      .then(async (resp) => {
        if (!resp.ok) {
          throw new Error(`HTTP ${resp.status} loading ${url}`);
        }
        if (typeof WebAssembly.instantiateStreaming === "function") {
          try {
            return await WebAssembly.instantiateStreaming(resp.clone(), imports);
          } catch {
            return await WebAssembly.instantiate(await resp.arrayBuffer(), imports);
          }
        }
        return await WebAssembly.instantiate(await resp.arrayBuffer(), imports);
      })
      .then((res) => parseExports(res.instance.exports))
      .catch((error_: unknown) => {
        cachedExports = null;
        throw error_;
      });
  }
  return cachedExports;
}

function postResponse(msg: StreamWorkerResponse): void {
  globalThis.postMessage(msg);
}

globalThis.addEventListener("message", (ev: MessageEvent<StreamWorkerRequest>) => {
  const { id, params } = ev.data;
  void loadWorkerWasm()
    .then((api) => {
      const t0 = performance.now();
      const input = encoder.encode(JSON.stringify(params));
      const ptr = api.nk_alloc(input.length);
      let jsonText: string;
      try {
        new Uint8Array(api.memory.buffer, ptr, input.length).set(input);
        api.nk_stream_replay(ptr, input.length);
        const outPtr = api.nk_result_ptr();
        const outLen = api.nk_result_len();
        jsonText = decoder.decode(new Uint8Array(api.memory.buffer, outPtr, outLen));
      } finally {
        api.nk_dealloc(ptr, input.length);
      }
      const parsed: unknown = JSON.parse(jsonText);
      if (!Array.isArray(parsed)) {
        throw new Error("Unexpected stream replay payload");
      }
      const frames: ReadonlyArray<CompareFrame> = parsed;
      const computeMs = Math.round((performance.now() - t0) * 10) / 10;
      postResponse({ id, ok: true, frames, computeMs });
    })
    .catch((error_: unknown) => {
      const error = error_ instanceof Error ? error_.message : String(error_);
      postResponse({ id, ok: false, error });
    });
});
