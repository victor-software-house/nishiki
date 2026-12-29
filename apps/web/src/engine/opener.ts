import honoWorkersSample from "@wasm/src/assets/hono-cloudflare-workers.md?raw";
import polyglotSample from "@wasm/src/assets/polyglot.md?raw";
import recolorStressSample from "@wasm/src/assets/recolor-stress.rs?raw";
import rustDeepSample from "@wasm/src/assets/rust-deep.rs?raw";
import uvDockerSample from "@wasm/src/assets/uv-docker.md?raw";
import type { FromOpener, ToOpener } from "@/engine/protocol";
import { chaptersOf, weave } from "@/engine/rows";
import type { Part } from "@/engine/rows";
import { Nishiki, SAMPLES } from "@/engine/wasm";

/**
 * Compiles nishiki and prepares documents, away from the page. It never draws: a document is ready
 * before the page starts to move with it.
 */
interface WorkerPost {
	postMessage(message: FromOpener): void;
}
const isWorkerScope = (scope: unknown): scope is WorkerPost =>
	typeof scope === "object" &&
	scope !== null &&
	"postMessage" in scope &&
	typeof scope.postMessage === "function";
const post = (message: FromOpener) => {
	const scope: unknown = self;
	if (isWorkerScope(scope)) {
		scope.postMessage(message);
	}
};

const SAMPLE_TEXTS: Readonly<Record<string, string>> = {
	"hono-cloudflare-workers.md": honoWorkersSample,
	"polyglot.md": polyglotSample,
	"recolor-stress.rs": recolorStressSample,
	"rust-deep.rs": rustDeepSample,
	"uv-docker.md": uvDockerSample,
};

let engine: Promise<Nishiki> | null = null;
let base = "";

async function start(): Promise<Nishiki> {
	const module = await Nishiki.compile(base);
	const nishiki = await Nishiki.from(module);
	post({ kind: "ready", catalog: nishiki.catalog(), module });
	return nishiki;
}

async function open({
	id,
	scenario,
	theme: name,
	tps,
}: Extract<ToOpener, { kind: "open" }>): Promise<void> {
	if (!engine) {
		throw new Error("Opener has not started");
	}
	const nishiki = await engine;
	const { themes, scenarios } = nishiki.catalog();
	const theme = themes.find((t) => t.name === name) ?? themes[0];
	if (!theme) {
		throw new Error(`No theme available for "${name}"`);
	}
	const matched = SAMPLES.filter((s) => scenario === "all" || s.scenario === scenario);
	const wanted = matched.length > 0 ? matched : SAMPLES;
	const encoder = new TextEncoder();
	const parts = wanted.map(({ scenario: known, file }): Part => {
		const entry = scenarios.find((s) => s.id === known);
		if (!entry) {
			throw new Error(`Unknown scenario "${known}"`);
		}
		const code = SAMPLE_TEXTS[file] ?? "";
		const { themeFg, styles, lines } = nishiki.highlight({
			code,
			language: entry.language,
			theme: theme.name,
		});
		return {
			scenario: entry,
			file,
			bytes: encoder.encode(code).length,
			doc: { themeFg, styles, lines: lines.map(({ text: line, runs }) => ({ text: line, runs })) },
		};
	});
	const began = performance.now();
	for (const part of parts) {
		nishiki.step(
			nishiki.open({ scenario: part.scenario.id, theme: theme.name, tps }).totalDurationMs,
		);
	}
	const passMs = performance.now() - began;
	post({
		kind: "document",
		id,
		theme,
		parts,
		passMs,
		chapters: chaptersOf(parts),
		cloth: weave(parts),
	});
}

self.onmessage = ({ data }: MessageEvent<ToOpener>) => {
	const work = data.kind === "start" ? ((base = data.base), (engine = start())) : open(data);
	work.catch((error: unknown) => post({ kind: "error", message: String(error) }));
};
