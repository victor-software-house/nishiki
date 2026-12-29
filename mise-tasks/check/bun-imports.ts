#!/usr/bin/env bun
//MISE description="Each npm import in a Bun script names the version package.json pins"
//MISE tags=["check"]

// Bun's auto-install reads a package version from its import specifier, such
// as `shiki@4.6.2`, and resolves transitive dependencies from `bun.lock`.
// Because `bun.lock` covers only the packages in `package.json`, any other
// import resolves outside the lockfile.
// `bench/corpus` and `oracle/inputs` contain source fixtures and are skipped.
import { $ } from "bun";

const pinned: Record<string, string> = (await Bun.file("package.json").json()).dependencies;
const transpiler = new Bun.Transpiler({ loader: "ts" });
const scripts = (
  await $`git ls-files -- '*.ts' ':!bench/corpus/' ':!oracle/inputs/' ':!apps/web/' ':!packages/'`.text()
)
  .split("\n")
  .filter(Boolean);
const problems: string[] = [];
for (const script of scripts) {
  for (const { path } of transpiler.scanImports(
    (await Bun.file(script).text()).replace(/^#!.*/, ""),
  )) {
    if (path.startsWith(".") || path === "bun" || /^(node|bun):/.test(path)) continue;
    const versioned = /^((?:@[^/]+\/)?[^/@]+)@([^/]+)/.exec(path);
    if (!versioned) problems.push(`${script}: ${path} names no version`);
    else if (pinned[versioned[1]] !== versioned[2])
      problems.push(
        `${script}: ${path}, but package.json pins ${versioned[1]} at ` +
          `${pinned[versioned[1]] ?? "no version"}`,
      );
  }
}
if (problems.length > 0) {
  for (const problem of problems) console.error(`✘ ${problem}`);
  process.exit(1);
}
console.log(`✔ every npm import in ${scripts.length} scripts is pinned in package.json`);
