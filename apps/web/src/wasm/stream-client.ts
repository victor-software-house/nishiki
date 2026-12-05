import type { CompareFrame } from "@/stream/store";
import type { StreamReplayParams } from "@/wasm/nishiki-wasm";
import { loadNishikiWasm } from "@/wasm/nishiki-wasm";
import type { StreamWorkerRequest, StreamWorkerResponse } from "@/wasm/stream-worker";

export interface StreamReplayResult {
  readonly frames: ReadonlyArray<CompareFrame>;
  readonly computeMs: number;
}

interface PendingRequest {
  readonly resolve: (res: StreamReplayResult) => void;
  readonly reject: (err: Error) => void;
}

let worker: Worker | null = null;
let workerUnavailable = false;
let nextId = 1;
const pending = new Map<number, PendingRequest>();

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
        for (const [, entry] of pending) {
          entry.reject(new Error("Stream worker terminated"));
        }
        pending.clear();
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
 * dedicated WebAssembly Worker, falling back to main-thread WASM if Workers
 * are unavailable.
 */
export function computeStreamReplay(params: StreamReplayParams): Promise<StreamReplayResult> {
  const activeWorker = ensureWorker();
  if (!activeWorker) {
    return loadNishikiWasm().then((wasm) => {
      const t0 = performance.now();
      const frames = wasm.streamReplay(params);
      const computeMs = Math.round((performance.now() - t0) * 10) / 10;
      return { frames, computeMs };
    });
  }

  return new Promise<StreamReplayResult>((resolve, reject) => {
    const id = nextId++;
    pending.set(id, { resolve, reject });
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
