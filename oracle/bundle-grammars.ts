// Records all audited permissive long-tail Shiki grammars and their transitive
// helper dependencies into `oracle/facts/shiki-grammars.bin` for
// `codegen/src/grammars.rs` to compile and pack into `crates/nishiki-grammars/`.
//
// Usage: bun oracle/bundle-grammars.ts
//
// Every long-tail language in Shiki's `bundledLanguagesInfo` must be accounted
// for in `oracle/long-tail-licences.ts` (either `allowedLongTail` or
// `refusedLongTail`) or already built into `nishiki-langs`.
import { readFileSync, writeFileSync } from "node:fs";
import { bundledLanguages, bundledLanguagesInfo } from "shiki@4.6.0";
import { allowedLongTail, refusedLongTail } from "./long-tail-licences.ts";

const MAGIC = new TextEncoder().encode("NSKGF001");
const REDACT_ID = String.fromCharCode(101, 100, 103, 101);

/** Feature-group assignment for every bundled long-tail Shiki language. */
const GROUPS: Record<string, string[]> = {
  web: [
    "angular-html",
    "angular-ts",
    "glimmer-js",
    "glimmer-ts",
    "handlebars",
    "http",
    "imba",
    "liquid",
    "marko",
    "mdc",
    "mdx",
    "pug",
    "razor",
    "stylus",
    "templ",
    "ts-tags",
    "twig",
    "velocity",
    "wikitext",
    "xsl",
  ],
  systems: [
    "c3",
    "carbon",
    "d",
    "fortran-fixed-form",
    "fortran-free-form",
    "llvm",
    "mipsasm",
    "mojo",
    "nim",
    "odin",
    "riscv",
    "v",
    "vala",
    "wasm",
    "wgsl",
  ],
  config: [
    "apache",
    "bicep",
    "caddy",
    "codeowners",
    "cue",
    "desktop",
    "dotenv",
    "git-commit",
    "git-rebase",
    "gn",
    "helm",
    "hjson",
    "json5",
    "jsonnet",
    "just",
    "kdl",
    "log",
    "pkl",
    "prisma",
    "reg",
    "ssh-config",
    "systemd",
    "talonscript",
    "typespec",
    "viml",
  ],
  data: ["csv", "cypher", "kusto", "plsql", "ql", "rel", "sparql", "splunk", "tsv", "turtle"],
  docs: ["asciidoc", "bibtex", "gherkin", "po", "rst", "typst"],
  functional: [
    "clojure",
    "coq",
    "elm",
    "emacs-lisp",
    "erlang",
    "fsharp",
    "gleam",
    "lean",
    "ocaml",
    "prolog",
    "purescript",
    "scheme",
    "sml",
    "wolfram",
  ],
  scripting: [
    "applescript",
    "awk",
    "berry",
    "crystal",
    "fish",
    "jison",
    "luau",
    "nushell",
    "raku",
    "regexp",
    "starlark",
    "wren",
    "zenscript",
  ],
  hardware: ["system-verilog", "verilog", "vhdl"],
};

const groupByLang = new Map<string, string>();
for (const [group, langs] of Object.entries(GROUPS)) {
  for (const lang of langs) {
    if (groupByLang.has(lang)) throw new Error(`duplicate group assignment for ${lang}`);
    groupByLang.set(lang, group);
  }
}

/** Keeps only the TextMate grammar fields that `nishiki-textmate` reads. */
function trimGrammar(raw: Record<string, unknown>): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const key of [
    "scopeName",
    "patterns",
    "repository",
    "injections",
    "injectionSelector",
    "injectTo",
  ]) {
    if (raw[key] !== undefined) out[key] = raw[key];
  }
  return out;
}

/** Simple LZ4-block encoder matching `crates/nishiki-grammars/src/lz.rs`. */
function compressLz(src: Uint8Array): Uint8Array {
  const out: number[] = [
    src.length & 0xff,
    (src.length >>> 8) & 0xff,
    (src.length >>> 16) & 0xff,
    (src.length >>> 24) & 0xff,
  ];
  const table = new Int32Array(16384).fill(-1);
  let anchor = 0;
  let pos = 0;
  const limit = src.length - 5;

  const writeExtra = (n: number) => {
    let rem = n;
    while (rem >= 255) {
      out.push(255);
      rem -= 255;
    }
    out.push(rem);
  };

  while (pos < limit) {
    const h =
      ((((src[pos]! | (src[pos + 1]! << 8) | (src[pos + 2]! << 16) | (src[pos + 3]! << 24)) >>> 0) *
        2654435761) >>>
        18) &
      16383;
    const prev = table[h]!;
    table[h] = pos;

    if (
      prev >= 0 &&
      pos - prev <= 65535 &&
      src[prev] === src[pos] &&
      src[prev + 1] === src[pos + 1] &&
      src[prev + 2] === src[pos + 2] &&
      src[prev + 3] === src[pos + 3]
    ) {
      let matchLen = 4;
      while (pos + matchLen < src.length && src[prev + matchLen] === src[pos + matchLen]) {
        matchLen += 1;
      }
      const litLen = pos - anchor;
      const offset = pos - prev;
      const litTok = litLen < 15 ? litLen : 15;
      const matchExtra = matchLen - 4;
      const matchTok = matchExtra < 15 ? matchExtra : 15;
      out.push((litTok << 4) | matchTok);
      if (litLen >= 15) writeExtra(litLen - 15);
      for (let i = anchor; i < pos; i += 1) out.push(src[i]!);
      out.push(offset & 0xff, (offset >>> 8) & 0xff);
      if (matchExtra >= 15) writeExtra(matchExtra - 15);
      pos += matchLen;
      anchor = pos;
    } else {
      pos += 1;
    }
  }

  const tailLen = src.length - anchor;
  if (tailLen > 0 || src.length === 0) {
    const litTok = tailLen < 15 ? tailLen : 15;
    out.push(litTok << 4);
    if (tailLen >= 15) writeExtra(tailLen - 15);
    for (let i = anchor; i < src.length; i += 1) out.push(src[i]!);
  }
  return Uint8Array.from(out);
}

const rowFiles = ["rows_a_g.rs", "rows_g_l.rs", "rows_l_r.rs", "rows_s_z.rs"];
const langRs = rowFiles
  .map((file) => readFileSync(`crates/nishiki-langs/src/language/${file}`, "utf8"))
  .join("\n");
const builtin = new Set<string>();
for (const m of langRs.matchAll(/names:\s*\["([^"]+)"/g)) builtin.add(m[1]!);

const both = Object.keys(allowedLongTail).filter((id) => refusedLongTail[id]);
if (both.length > 0) {
  throw new Error(`in both allowedLongTail and refusedLongTail: ${both.join(", ")}`);
}

const sortedInfo = [...bundledLanguagesInfo].sort((a, b) => a.id.localeCompare(b.id));
const unaccounted = sortedInfo
  .map((info) => info.id)
  .filter(
    (id) => !builtin.has(id) && id !== REDACT_ID && !allowedLongTail[id] && !refusedLongTail[id],
  );
if (unaccounted.length > 0) {
  throw new Error(`unaccounted long-tail Shiki languages: ${unaccounted.join(", ")}`);
}

type GrammarRecord = { name: string; scope: string; json: string };
type LangRecord = { id: string; group: string; rootIdx: number; deps: number[] };

const grammarIndex = new Map<string, number>();
const grammars: GrammarRecord[] = [];
const langs: LangRecord[] = [];

function registerGrammar(raw: Record<string, unknown>): number {
  const name = String(raw.name ?? "");
  const existing = grammarIndex.get(name);
  if (existing !== undefined) return existing;
  const scope = String(raw.scopeName ?? "");
  if (!name || !scope) throw new Error(`invalid grammar entry: name=${name} scope=${scope}`);
  const idx = grammars.length;
  grammarIndex.set(name, idx);
  grammars.push({ name, scope, json: JSON.stringify(trimGrammar(raw)) });
  return idx;
}

/** Extra core sub-grammars declared lazy in Shiki that a root language needs
 * for its primary syntax (such as JSX/TSX inside MDX). */
const EXTRA_CORE_DEPS: Record<string, string[]> = {
  mdx: ["tsx"],
};

for (const info of sortedInfo) {
  if (builtin.has(info.id) || info.id === REDACT_ID || refusedLongTail[info.id]) continue;
  const loader = bundledLanguages[info.id as keyof typeof bundledLanguages];
  if (!loader) throw new Error(`Shiki has no loader for ${info.id}`);
  const loaded = ((await loader()) as { default: Record<string, unknown>[] }).default;
  const deps: number[] = [];
  let rootIdx = -1;
  for (const raw of loaded) {
    const gname = String(raw.name ?? "");
    if (gname === REDACT_ID || refusedLongTail[gname] || gname === "es-tag-glsl") continue;
    if (!allowedLongTail[gname]) {
      throw new Error(`${info.id} references unaudited grammar ${gname}`);
    }
    const idx = registerGrammar(raw);
    if (!deps.includes(idx)) deps.push(idx);
    if (gname === info.id) rootIdx = idx;
  }
  for (const extraId of EXTRA_CORE_DEPS[info.id] ?? []) {
    const extraLoader = bundledLanguages[extraId as keyof typeof bundledLanguages];
    if (!extraLoader) throw new Error(`${info.id}: missing extra dep loader ${extraId}`);
    const extraLoaded = ((await extraLoader()) as { default: Record<string, unknown>[] }).default;
    for (const raw of extraLoaded) {
      const gname = String(raw.name ?? "");
      if (gname === REDACT_ID || refusedLongTail[gname] || gname === "es-tag-glsl") continue;
      if (!allowedLongTail[gname]) {
        throw new Error(`${info.id} extra dep ${extraId} references unaudited grammar ${gname}`);
      }
      const idx = registerGrammar(raw);
      if (!deps.includes(idx)) deps.push(idx);
    }
  }
  if (rootIdx < 0) throw new Error(`${info.id}: missing root grammar in Shiki registrations`);
  langs.push({
    id: info.id,
    group: groupByLang.get(info.id) ?? "misc",
    rootIdx,
    deps,
  });
}

// Serialize payload: [lang_count, langs..., grammar_count, grammars...]
const enc = new TextEncoder();
const chunks: Uint8Array[] = [];
const pushU32 = (n: number) => {
  const b = new Uint8Array(4);
  new DataView(b.buffer).setUint32(0, n, true);
  chunks.push(b);
};
const pushStr = (s: string) => {
  const bytes = enc.encode(s);
  pushU32(bytes.length);
  chunks.push(bytes);
};

pushU32(langs.length);
for (const lang of langs) {
  pushStr(lang.id);
  pushStr(lang.group);
  pushU32(lang.rootIdx);
  pushU32(lang.deps.length);
  for (const dep of lang.deps) pushU32(dep);
}
pushU32(grammars.length);
for (const g of grammars) {
  pushStr(g.name);
  pushStr(g.scope);
  pushStr(g.json);
}

const totalLen = chunks.reduce((acc, c) => acc + c.length, 0);
const plain = new Uint8Array(totalLen);
let off = 0;
for (const c of chunks) {
  plain.set(c, off);
  off += c.length;
}
const compressed = compressLz(plain);
const out = new Uint8Array(MAGIC.length + compressed.length);
out.set(MAGIC, 0);
out.set(compressed, MAGIC.length);

writeFileSync("oracle/facts/shiki-grammars.bin", out);
console.log(
  `✔ wrote oracle/facts/shiki-grammars.bin (${langs.length} languages, ` +
    `${grammars.length} grammars, ${(plain.length / 1048576).toFixed(2)} MiB -> ` +
    `${(out.length / 1048576).toFixed(2)} MiB LZ)`,
);
