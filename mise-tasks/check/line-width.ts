#!/usr/bin/env bun
//MISE description="Warn on lines past 100 characters and fail past 140, outside exempt forms"

// mise-tasks/lib/line-width.ts defines the bounds and the exempt line forms.
// bench/corpus, oracle/inputs, and tests/oracle contain third-party text and oracle output.
import { $ } from "bun";
import { checkLines, FAIL_WIDTH, WARN_WIDTH } from "../lib/line-width.ts";

const covered = ["*.rs", "*.ts", "*.sh", "*.toml", "*.yml", "*.yaml", "*.json"];
const corpora = [":!bench/corpus/", ":!oracle/inputs/", ":!tests/oracle/"];
const files = (await $`git ls-files -- ${covered} ${corpora}`.text()).split("\n").filter(Boolean);
const texts = new Map<string, string>();
for (const file of files) texts.set(file, await Bun.file(file).text());

const warnings: string[] = [];
const errors: string[] = [];
for (const [file, text] of texts) {
  const result = checkLines(file, text);
  warnings.push(...result.warnings);
  errors.push(...result.errors);
}
for (const warning of warnings) {
  console.error(`▲ ${warning} (warns over ${WARN_WIDTH}, fails over ${FAIL_WIDTH})`);
}
if (errors.length > 0) {
  console.error(errors.join("\n"));
  console.error(`these lines pass ${FAIL_WIDTH} characters; break them (CODING_STANDARDS 3.10)`);
  process.exit(1);
}
console.log(
  `✔ every line of ${files.length} files fits in ${FAIL_WIDTH} characters` +
    ` (${warnings.length} warnings over ${WARN_WIDTH})`,
);
