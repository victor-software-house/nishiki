#!/usr/bin/env bun
//MISE description="No multiline text as escaped line feeds or literal .join('\\n') in TypeScript"
//MISE tags=["check"]

// CODING_STANDARDS 3.10: multiline text in Bun/TS uses fixture files (?raw) or
// `dedent`, never escaped `\n` runs or literal string arrays `.join("\n")`.
// Rust literals are enforced by `.ast-grep/rules/` under `lint:patterns`.
import { $ } from "bun";

const LITERALS = /"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`(?:[^`\\]|\\.)*`/g;
const LITERAL_LINE_JOIN =
  /\[\s*(?:(?:"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`(?:[^`\\]|\\.)*`)\s*,\s*){1,}(?:"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`(?:[^`\\]|\\.)*`)?\s*,?\s*\]\s*\.join\(\s*["']\\n["']\s*\)/g;
const EXCLUDED = [
  ":!apps/web/src/playground/fixtures/",
  ":!bench/corpus/",
  ":!oracle/inputs/",
  ":!oracle/fuzz/",
  ":!tests/oracle/",
  ":!oracle/dedent.test.ts",
  ":!mise-tasks/check/ts-literals.test.ts",
];

function hasMultilineEscapes(body: string): boolean {
  const pieces = body.replace(/\$\{(?:[^{}]|\{[^{}]*})*}/g, "x").match(/\\.|[^\\]/g) ?? [];
  const lineFeeds = pieces.filter((piece) => piece === "\\n").length;
  return lineFeeds >= 2 && pieces.some((piece) => piece !== "\\n");
}

export function findLiteralViolations(file: string, text: string): Array<string> {
  const problems: Array<string> = [];
  text.split("\n").forEach((line, index) => {
    if (/^\s*\/\//.test(line)) return;
    for (const [literal] of line.matchAll(LITERALS)) {
      if (hasMultilineEscapes(literal.slice(1, -1))) {
        problems.push(`${file}:${index + 1}: ${line.trim()}`);
        break;
      }
    }
  });
  for (const match of text.matchAll(LITERAL_LINE_JOIN)) {
    const lineNum = text.slice(0, match.index ?? 0).split("\n").length;
    problems.push(`${file}:${lineNum}: literal array .join("\\n") (use a fixture file or dedent)`);
  }
  return problems;
}

if (import.meta.main) {
  const files = (await $`git ls-files -- '*.ts' ${EXCLUDED}`.text()).split("\n").filter(Boolean);
  const problems: Array<string> = [];
  for (const file of files) {
    const text = await Bun.file(file).text();
    problems.push(...findLiteralViolations(file, text));
  }

  if (problems.length > 0) {
    console.error(problems.join("\n"));
    console.error(
      "these TS literals assemble multiline text inline; " +
        "move fixtures to files or write them with dedent (CODING_STANDARDS 3.10)",
    );
    process.exit(1);
  }
  console.log(
    `✔ no literal in ${files.length} TypeScript files spells multiline text with escaped line feeds or literal .join("\\n")`,
  );
}
