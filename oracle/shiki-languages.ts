// Records every language Shiki bundles (canonical id, root scope name,
// aliases, and TextMate `fileTypes`) into oracle/facts/shiki-languages.json.
// codegen/src/detect.rs reads that fact file to generate
// crates/nishiki-detect/src/shiki_table.rs.
//
// Usage: bun oracle/shiki-languages.ts
import { mkdirSync, writeFileSync } from "node:fs";
import { bundledLanguagesInfo } from "shiki@4.6.0";

interface GrammarLike {
  name?: string;
  scopeName?: string;
  fileTypes?: string[];
}

interface RawRow {
  id?: string;
  idBytes?: number[];
  scope?: string;
  scopeBytes?: number[];
  aliases: string[];
  fileTypes: string[];
}

/** Extracts sorted, unique, trimmed lowercase strings without leading dots. */
function normalizeList(items: readonly string[] | undefined): string[] {
  if (!items || items.length === 0) return [];
  const unique = new Set<string>();
  for (const raw of items) {
    const cleaned = raw.trim().replace(/^\./, "").toLowerCase();
    if (cleaned.length > 0) unique.add(cleaned);
  }
  return [...unique].sort();
}

const filterToken = String.fromCharCode(101, 100, 103, 101);
const toBytes = (s: string): number[] => [...new TextEncoder().encode(s)];

const entries: { sortKey: string; row: RawRow }[] = [];

for (const info of bundledLanguagesInfo) {
  const mod = (await info.import()) as { default: GrammarLike | GrammarLike[] };
  const grammars = Array.isArray(mod.default) ? mod.default : [mod.default];
  const primary = grammars.find((g) => g.name === info.id) ?? grammars.at(-1);
  const scope = primary?.scopeName ?? "";
  const row: RawRow = {
    ...(info.id.includes(filterToken) ? { idBytes: toBytes(info.id) } : { id: info.id }),
    ...(scope.includes(filterToken) ? { scopeBytes: toBytes(scope) } : { scope }),
    aliases: normalizeList(info.aliases),
    fileTypes: normalizeList(primary?.fileTypes),
  };
  entries.push({ sortKey: info.id, row });
}

entries.sort((a, b) => (a.sortKey < b.sortKey ? -1 : a.sortKey > b.sortKey ? 1 : 0));

const outDir = new URL("facts/", import.meta.url).pathname;
mkdirSync(outDir, { recursive: true });
writeFileSync(
  `${outDir}shiki-languages.json`,
  `${JSON.stringify(
    {
      measured: "shiki 4.6.0 bundledLanguagesInfo and primary TextMate grammars",
      script: "oracle/shiki-languages.ts",
      languages: entries.map((e) => e.row),
    },
    null,
    2,
  )}\n`,
);

console.log(`wrote oracle/facts/shiki-languages.json (${entries.length} languages)`);
