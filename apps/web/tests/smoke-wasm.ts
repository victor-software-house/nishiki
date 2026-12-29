#!/usr/bin/env bun
/**
 * Smoke test against the compiled `nishiki_wasm.wasm` module verifying
 * that 32-bit WASM theme resolution, Theme::explain selectors, UTF-16 runs,
 * Auto language detection, and Fast vs ZeroFlicker stream replay work
 * end-to-end before Pages deploys.
 */

interface SmokeExports {
	readonly memory: WebAssembly.Memory;
	readonly nk_alloc: (len: number) => number;
	readonly nk_dealloc: (ptr: number, len: number) => void;
	readonly nk_result_ptr: () => number;
	readonly nk_result_len: () => number;
	readonly nk_highlight: (ptr: number, len: number) => number;
	readonly nk_stream_open: (ptr: number, len: number) => number;
	readonly nk_stream_step: (ptr: number, len: number) => number;
	readonly nk_stream_replay: (ptr: number, len: number) => number;
	readonly nk_cli: (ptr: number, len: number) => number;
}

interface HighlightResult {
	readonly resolvedLanguage?: string;
	readonly styles: ReadonlyArray<{ readonly fg: string }>;
	readonly lines: ReadonlyArray<{
		readonly text: string;
		readonly runs: ReadonlyArray<{
			readonly startUtf16: number;
			readonly endUtf16: number;
			readonly styleId: number;
		}>;
		readonly tokens: ReadonlyArray<{
			readonly fg: string;
			readonly fgSelector: string | null;
		}>;
	}>;
}

interface ReplayFrame {
	readonly fast: {
		readonly flickers: number;
		readonly ansi: string;
		readonly p99_us: number;
		readonly mib_s: number;
	};
	readonly zero: {
		readonly flickers: number;
		readonly ansi: string;
		readonly p99_us: number;
		readonly mib_s: number;
	};
}

interface OpenSession {
	readonly totalChunks: number;
	readonly totalBytes: number;
	readonly totalDurationMs: number;
}

interface StepResult {
	readonly dirty: boolean;
	readonly done: boolean;
	readonly chunks: number;
	readonly bytes: number;
	readonly fast: { readonly ansi: string };
}

interface CliOutput {
	readonly output: string;
	readonly exitCode: number;
}

const isObj = (value: unknown): value is object => typeof value === "object" && value !== null;

function isSmokeExports(raw: WebAssembly.Exports): raw is WebAssembly.Exports & SmokeExports {
	const mem = raw["memory"];
	return (
		isObj(mem) &&
		"buffer" in mem &&
		typeof raw["nk_alloc"] === "function" &&
		typeof raw["nk_dealloc"] === "function" &&
		typeof raw["nk_result_ptr"] === "function" &&
		typeof raw["nk_result_len"] === "function" &&
		typeof raw["nk_highlight"] === "function" &&
		typeof raw["nk_stream_open"] === "function" &&
		typeof raw["nk_stream_step"] === "function" &&
		typeof raw["nk_stream_replay"] === "function" &&
		typeof raw["nk_cli"] === "function"
	);
}

function isHighlightResult(value: unknown): value is HighlightResult {
	return (
		isObj(value) &&
		"styles" in value &&
		Array.isArray(value.styles) &&
		"lines" in value &&
		Array.isArray(value.lines)
	);
}

function isReplayFrames(value: unknown): value is ReadonlyArray<ReplayFrame> {
	return Array.isArray(value);
}

function isOpenSession(value: unknown): value is OpenSession {
	return (
		isObj(value) &&
		"totalChunks" in value &&
		typeof value.totalChunks === "number" &&
		"totalBytes" in value &&
		typeof value.totalBytes === "number" &&
		"totalDurationMs" in value &&
		typeof value.totalDurationMs === "number"
	);
}

function isStepResult(value: unknown): value is StepResult {
	return (
		isObj(value) &&
		"dirty" in value &&
		typeof value.dirty === "boolean" &&
		"done" in value &&
		typeof value.done === "boolean" &&
		"chunks" in value &&
		typeof value.chunks === "number" &&
		"bytes" in value &&
		typeof value.bytes === "number" &&
		"fast" in value &&
		isObj(value.fast) &&
		"ansi" in value.fast &&
		typeof value.fast.ansi === "string"
	);
}

function isCliOutput(value: unknown): value is CliOutput {
	return (
		isObj(value) &&
		"output" in value &&
		typeof value.output === "string" &&
		"exitCode" in value &&
		typeof value.exitCode === "number"
	);
}

const wasmPath = new URL(
	"../wasm/target/wasm32-unknown-unknown/wasm-release/nishiki_wasm.wasm",
	import.meta.url,
);
const bytes = await (await fetch(wasmPath)).arrayBuffer();
const { instance } = await WebAssembly.instantiate(bytes, {
	env: {
		nk_now_us: () => performance.now() * 1000,
	},
});
if (!isSmokeExports(instance.exports)) {
	throw new Error("Invalid nishiki WASM exports");
}
const wasmExports = instance.exports;

const enc = new TextEncoder();
const dec = new TextDecoder();

function callJson<T>(
	fn: (ptr: number, len: number) => number,
	payload: object,
	guard: (value: unknown) => value is T,
): T {
	const input = enc.encode(JSON.stringify(payload));
	const ptr = wasmExports.nk_alloc(input.length);
	try {
		new Uint8Array(wasmExports.memory.buffer, ptr, input.length).set(input);
		fn(ptr, input.length);
		const outPtr = wasmExports.nk_result_ptr();
		const outLen = wasmExports.nk_result_len();
		const parsed: unknown = JSON.parse(
			dec.decode(new Uint8Array(wasmExports.memory.buffer, outPtr, outLen)),
		);
		if (!guard(parsed)) {
			throw new Error("Unexpected nishiki WASM response");
		}
		return parsed;
	} finally {
		wasmExports.nk_dealloc(ptr, input.length);
	}
}

const rustRes = callJson(
	wasmExports.nk_highlight,
	{
		code: 'pub fn main() { let x = 42; println!("🦀"); }',
		language: "rust",
		theme: "github-dark",
	},
	isHighlightResult,
);
const { styles, lines } = rustRes;

if (styles.length < 4) {
	throw new Error(
		`nishiki.wasm github-dark resolved only ${styles.length} style(s); expected >= 4`,
	);
}
const firstTok = lines[0]?.tokens[0];
if (firstTok === undefined || firstTok.fgSelector === null || firstTok.fgSelector === "") {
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

const autoRes = callJson(
	wasmExports.nk_highlight,
	{
		code: 'pub fn main() { println!("ok"); }',
		language: "auto",
		filename: "main.rs",
		theme: "github-dark",
	},
	isHighlightResult,
);
if (autoRes.resolvedLanguage !== "rust") {
	throw new Error(
		`nishiki.wasm Auto detection resolved ${String(autoRes.resolvedLanguage)}; expected rust`,
	);
}

const frames = callJson(
	wasmExports.nk_stream_replay,
	{
		scenario: "agent-uv-docker",
		theme: "github-dark",
		depth: "truecolor",
		tps: 250,
		cols: 84,
		rows: 26,
	},
	isReplayFrames,
);
const lastFrame = frames.at(-1);
if (frames.length < 20 || !lastFrame) {
	throw new Error(`nishiki.wasm streamReplay produced only ${frames.length} frame(s)`);
}
if (!lastFrame.fast.ansi.includes("\u001b[38;2;")) {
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
		`auto->${String(autoRes.resolvedLanguage)}, pub->${firstTok.fg} (${firstTok.fgSelector}), ` +
		`stream uv-docker ${frames.length} frames (fast flickers=${lastFrame.fast.flickers}, zero=${lastFrame.zero.flickers}, ` +
		`fast=${lastFrame.fast.mib_s.toFixed(1)} MiB/s p99=${lastFrame.fast.p99_us} us)`,
);

const opened = callJson(
	wasmExports.nk_stream_open,
	{
		scenario: "agent-uv-docker",
		theme: "github-dark-default",
		depth: "truecolor",
		tps: 250,
		cols: 84,
		rows: 26,
	},
	isOpenSession,
);
if (opened.totalChunks < 1000) {
	throw new Error(`nk_stream_open produced only ${opened.totalChunks} chunks; expected >= 1000`);
}
const step = callJson(
	wasmExports.nk_stream_step,
	{
		targetMs: 2400,
		deadlineMode: "raw-delta",
		budgetUs: 5000,
		simLagUs: 0,
		forceRender: true,
	},
	isStepResult,
);
if (!step.dirty || step.bytes <= 0 || !step.fast.ansi.includes("\u001b[38;2;")) {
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
		const session = callJson(
			wasmExports.nk_stream_open,
			{
				scenario,
				theme: "github-dark-default",
				depth: "truecolor",
				tps,
				cols: 84,
				rows: 26,
			},
			isOpenSession,
		);
		const end = callJson(
			wasmExports.nk_stream_step,
			{
				targetMs: session.totalDurationMs,
				deadlineMode: "wait",
				budgetUs: 0,
				simLagUs: 0,
				forceRender: false,
			},
			isStepResult,
		);
		if (!end.done || end.chunks !== session.totalChunks) {
			throw new Error(
				`${scenario} at ${tps} tok/s ended at chunk ${end.chunks} of ${session.totalChunks}; expected every chunk`,
			);
		}
	}
}
console.log(`✔ every scenario ends on its last chunk at ${SPEEDS.join(", ")} tok/s`);

const helpRes = callJson(
	wasmExports.nk_cli,
	{
		args: ["--help"],
		cols: 88,
		cwd: "/work",
		files: {},
		isStdinTty: true,
	},
	isCliOutput,
);
if (helpRes.exitCode !== 0 || !helpRes.output.includes("\u001b[")) {
	throw new Error("nk_cli --help failed to render styled ctl-core ANSI help");
}
const themesRes = callJson(
	wasmExports.nk_cli,
	{
		args: ["--themes"],
		cols: 88,
		cwd: "/work",
		files: {},
		isStdinTty: true,
	},
	isCliOutput,
);
if (themesRes.exitCode !== 0 || !themesRes.output.includes("github-dark")) {
	throw new Error("nk_cli --themes failed to render bundled themes table");
}
const errRes = callJson(
	wasmExports.nk_cli,
	{
		args: ["--not-a-flag"],
		cols: 88,
		cwd: "/work",
		files: {},
		isStdinTty: true,
	},
	isCliOutput,
);
if (errRes.exitCode !== 2 || !errRes.output.includes("\u001b[")) {
	throw new Error("nk_cli invalid flag failed to return styled ctl-core diagnostic with exit 2");
}
console.log("✔ ctl-core nishiki sandbox CLI smoke tests passed");
