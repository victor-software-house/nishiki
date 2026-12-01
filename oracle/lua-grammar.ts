// Writes src/lua/scope.rs and src/lua/grammar.rs from the `lua` grammar
// bundled in Shiki 4.6.0 (sumneko/lua.tmbundle through microsoft/vscode, MIT).
//
// `scope.rs` defines the scope names.
// `grammar.rs` lists each rule's scopes, end pattern, and candidate patterns
// in grammar order with `include`s flattened.
// Hand-written matchers in src/lua/matchers decide whether each pattern
// matches.
//
// `ffi.cdef[[...]]` bodies include `source.c`.
// The cdef rule's end repeats the `=` level its begin read.
// Embedded C also maintains its own state.
//
// A frame carries only one value.
// The include therefore becomes a rule of its own inside the cdef rule.
// That rule adds no scope and embeds C (`CarriedState::Embed`).
// Its end, `(?=]\2])`, reads the level from the cdef rule's frame.
//
// Run with `bun run oracle/lua-grammar.ts` and commit the result; the output
// is generated, do not edit it.
import lua from "@shikijs/langs@4.6.0/lua";
import {
  arms,
  groupsCheck,
  ruleCodes,
  scopeFile,
  startTableFromCodegen,
  tooLong,
  writePatterns,
  writeRust,
} from "./rule-grammar.ts";

type Captures = Record<string, { name?: string; patterns?: unknown[] }>;
type Node = {
  name?: string;
  contentName?: string;
  match?: string;
  begin?: string;
  end?: string;
  captures?: Captures;
  beginCaptures?: Captures;
  endCaptures?: Captures;
  patterns?: Node[];
  include?: string;
};

const grammar = (
  lua as unknown as { name: string; repository: Record<string, Node>; patterns: Node[] }[]
).find((lang) => lang.name === "lua")!;
const repository = grammar.repository;
const root = { patterns: grammar.patterns } as Node;

const root_dir = new URL("..", import.meta.url).pathname;

// Scope names.

const abbreviations: Record<string, string> = {
  punctuation: "P",
  keyword: "Kw",
  constant: "Const",
  invalid: "Inv",
  storage: "Stor",
  entity: "Ent",
  variable: "Var",
  support: "Supp",
  string: "Str",
  comment: "Cmt",
  meta: "Meta",
};

function scopeIdent(name: string): string {
  const parts = name.split(".");
  if (parts[parts.length - 1] === "lua") parts.pop();
  let out = "";
  parts.forEach((part, index) => {
    for (const piece of part.split(/[-_]/)) {
      const capture = piece.charAt(0).toUpperCase() + piece.slice(1);
      out += index === 0 ? (abbreviations[piece] ?? capture) : capture;
    }
  });
  return out;
}

const scopes = new Map<string, string>([["Source", "source.lua"]]);
function scope(name: string): string {
  const ident = scopeIdent(name);
  const known = scopes.get(ident);
  if (known !== undefined && known !== name) throw new Error(`${ident}: ${known} and ${name}`);
  scopes.set(ident, name);
  return ident;
}
/** The scopes of a rule's name; an empty name, as the grammar gives the
 * `--[[@@@` comment, adds none, as in vscode-textmate. */
function scopeList(name: string | undefined): string[] {
  return name === undefined
    ? []
    : name
        .split(" ")
        .filter((part) => part !== "")
        .map(scope);
}

// Rules and patterns.

const pascal = (key: string) =>
  key
    .split(/[-_.]/)
    .map((piece) => piece.charAt(0).toUpperCase() + piece.slice(1))
    .join("");

type Pattern = {
  id: string;
  regex: string;
  act: { role: "match"; name: string[] } | { role: "begin"; rule: string } | { role: "end" };
  captures: [number, string[]][];
};
type Rule = {
  id: string;
  name: string[];
  content: string[];
  end: string;
  /** The begin capture group that the end pattern repeats, when it does. */
  backref: number | null;
  /** The language whose grammar the rule includes and its feature, when
   * nishiki lexes it. */
  embed: [string, string] | null;
  patterns: string[];
};

const patternById = new Map<string, Pattern>();
const rules = new Map<string, Rule>();

function captureList(captures: Captures | undefined): [number, string[]][] {
  if (!captures) return [];
  return Object.entries(captures)
    .map(([group, value]): [number, string[]] => {
      if (value.patterns !== undefined) throw new Error(`capture ${group}: patterns of its own`);
      return [Number(group), scopeList(value.name)];
    })
    .filter(([, names]) => names.length > 0)
    .sort((a, b) => a[0] - b[0]);
}

/** Registers a match or begin/end rule under `id`; returns the pattern id. */
function register(node: Node, id: string): string {
  const clash = patternById.get(id);
  if (clash && clash.regex !== (node.match ?? node.begin)) throw new Error(`${id} names two rules`);
  if (node.match !== undefined) {
    if (!patternById.has(id)) {
      patternById.set(id, {
        id,
        regex: node.match,
        act: { role: "match", name: scopeList(node.name) },
        captures: captureList(node.captures),
      });
    }
    return id;
  }
  if (node.begin !== undefined && node.end !== undefined) {
    if (!patternById.has(id)) {
      patternById.set(id, {
        id,
        regex: node.begin,
        act: { role: "begin", rule: id },
        captures: captureList(node.beginCaptures ?? node.captures),
      });
      patternById.set(`${id}End`, {
        id: `${id}End`,
        regex: node.end,
        act: { role: "end" },
        captures: captureList(node.endCaptures ?? node.captures),
      });
      const backrefs = [...new Set([...node.end.matchAll(/\\([1-9])/g)].map((m) => Number(m[1])))];
      if (backrefs.length > 1) throw new Error(`${id}: the end repeats more than one group`);
      const rule: Rule = {
        id,
        name: scopeList(node.name),
        content: scopeList(node.contentName),
        end: `${id}End`,
        backref: backrefs[0] ?? null,
        embed: null,
        patterns: [],
      };
      rules.set(id, rule);
      rule.patterns = flatten(node.patterns ?? [], id);
    }
    return id;
  }
  throw new Error(`${id}: neither a match nor a begin/end rule`);
}

/** The pattern ids a pattern list expands to, `include`s flattened. */
function flatten(list: Node[], context: string): string[] {
  const out: string[] = [];
  list.forEach((node, index) => {
    if (node.include === "$self" || node.include === "$base" || node.include === "source.lua") {
      out.push(...flatten(root.patterns!, "Root"));
    } else if (node.include === "source.c") {
      const id = register({ begin: "\\G", end: "(?=]\\2])" }, `${context}At${index}`);
      const rule = rules.get(id)!;
      rule.backref = null;
      rule.embed = ["C", "lang-c"];
      out.push(id);
    } else if (node.include !== undefined) {
      if (!node.include.startsWith("#")) throw new Error(`external include ${node.include}`);
      const key = node.include.slice(1);
      const target = repository[key];
      if (!target) throw new Error(`unknown include ${key}`);
      out.push(...expand(target, pascal(key)));
    } else {
      out.push(...expand(node, `${context}At${index}`));
    }
  });
  return out;
}

function expand(node: Node, id: string): string[] {
  if (node.match !== undefined || node.begin !== undefined) return [register(node, id)];
  if (node.patterns) return flatten(node.patterns, id);
  throw new Error(`${id}: empty rule`);
}

const rootPatterns = flatten(root.patterns!, "Root");
rules.set("Root", {
  id: "Root",
  name: [],
  content: [],
  end: "",
  backref: null,
  embed: null,
  patterns: rootPatterns,
});

// Output.

const list = (names: string[]) =>
  names.length ? `scopes![${names.map((n) => `S::${n}`).join(", ")}]` : "S::NO_SCOPES";

let g = `//! The grammar's rules as tables. Generated by \`oracle/lua-grammar.ts\` from
//! the \`lua\` grammar Shiki 4.6.0 bundles; do not edit.
//!
//! A [\`Pattern\`] is one regular expression of the grammar; its doc comment shows
//! which.
//! Each rule lists the patterns it tries, in the grammar's order with its
//! \`include\`s flattened.
//! So the first that matches at the earliest position wins, as in a
//! \`TextMate\` engine.

use super::engine::{Lua, embedded};
use super::scope::S;
use crate::scope::scopes;
use crate::rules;

pub(crate) type Act = rules::Act<Lua>;
pub(crate) type PatternDefinition = rules::PatternDefinition<Lua>;
pub(crate) type RuleDefinition = rules::RuleDefinition<Lua>;
pub(crate) use crate::rules::Start;

`;

const ruleList = [...rules.values()];
const patternList = [...patternById.values()];
if (ruleList.length > 256) throw new Error(`${ruleList.length} rules do not fit one byte`);

g += `/// A rule of the grammar that can be open at the end of a line.\n#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\n#[repr(u8)]\npub(crate) enum Rule {\n`;
for (const r of ruleList) g += `    ${r.id},\n`;
g += `}\n\nimpl Rule {\n    /// Every rule, in code order.\n    pub(crate) const ALL: [Rule; ${ruleList.length}] = [\n`;
for (const r of ruleList) g += `        Rule::${r.id},\n`;
g += `    ];\n\n${tooLong}    pub(crate) fn definition(self) -> RuleDefinition {\n        match self {\n`;
g += arms(
  ruleList.map((r): [string, string] => [
    r.id,
    `RuleDefinition {\n                name: ${list(r.name)},\n                content: ${list(r.content)},\n                end: ${r.end ? `Some(Pattern::${r.end})` : "None"},\n                backref: ${r.backref === null ? "None" : `Some(${r.backref})`},\n                patterns: &[${r.patterns.map((p) => `Pattern::${p}`).join(", ")}],\n            }`,
  ]),
  "Rule",
);
g += `        }\n    }\n\n    /// What a rule carries from line to line.\n    /// A rule that includes another language's grammar carries that language's state, when its feature is on.\n    /// A rule whose end repeats a begin capture group carries that group.\n    #[inline]\n    pub(crate) fn carried_state(self) -> rules::CarriedState {\n        match self {\n`;
g += arms(
  ruleList.map((r): [string, string] => [
    r.id,
    r.embed
      ? `embedded!(${r.embed[0]}, "${r.embed[1]}").map_or(rules::CarriedState::None, rules::CarriedState::Embed)`
      : r.backref === null
        ? "rules::CarriedState::None"
        : `rules::CarriedState::Backref(${r.backref})`,
  ]),
  "Rule",
);
g += `        }\n    }\n}\n\n`;

g += `/// A pattern of the grammar.\n#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\n#[repr(u16)]\npub(crate) enum Pattern {\n`;
const docs = (s: string) => {
  const one = s.replace(/\n/g, "\\n");
  return one.length > 56 ? `…` : one;
};
for (const p of patternList) {
  g += `    /// The ${p.act.role} \`${docs(p.regex).replaceAll("`", "'")}\`.\n    ${p.id},\n`;
}
g += `}\n\nimpl Pattern {\n    /// Every pattern, for the tool that compares the matchers with Oniguruma.\n    #[cfg(all(test, feature = "json"))]\n    pub(crate) const ALL: [Pattern; ${patternList.length}] = [\n${patternList.map((p) => `        Pattern::${p.id},\n`).join("")}    ];\n\n${tooLong}    pub(crate) fn definition(self) -> PatternDefinition {\n        match self {\n`;
g += arms(
  patternList.map((p): [string, string] => {
    const act =
      p.act.role === "match"
        ? `Act::Match(${list(p.act.name)})`
        : p.act.role === "begin"
          ? `Act::Begin(Rule::${p.act.rule})`
          : "Act::End";
    const captures = p.captures.map(([n, names]) => `(${n}, ${list(names)})`).join(", ");
    return [
      p.id,
      `PatternDefinition {\n                act: ${act},\n                captures: &[${captures}],\n                nested: &[],\n            }`,
    ];
  }),
  "Pattern",
);
g += `        }\n    }\n}\n`;

await writePatterns("lua", patternList);
g += await startTableFromCodegen("lua", patternList);
g += groupsCheck(
  "Lua",
  patternList.flatMap((p) => p.captures.map(([n]) => n)),
);
g += ruleCodes("Lua", "LUA");

await writeRust(`${root_dir}crates/nishiki-langs/src/lua/grammar.rs`, g);

const s = scopeFile("lua-grammar.ts", "LUA", scopes);
await writeRust(`${root_dir}crates/nishiki-langs/src/lua/scope.rs`, s);

// With RX_DUMP set to a file, writes each pattern for oracle/onig.ts. An end
// that repeats a group of its begin, as `]\1]` does, is left out: its text
// comes from the line that opened the rule, which a probe case does not have.
if (Bun.env["RX_DUMP"]) {
  await Bun.write(
    Bun.env["RX_DUMP"],
    patternList
      .filter((p) => !(p.act.role === "end" && /\\[1-9]/.test(p.regex)))
      .map((p) => JSON.stringify({ id: p.id, regex: p.regex, groups: p.captures.map(([n]) => n) }))
      .join("\n") + "\n",
  );
}
console.log(`${ruleList.length} rules, ${patternList.length} patterns, ${scopes.size} scopes`);
