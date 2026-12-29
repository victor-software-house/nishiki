#!/usr/bin/env node
// Check Vite+ setup.
import { existsSync, readFileSync } from "node:fs";
import process from "node:process";

const supersededConfigs = [
	".oxfmtrc.json",
	"oxlint.config.ts",
	"vitest.config.ts",
	"tsdown.config.ts",
];

const supersededPackages = ["oxlint", "oxfmt", "tsdown", "tsrs", "vitest"];

let failed = false;

for (const file of supersededConfigs) {
	if (existsSync(file)) {
		process.stderr.write(
			`error: remove superseded config ${file}; configure it in vite.config.ts\n`,
		);
		failed = true;
	}
}

if (existsSync("package.json")) {
	const pkg = JSON.parse(readFileSync("package.json", "utf8"));
	const found = [];
	for (const section of ["dependencies", "devDependencies"]) {
		const deps = pkg[section] ?? {};
		for (const name of supersededPackages) {
			if (Object.hasOwn(deps, name)) {
				found.push(`${section}.${name}`);
			}
		}
	}
	if (found.length > 0) {
		process.stderr.write(
			`error: remove superseded standalone packages (${found.join(", ")}); vite-plus provides them\n`,
		);
		failed = true;
	}
}

if (failed) {
	process.exitCode = 1;
}
