#!/usr/bin/env bun
/**
 * Smoke test against the compiled `web/public/nishiki.wasm` module verifying
 * that 32-bit WASM theme resolution, Theme::explain selectors, UTF-16 runs,
 * and Auto language detection work end-to-end before Pages deploys.
 */

const wasmPath = new URL("./public/nishiki.wasm", import.meta.url);
const bytes = await Bun.file(wasmPath).arrayBuffer();
const { instance } = await WebAssembly.instantiate(bytes, {});
const exports = instance.exports as {
  memory: WebAssembly.Memory;
  nk_alloc: (len: number) => number;
  nk_dealloc: (ptr: number, len: number) => void;
  nk_result_ptr: () => number;
  nk_result_len: () => number;
  nk_highlight: (ptr: number, len: number) => number;
};

const enc = new TextEncoder();
const dec = new TextDecoder();

function callHighlight(payload: Record<string, unknown>): Record<string, unknown> {
  const input = enc.encode(JSON.stringify(payload));
  const ptr = exports.nk_alloc(input.length);
  try {
    new Uint8Array(exports.memory.buffer, ptr, input.length).set(input);
    exports.nk_highlight(ptr, input.length);
    const outPtr = exports.nk_result_ptr();
    const outLen = exports.nk_result_len();
    return JSON.parse(dec.decode(new Uint8Array(exports.memory.buffer, outPtr, outLen))) as Record<
      string,
      unknown
    >;
  } finally {
    exports.nk_dealloc(ptr, input.length);
  }
}

const rustRes = callHighlight({
  code: 'pub fn main() { let x = 42; println!("🦀"); }',
  language: "rust",
  theme: "github-dark",
});
const styles = rustRes["styles"] as Array<{ fg: string }>;
const lines = rustRes["lines"] as Array<{
  text: string;
  runs: Array<{ startUtf16: number; endUtf16: number; styleId: number }>;
  tokens: Array<{ fg: string; fgSelector: string | null }>;
}>;

if (!Array.isArray(styles) || styles.length < 4) {
  throw new Error(
    `nishiki.wasm github-dark resolved only ${styles?.length ?? 0} style(s); expected >= 4`,
  );
}
const firstTok = lines[0]?.tokens[0];
if (!firstTok?.fgSelector) {
  throw new Error("nishiki.wasm Theme::explain returned null fgSelector for Rust keyword 'pub'");
}

const runs = lines[0]?.runs ?? [];
if (runs.length < 4) {
  throw new Error(`nishiki.wasm produced only ${runs.length} UTF-16 run(s); expected >= 4`);
}
let prevEnd = 0;
for (const run of runs) {
  if (run.endUtf16 <= run.startUtf16 || run.startUtf16 < prevEnd) {
    throw new Error(`invalid UTF-16 run offsets: [${run.startUtf16}, ${run.endUtf16})`);
  }
  prevEnd = run.endUtf16;
}
const lineText = lines[0]?.text ?? "";
if (prevEnd !== lineText.length) {
  throw new Error(`UTF-16 runs ended at ${prevEnd}; expected exact line length ${lineText.length}`);
}

const autoRes = callHighlight({
  code: 'pub fn main() { println!("ok"); }',
  language: "auto",
  filename: "main.rs",
  theme: "github-dark",
});
if (autoRes["resolvedLanguage"] !== "rust") {
  throw new Error(
    `nishiki.wasm Auto detection resolved ${String(autoRes["resolvedLanguage"])}; expected rust`,
  );
}

console.log(
  `✔ nishiki.wasm smoke test passed: ${styles.length} styles, ${runs.length} UTF-16 runs, ` +
    `auto->${String(autoRes["resolvedLanguage"])}, pub->${firstTok.fg} (${firstTok.fgSelector})`,
);
