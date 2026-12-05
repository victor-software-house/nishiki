import type { CompareFrame } from "@/stream/store";
import type { StreamReplayParams } from "@/wasm/nishiki-wasm";
import { loadNishikiWasm } from "@/wasm/nishiki-wasm";
import type { StreamWorkerRequest, StreamWorkerResponse } from "@/wasm/stream-worker";

export interface StreamReplayResult {
  readonly frames: ReadonlyArray<CompareFrame>;
  readonly computeMs: number;
}

interface PendingRequest {
  readonly params: StreamReplayParams;
  readonly resolve: (res: StreamReplayResult) => void;
  readonly reject: (err: Error) => void;
}

let worker: Worker | null = null;
let workerUnavailable = false;
let nextId = 1;
const pending = new Map<number, PendingRequest>();

function runOnMainThread(params: StreamReplayParams): Promise<StreamReplayResult> {
  return loadNishikiWasm().then((wasm) => {
    const t0 = performance.now();
    const frames = wasm.streamReplay(params);
    const computeMs = Math.round((performance.now() - t0) * 10) / 10;
    return { frames, computeMs };
  });
}

function ensureWorker(): Worker | null {
  if (workerUnavailable || typeof Worker === "undefined") {
    return null;
  }
  if (!worker) {
    try {
      worker = new Worker(new URL("./stream-worker.ts", import.meta.url), { type: "module" });
      worker.addEventListener("message", (ev: MessageEvent<StreamWorkerResponse>) => {
        const msg = ev.data;
        const entry = pending.get(msg.id);
        if (!entry) {
          return;
        }
        pending.delete(msg.id);
        if (msg.ok) {
          entry.resolve({ frames: msg.frames, computeMs: msg.computeMs });
        } else {
          entry.reject(new Error(msg.error));
        }
      });
      worker.addEventListener("error", () => {
        workerUnavailable = true;
        worker?.terminate();
        worker = null;
        const entries = [...pending.entries()];
        pending.clear();
        const latest = entries.at(-1);
        for (const [id, entry] of entries) {
          if (latest && id === latest[0]) {
            void runOnMainThread(entry.params).then(entry.resolve, entry.reject);
          } else {
            entry.reject(new Error("Superseded stream replay request"));
          }
        }
      });
    } catch {
      workerUnavailable = true;
      return null;
    }
  }
  return worker;
}

/**
 * Computes a complete streaming replay timeline off the main thread via a
 * dedicated WebAssembly Worker, falling back cleanly to main-thread WASM if
 * the Worker fails or is unavailable.
 */
export function computeStreamReplay(params: StreamReplayParams): Promise<StreamReplayResult> {
  const activeWorker = ensureWorker();
  if (!activeWorker) {
    return runOnMainThread(params);
  }

  return new Promise<StreamReplayResult>((resolve, reject) => {
    const id = nextId++;
    pending.set(id, { params, resolve, reject });
    const req: StreamWorkerRequest = { id, params };
    activeWorker.postMessage(req);
  });
}

/**
 * Warms the stream Web Worker eagerly after first paint so switching scenarios
 * or themes completes off-thread with zero startup overhead.
 */
export function warmStreamWorker(): void {
  ensureWorker();
}
