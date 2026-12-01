// Writes `win` and `mdw` differential corpora for every grammar Shiki bundles,
// for `every_shiki_grammar_fuzz_matches_shiki` in
// `crates/nishiki/src/textmate_tests/fuzz.rs`.
//
// Usage: bun oracle/fidelity-fuzz.ts <out dir> <win|mdw> <seed> <count> [<language id>...]
//
// With no language id, it runs every language in Shiki's `bundledLanguagesInfo`.
// The output directory contains:
// - `grammars/<name>.json`: each grammar Shiki loads for the checked languages;
// - `corpora/<id>/<mode><seed>-<n>.txt`: Shiki's scopes for each mutated document;
// - `manifest.json`: per language, its root scope, grammars, and document paths.
//
// Each source text comes from `NISHIKI_SOURCES` through `sources.ts`, matching
// `oracle/fidelity.ts`.
import { bundledLanguages, bundledLanguagesInfo, createHighlighter } from "shiki@4.6.0";
import { mkdirSync } from "node:fs";
import { fixture } from "./fixture.ts";
import { extrasOf, fuzzTexts } from "./fuzz-texts.ts";
import { samples, standIns } from "./inputs.ts";
import { sourceText } from "./sources.ts";

/** One language's corpus entry in `manifest.json`. */
type FuzzEntry = {
  id: string;
  mode: "win" | "mdw";
  seed: number;
  scope: string;
  grammars: string[];
  docs: string[];
};

const [out, modeArg, seedArg, countArg, ...only] = process.argv.slice(2);
if (!out || (modeArg !== "win" && modeArg !== "mdw") || !seedArg || !countArg) {
  console.error(
    "usage: bun oracle/fidelity-fuzz.ts <out dir> <win|mdw> <seed> <count> [<language id>...]",
  );
  process.exit(2);
}
const mode = modeArg;
const seed = Number(seedArg);
const count = Number(countArg);
mkdirSync(`${out}/grammars`, { recursive: true });
mkdirSync(`${out}/corpora`, { recursive: true });

const ids = only.length > 0 ? only : bundledLanguagesInfo.map((language) => language.id);
const writtenGrammars = new Set<string>();

/** Writes every grammar registration of `id` once and returns its scope and names. */
async function dumpGrammars(id: string): Promise<{ scope: string; names: string[] }> {
  const loader = bundledLanguages[id as keyof typeof bundledLanguages];
  if (!loader) throw new Error(`Shiki has no language ${id}`);
  const registrations = (await loader()).default;
  const names: string[] = [];
  for (const grammar of registrations) {
    names.push(grammar.name);
    if (!writtenGrammars.has(grammar.name)) {
      writtenGrammars.add(grammar.name);
      await Bun.write(`${out}/grammars/${grammar.name}.json`, JSON.stringify(grammar));
    }
  }
  return {
    scope: String(registrations[registrations.length - 1].scopeName),
    names,
  };
}

const markdownInfo = mode === "mdw" ? await dumpGrammars("markdown") : undefined;
const manifest: FuzzEntry[] = [];

for (const id of ids) {
  const url = standIns[id] ?? `${samples}/${id}.sample`;
  const text = (await sourceText(url)).replaceAll("\r\n", "\n");
  const extras = await extrasOf(id);
  const documents = fuzzTexts(id, mode, seed, count, extras, [text]);

  const langInfo = await dumpGrammars(id);
  const grammars = markdownInfo
    ? [...new Set([...markdownInfo.names, ...langInfo.names])]
    : langInfo.names;
  const scope = markdownInfo ? markdownInfo.scope : langInfo.scope;
  const loadLangs = mode === "mdw" && id !== "markdown" ? ["markdown", id] : [id];
  const docLang = mode === "mdw" ? "markdown" : id;

  mkdirSync(`${out}/corpora/${id}`, { recursive: true });
  const highlighter = await createHighlighter({ langs: loadLangs, themes: ["github-dark"] });
  const docs: string[] = [];
  for (const [n, doc] of documents.entries()) {
    const rel = `corpora/${id}/${mode}${seed}-${String(n).padStart(5, "0")}.txt`;
    await Bun.write(`${out}/${rel}`, fixture(highlighter, doc, docLang));
    docs.push(rel);
  }
  highlighter.dispose();
  manifest.push({ id, mode, seed, scope, grammars, docs });
  console.log(`✔ ${id}: ${docs.length} ${mode} docs (seed ${seed})`);
}

await Bun.write(`${out}/manifest.json`, `${JSON.stringify(manifest, null, 2)}\n`);
