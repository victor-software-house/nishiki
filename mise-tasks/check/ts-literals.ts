#!/usr/bin/env bun
//MISE description="No multiline text as escaped line feeds in Bun/TypeScript scripts"
//MISE tags=["check"]

// CODING_STANDARDS 3.10: multiline text in Bun scripts uses `dedent` from
// `oracle/dedent.ts`, never a literal with two or more escaped line feeds.
// Rust literals are enforced by `.ast-grep/rules/` under `lint:patterns`.
import { $ } from "bun";

const LITERALS = /"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`(?:[^`\\]|\\.)*`/g;
const EXCLUDED = [
  ":!bench/corpus/",
  ":!oracle/inputs/",
  ":!oracle/fuzz/",
  ":!tests/oracle/",
  ":!oracle/dedent.test.ts",
];

function hasMultilineEscapes(body: string): boolean {
  const pieces = body.replace(/\$\{(?:[^{}]|\{[^{}]*})*}/g, "x").match(/\\.|[^\\]/g) ?? [];
  const lineFeeds = pieces.filter((piece) => piece === "\\n").length;
  return lineFeeds >= 2 && pieces.some((piece) => piece !== "\\n");
}

const files = (await $`git ls-files -- '*.ts' ${EXCLUDED}`.text()).split("\n").filter(Boolean);
const problems: string[] = [];
for (const file of files) {
  const text = await Bun.file(file).text();
  text.split("\n").forEach((line, index) => {
    if (/^\s*\/\//.test(line)) return;
    for (const [literal] of line.matchAll(LITERALS)) {
      if (hasMultilineEscapes(literal.slice(1, -1))) {
        problems.push(`${file}:${index + 1}: ${line.trim()}`);
        break;
      }
    }
  });
}

if (problems.length > 0) {
  console.error(problems.join("\n"));
  console.error(
    "these TS literals spell multiline text with escaped line feeds; " +
      "write them with dedent (CODING_STANDARDS 3.10)",
  );
  process.exit(1);
}
console.log(
  `✔ no literal in ${files.length} TypeScript files spells multiline text with escaped line feeds`,
);
await $`ast-grep scan --globs '*.ts' --error=unused-suppression --error=no-suppress-all`;
