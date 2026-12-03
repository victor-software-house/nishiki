// The languages an engine grammar can hand a region to: every language nishiki
// lexes by hand. The keys are Shiki's ids. Design section 14 of
// `openspec/changes/engine-handoff` describes the hand-off.
//
// Both this script and the Rust linker read the list from `languages!` in
// `src/language.rs`, so new languages stay in sync.
// `oracle/coverage.ts` checks each row's scope against Shiki's grammar.
//
// A spec lists handed-off languages after `>`, as in `haml>ruby>javascript`.
// Including one of their grammars becomes a hand-off instead of copying its
// rules.
// That table therefore needs no licence entry for the handed-off grammar.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** A language an engine grammar can hand a region to. */
type HandLexed = {
  /** The root scope of Shiki's grammar for it. */
  scope: string;
  /** Its `Language` variant. */
  variant: string;
  /** The variants of the languages whose text its lexer also lexes. */
  reads: string[];
  /** Whether its lexer can halt where the grammar takes the line back. */
  halts: boolean;
};

const rowFiles = ["rows_a_g.rs", "rows_g_l.rs", "rows_l_r.rs", "rows_s_z.rs"];
const table = rowFiles
  .map((file) =>
    readFileSync(
      fileURLToPath(new URL(`../crates/nishiki-langs/src/language/${file}`, import.meta.url)),
      "utf8",
    ),
  )
  .join("\n");
const row = new RegExp(
  [
    String.raw`\n +([A-Z][A-Za-z0-9]*) \{`,
    String.raw`\s*feature: "[^"]+",`,
    String.raw`\s*names: \["([^"]+)"[^\]]*\],`,
    String.raw`\s*scope: "([^"]+)",`,
  ].join(""),
  "g",
);

const matches = [...table.matchAll(row)];

/** The text of the row that `matches[i]` starts, which ends where the next row starts. */
const bodyOf = (i: number): string =>
  table.slice(matches[i].index, matches[i + 1]?.index ?? table.length);

/** The `reads` list of a row's text. */
const readsOf = (body: string): string[] =>
  body
    .match(/\breads: \[([^\]]+)\]/)?.[1]
    .split(",")
    .map((name) => name.trim()) ?? [];

export const handLexed: Record<string, HandLexed> = Object.fromEntries(
  matches.map(([, variant, id, scope], i) => {
    const body = bodyOf(i);
    return [id, { scope, variant, reads: readsOf(body), halts: /\bhalts: true\b/.test(body) }];
  }),
);

const features = table.match(/\bfeature: "/g)?.length ?? 0;
if (Object.keys(handLexed).length !== features) {
  const read = Object.keys(handLexed).length;
  throw new Error(`src/language.rs: read ${read} of ${features} languages! rows`);
}
