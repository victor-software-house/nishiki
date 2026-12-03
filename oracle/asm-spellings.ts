// Records Oniguruma's acceptance of `ß` and Latin ligature spellings for
// Assembly's case-folding word patterns into oracle/facts/asm-spellings.json.
//
// Under `(?i)`, Oniguruma folds `ß` to `ss` and Latin ligatures to their
// letters only inside one literal string of an expression.
// Rust codegen reads oracle/facts/asm-spellings.json when writing
// crates/nishiki-langs/src/asm/words.rs.
//
// Run with `bun run oracle/asm-spellings.ts` and commit the result.
import { createOnigurumaEngine } from "@shikijs/engine-oniguruma@4.6.0";
import asm from "@shikijs/langs@4.6.0/asm";
import { expand } from "./alternation.ts";
import { bundledOniguruma, writeFacts } from "./facts.ts";

type Node = {
  match?: string;
  begin?: string;
  end?: string;
  patterns?: Node[];
  include?: string;
};
type Grammar = { scopeName: string; repository: Record<string, Node>; patterns: Node[] };

const grammar = (asm as unknown as Grammar[]).find(
  (lang) => lang.scopeName === "source.asm.x86_64",
)!;
const repository = grammar.repository;
const unresolved = new Set(["string_escaped_char", "string_placeholder"]);
const dropped = (node: Node) =>
  (node.patterns?.length ?? 0) > 0 &&
  node.patterns!.every(
    (inner) => inner.include !== undefined && unresolved.has(inner.include.slice(1)),
  );
const pascal = (key: string) =>
  key
    .split(/[-_.]/)
    .map((piece) => piece.charAt(0).toUpperCase() + piece.slice(1))
    .join("");

const patterns = new Map<string, string>();
const expanding = new Set<string>();

function collect(list: Node[], context: string): string[] {
  const out: string[] = [];
  list.forEach((node, index) => {
    if (node.include !== undefined) {
      const key = node.include.slice(1);
      const target = repository[key];
      if (!target) return;
      out.push(...expandNode(target, pascal(key), true));
    } else {
      out.push(...expandNode(node, `${context}At${index}`, false));
    }
  });
  return out;
}

function expandNode(node: Node, id: string, shared: boolean): string[] {
  if (node.begin !== undefined && dropped(node)) return [];
  if (node.match !== undefined) {
    if (!patterns.has(id)) patterns.set(id, node.match);
    return [id];
  }
  if (node.begin !== undefined && node.end !== undefined) {
    if (!patterns.has(id)) {
      patterns.set(id, node.begin);
      patterns.set(`${id}End`, node.end);
      collect(node.patterns ?? [], id);
    }
    return [id];
  }
  if (node.patterns) {
    if (shared) {
      if (expanding.has(id)) return [];
      expanding.add(id);
    }
    const out = collect(node.patterns, id);
    if (shared) expanding.delete(id);
    return out;
  }
  return [];
}

collect(grammar.patterns, "Root");
const [registers, mnemonics] = grammar.patterns;
const mergedIds = collect([registers!, mnemonics!], "Root");

function pureWords(regex: string): string[] | undefined {
  const body = /^\(\?i\)\\b(.*)\\b$/.exec(regex)?.[1];
  if (body === undefined || !/^(?:[\w|()?:\[\]-]|\{\d+\})*$/.test(body)) return undefined;
  const words = expand(body.replace(/\{(\d+)\}/g, "{$1,$1}"));
  return words.every((word) => /^[0-9A-Z_a-z]+$/.test(word)) ? words : undefined;
}

const engine = await createOnigurumaEngine(import("@shikijs/engine-oniguruma@4.6.0/wasm-inlined"));

function accepts(regex: string, text: string): boolean {
  const str = engine.createString(text);
  const m = engine.createScanner([regex]).findNextMatchSync(str, 0);
  return m !== null && m.captureIndices[0]!.start === 0 && m.captureIndices[0]!.end === text.length;
}

const ligatures: [string, string[]][] = [
  ["ss", ["ß", "ẞ"]],
  ["ff", ["ﬀ"]],
  ["fi", ["ﬁ"]],
  ["fl", ["ﬂ"]],
  ["ffi", ["ﬃ"]],
  ["ffl", ["ﬄ"]],
  ["st", ["ﬆ", "ﬅ"]],
];
const kept = (s: string) => s.replaceAll("ẞ", "ß").replaceAll("ﬅ", "ﬆ");

function spellings(word: string): Map<string, string[]> {
  const out = new Map<string, string[]>();
  const go = (at: number, acc: string, changed: boolean) => {
    if (at === word.length) {
      if (changed) out.set(kept(acc), [...(out.get(kept(acc)) ?? []), acc]);
      return;
    }
    go(at + 1, acc + word[at], changed);
    for (const [letters, forms] of ligatures) {
      if (word.startsWith(letters, at)) {
        for (const form of forms) go(at + letters.length, acc + form, true);
      }
    }
  };
  go(0, "", false);
  return out;
}

function acceptedSpellings(regex: string, words: string[]): string[] {
  const out: string[] = [];
  for (const word of words) {
    for (const [spelling, forms] of spellings(word)) {
      const verdicts = new Set(forms.map((form) => accepts(regex, form)));
      if (verdicts.size > 1) throw new Error(`${regex}: the forms of ${spelling} disagree`);
      if (verdicts.has(true)) out.push(spelling);
    }
  }
  return out;
}

const spelled = new Map<string, number[]>();
mergedIds.forEach((id, index) => {
  const regex = patterns.get(id)!;
  const words = pureWords(regex)!.map((w) => w.toLowerCase());
  for (const spelling of acceptedSpellings(regex, words)) {
    spelled.set(spelling, [...new Set([...(spelled.get(spelling) ?? []), index])]);
  }
});
const merged = [...spelled.entries()]
  .sort(([a], [b]) => Buffer.compare(Buffer.from(a), Buffer.from(b)))
  .map(([spelling, owners]) => ({ spelling, owners }));

const support: Record<string, string[]> = {};
for (const [id, regex] of patterns) {
  if (!id.startsWith("SupportAt") || !regex.startsWith("(?i)")) continue;
  const m = /^\(\?i\)\\b((?:[\w|()?:\[\]-]|\\\?)*)\\b$/.exec(regex);
  if (!m) continue;
  const words = [...new Set(expand(m[1]!).map((w) => w.toLowerCase()))].sort();
  support[id] = acceptedSpellings(regex, words).sort((a, b) =>
    Buffer.compare(Buffer.from(a), Buffer.from(b)),
  );
}

writeFacts("asm-spellings", {
  measured: bundledOniguruma,
  script: "oracle/asm-spellings.ts",
  merged,
  support,
});
console.log(
  `✔ wrote asm-spellings.json (${merged.length} merged, ${Object.keys(support).length} support)`,
);
