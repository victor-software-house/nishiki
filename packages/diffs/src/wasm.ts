/**
 * Diff-focused WebAssembly bridge wrapping `@victor-software-house/nishiki/wasm`.
 */

import {
  DIFF_HUNK_STRIDE,
  DIFF_LINE_STRIDE,
  DIFF_MOVE_STRIDE,
  DIFF_SPAN_STRIDE,
  DIFF_STATS_LEN,
  loadWasm,
  NishikiWasmBridge,
  type RawDiffResult,
  type WasmExports,
  type WasmSource,
} from "@victor-software-house/nishiki/wasm";

export {
  DIFF_HUNK_STRIDE,
  DIFF_LINE_STRIDE,
  DIFF_MOVE_STRIDE,
  DIFF_SPAN_STRIDE,
  DIFF_STATS_LEN,
  loadWasm,
  NishikiWasmBridge,
  type RawDiffResult,
  type WasmExports,
  type WasmSource,
};

/** Thin diff-focused wrapper over `NishikiWasmBridge`. */
export class DiffWasmBridge {
  readonly #bridge: NishikiWasmBridge;

  constructor(bridgeOrExports: NishikiWasmBridge | WasmExports) {
    this.#bridge =
      bridgeOrExports instanceof NishikiWasmBridge
        ? bridgeOrExports
        : new NishikiWasmBridge(bridgeOrExports);
  }

  /** Returns the underlying `NishikiWasmBridge`. */
  getBridge(): NishikiWasmBridge {
    return this.#bridge;
  }

  /** Computes a packed line diff and returns zero-copy `Uint32Array` views. */
  diffLinesRaw(
    oldText: string,
    newText: string,
    flags: number,
    contextLines: number,
  ): RawDiffResult {
    return this.#bridge.diffLinesRaw(oldText, newText, flags, contextLines);
  }

  /** Computes a unified diff string between `oldText` and `newText`. */
  diffUnified(oldText: string, newText: string, flags: number, contextLines: number): string {
    return this.#bridge.diffUnified(oldText, newText, flags, contextLines);
  }
}

/** Loads a `nishiki-sdk-wasm` binary and wraps it in a `DiffWasmBridge`. */
export async function loadDiffWasm(
  source: WasmSource,
  imports?: WebAssembly.Imports,
): Promise<DiffWasmBridge> {
  const bridge = await loadWasm(source, imports);
  return new DiffWasmBridge(bridge);
}
