#!/usr/bin/env bun
/**
 * Smoke test against the compiled `web/public/nishiki.wasm` module verifying
 * that 32-bit WASM theme resolution, Theme::explain selectors, UTF-16 runs,
 * Auto language detection, and Fast vs ZeroFlicker stream replay work
 * end-to-end before Pages deploys.
 */

const wasmPath = new URL(
  "../wasm/target/wasm32-unknown-unknown/wasm-release/nishiki_wasm.wasm",
  import.meta.url,
);
const bytes = await Bun.file(wasmPath).arrayBuffer();
const { instance } = await WebAssembly.instantiate(bytes, {
  env: {
    nk_now_us: () => performance.now() * 1000,
  },
});
const exports = instance.exports as {
  memory: WebAssembly.Memory;
  nk_alloc: (len: number) => number;
  nk_dealloc: (ptr: number, len: number) => void;
  nk_result_ptr: () => number;
  nk_result_len: () => number;
  nk_highlight: (ptr: number, len: number) => number;
  nk_stream_open: (ptr: number, len: number) => number;
  nk_stream_step: (ptr: number, len: number) => number;
  nk_stream_replay: (ptr: number, len: number) => number;
  nk_cli: (ptr: number, len: number) => number;
};

const enc = new TextEncoder();
const dec = new TextDecoder();

function callJson(
  fn: (ptr: number, len: number) => number,
  payload: Record<string, unknown>,
): unknown {
  const input = enc.encode(JSON.stringify(payload));
  const ptr = exports.nk_alloc(input.length);
  try {
    new Uint8Array(exports.memory.buffer, ptr, input.length).set(input);
    fn(ptr, input.length);
    const outPtr = exports.nk_result_ptr();
    const outLen = exports.nk_result_len();
    return JSON.parse(dec.decode(new Uint8Array(exports.memory.buffer, outPtr, outLen)));
  } finally {
    exports.nk_dealloc(ptr, input.length);
  }
}

const rustRes = callJson(exports.nk_highlight, {
  code: 'pub fn main() { let x = 42; println!("🦀"); }',
  language: "rust",
  theme: "github-dark",
}) as Record<string, unknown>;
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

const autoRes = callJson(exports.nk_highlight, {
  code: 'pub fn main() { println!("ok"); }',
  language: "auto",
  filename: "main.rs",
  theme: "github-dark",
}) as Record<string, unknown>;
if (autoRes["resolvedLanguage"] !== "rust") {
  throw new Error(
    `nishiki.wasm Auto detection resolved ${String(autoRes["resolvedLanguage"])}; expected rust`,
  );
}

const frames = callJson(exports.nk_stream_replay, {
  scenario: "agent-uv-docker",
  theme: "github-dark",
  depth: "truecolor",
  tps: 250,
  cols: 84,
  rows: 26,
}) as Array<{
  fast: { flickers: number; ansi: string; p99_us: number; mib_s: number };
  zero: { flickers: number; ansi: string; p99_us: number; mib_s: number };
}>;
const lastFrame = frames.at(-1);
if (!Array.isArray(frames) || frames.length < 20 || !lastFrame) {
  throw new Error(`nishiki.wasm streamReplay produced only ${frames?.length ?? 0} frame(s)`);
}
if (!lastFrame.fast.ansi.includes("\x1b[38;2;")) {
  throw new Error("nishiki.wasm streamReplay ANSI output lacks TrueColor SGR escapes");
}
if (lastFrame.fast.flickers <= 0) {
  throw new Error(
    `nishiki.wasm streamReplay Fast lane reported ${lastFrame.fast.flickers} flickers; expected > 0`,
  );
}
if (lastFrame.zero.flickers !== 0) {
  throw new Error(
    `nishiki.wasm streamReplay ZeroFlicker lane reported ${lastFrame.zero.flickers} flickers; expected 0`,
  );
}

console.log(
  `✔ nishiki.wasm smoke test passed: ${styles.length} styles, ${runs.length} UTF-16 runs, ` +
    `auto->${String(autoRes["resolvedLanguage"])}, pub->${firstTok.fg} (${firstTok.fgSelector}), ` +
    `stream uv-docker ${frames.length} frames (fast flickers=${lastFrame.fast.flickers}, zero=${lastFrame.zero.flickers}, ` +
    `fast=${lastFrame.fast.mib_s.toFixed(1)} MiB/s p99=${lastFrame.fast.p99_us} us)`,
);

const opened = callJson(exports.nk_stream_open, {
  scenario: "agent-uv-docker",
  theme: "github-dark-default",
  depth: "truecolor",
  tps: 250,
  cols: 84,
  rows: 26,
}) as { totalChunks: number; totalBytes: number; totalDurationMs: number };
if (opened.totalChunks < 1000) {
  throw new Error(`nk_stream_open produced only ${opened.totalChunks} chunks; expected >= 1000`);
}
const step = callJson(exports.nk_stream_step, {
  targetMs: 2400,
  deadlineMode: "raw-delta",
  budgetUs: 5000,
  simLagUs: 0,
  forceRender: true,
}) as { dirty: boolean; bytes: number; fast: { ansi: string } };
if (!step.dirty || step.bytes <= 0 || !step.fast.ansi.includes("\x1b[38;2;")) {
  throw new Error("nk_stream_step failed to emit colored live ANSI viewport");
}
console.log(`✔ live stream session passed: ${opened.totalChunks} chunks, step@2.4s=${step.bytes}B`);

const SCENARIOS = [
  "agent-uv-docker",
  "agent-hono-workers",
  "polyglot-md",
  "recolor-stress",
  "rust-deep",
];
const SPEEDS = [60, 150, 400, 2000, 10_000, 50_000];
for (const scenario of SCENARIOS) {
  for (const tps of SPEEDS) {
    const session = callJson(exports.nk_stream_open, {
      scenario,
      theme: "github-dark-default",
      depth: "truecolor",
      tps,
      cols: 84,
      rows: 26,
    }) as { totalChunks: number; totalDurationMs: number };
    const end = callJson(exports.nk_stream_step, {
      targetMs: session.totalDurationMs,
      deadlineMode: "wait",
      budgetUs: 0,
      simLagUs: 0,
      forceRender: false,
    }) as { done: boolean; chunks: number };
    if (!end.done || end.chunks !== session.totalChunks) {
      throw new Error(
        `${scenario} at ${tps} tok/s ended at chunk ${end.chunks} of ${session.totalChunks}; expected every chunk`,
      );
    }
  }
}
console.log(`✔ every scenario ends on its last chunk at ${SPEEDS.join(", ")} tok/s`);

const helpRes = callJson(exports.nk_cli, {
  args: ["--help"],
  cols: 88,
  cwd: "/work",
  files: {},
  isStdinTty: true,
}) as { output: string; exitCode: number };
if (helpRes.exitCode !== 0 || !helpRes.output.includes("\x1b[")) {
  throw new Error("nk_cli --help failed to render styled ctl-core ANSI help");
}
const themesRes = callJson(exports.nk_cli, {
  args: ["--themes"],
  cols: 88,
  cwd: "/work",
  files: {},
  isStdinTty: true,
}) as { output: string; exitCode: number };
if (themesRes.exitCode !== 0 || !themesRes.output.includes("github-dark")) {
  throw new Error("nk_cli --themes failed to render bundled themes table");
}
const errRes = callJson(exports.nk_cli, {
  args: ["--not-a-flag"],
  cols: 88,
  cwd: "/work",
  files: {},
  isStdinTty: true,
}) as { output: string; exitCode: number };
if (errRes.exitCode !== 2 || !errRes.output.includes("\x1b[")) {
  throw new Error("nk_cli invalid flag failed to return styled ctl-core diagnostic with exit 2");
}
console.log("✔ ctl-core nishiki sandbox CLI smoke tests passed");
