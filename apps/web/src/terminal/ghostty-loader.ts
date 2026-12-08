import type { LibGhosttyVtExports } from "@victor-software-house/ghostty-wasm/abi";
import { instantiateGhosttyVt } from "@victor-software-house/ghostty-wasm/abi";
import ghosttyVtSmallWasmUrl from "@victor-software-house/ghostty-wasm/ghostty-vt-small.wasm?url";

let cachedGhosttyPromise: Promise<LibGhosttyVtExports> | null = null;
let cachedGhosttyExports: LibGhosttyVtExports | null = null;

export function ensureGhosttyReady(): Promise<void> {
  if (!cachedGhosttyPromise) {
    cachedGhosttyPromise = instantiateGhosttyVt(ghosttyVtSmallWasmUrl)
      .then((api) => {
        cachedGhosttyExports = api;
        return api;
      })
      .catch((error_: unknown) => {
        cachedGhosttyPromise = null;
        throw error_;
      });
  }
  return cachedGhosttyPromise.then(() => undefined);
}

export function getGhosttyExportsSync(): LibGhosttyVtExports | null {
  return cachedGhosttyExports;
}
