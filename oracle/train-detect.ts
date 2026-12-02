// Offline trainer and repo-disjoint evaluator for nishiki-detect's content
// classifier.
//
// Reads permissive source files from `tests/oracle/<lang>/*.txt` and groups
// them by upstream repo from `tests/oracle/SOURCES.md` for a repo-disjoint
// train/eval split. Selects top features first, trains an L2-regularized
// multinomial linear model with `isqrt(matched)` normalization, quantizes
// weights to `i8` and biases to `i16`, writes `oracle/facts/detect-model.json`,
// and prints held-out metrics.
//
// Usage: bun oracle/train-detect.ts
import { mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const REPO_ROOT = new URL("..", import.meta.url).pathname;
const ORACLE_DIR = join(REPO_ROOT, "tests/oracle");
const SOURCES_MD = join(ORACLE_DIR, "SOURCES.md");
const OUT_FACT = join(REPO_ROOT, "oracle/facts/detect-model.json");

/** Languages targeted by the content classifier (plus sentinel `plaintext`). */
const TARGET_LANGS = [
  "asm",
  "astro",
  "bat",
  "blade",
  "c",
  "cmake",
  "coffee",
  "common-lisp",
  "cpp",
  "csharp",
  "css",
  "dart",
  "diff",
  "docker",
  "elixir",
  "erb",
  "gdscript",
  "go",
  "graphql",
  "hack",
  "haml",
  "haskell",
  "hcl",
  "hlsl",
  "html",
  "ini",
  "java",
  "javascript",
  "jinja",
  "json",
  "jsonc",
  "jsonl",
  "jsx",
  "julia",
  "kotlin",
  "latex",
  "less",
  "lua",
  "make",
  "markdown",
  "matlab",
  "mermaid",
  "nix",
  "objective-c",
  "objective-cpp",
  "pascal",
  "perl",
  "php",
  "postcss",
  "powershell",
  "proto",
  "python",
  "r",
  "ruby",
  "rust",
  "sass",
  "scala",
  "scss",
  "shaderlab",
  "shellscript",
  "sql",
  "svelte",
  "swift",
  "tex",
  "toml",
  "tsx",
  "typescript",
  "vb",
  "vue",
  "xml",
  "yaml",
  "zig",
  "plaintext",
] as const;

const PLAINTEXT_IDX = TARGET_LANGS.length - 1;
const NUM_LANGS = TARGET_LANGS.length;
const MAX_WINDOW_BYTES = 4096;
const BITSET_MASK = 8191;

// Must match `crates/nishiki-detect/src/content.rs` byte-for-byte.
function fnv1aTag(tag: number, bytes: Uint8Array, start: number, end: number): number {
  let h = 0x811c9dc5;
  h ^= tag & 0xff;
  h = Math.imul(h, 0x01000193) >>> 0;
  for (let i = start; i < end; i++) {
    h ^= bytes[i];
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h >>> 0;
}

function fnv1aTagLower(tag: number, bytes: Uint8Array, start: number, end: number): number {
  let h = 0x811c9dc5;
  h ^= tag & 0xff;
  h = Math.imul(h, 0x01000193) >>> 0;
  for (let i = start; i < end; i++) {
    const b = bytes[i];
    const lb = b >= 65 && b <= 90 ? b + 32 : b;
    h ^= lb;
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h >>> 0;
}

const encoder = new TextEncoder();

function fnv1aStr(tag: number, s: string): number {
  const b = encoder.encode(s);
  return fnv1aTag(tag, b, 0, b.length);
}

/** Integer square root matching Rust's `u32::isqrt`. */
function isqrt(n: number): number {
  return Math.floor(Math.sqrt(Math.max(1, n)));
}

/** Skips leading blank and comment-header lines (matching content.rs). */
function skipLeadingComments(text: string): { slice: string; allComments: boolean } {
  const len = text.length;
  let pos = 0;
  let inBlockComment = false;
  let inHtmlComment = false;

  while (pos < len) {
    let lineEnd = text.indexOf("\n", pos);
    const nextPos = lineEnd === -1 ? len : lineEnd + 1;
    if (lineEnd === -1) lineEnd = len;
    const rawLine = text.slice(pos, lineEnd).replace(/\r$/, "");
    const t = rawLine.trim();

    if (t.length === 0) {
      pos = nextPos;
      continue;
    }
    if (inBlockComment) {
      if (t.includes("*/")) inBlockComment = false;
      pos = nextPos;
      continue;
    }
    if (inHtmlComment) {
      if (t.includes("-->")) inHtmlComment = false;
      pos = nextPos;
      continue;
    }
    if (t.startsWith("/*")) {
      if (!t.includes("*/")) inBlockComment = true;
      pos = nextPos;
      continue;
    }
    if (t.startsWith("<!--")) {
      if (!t.includes("-->")) inHtmlComment = true;
      pos = nextPos;
      continue;
    }
    if (t.startsWith("//") && !t.startsWith("///")) {
      pos = nextPos;
      continue;
    }
    if (t.startsWith("--") && t !== "---" && !t.startsWith("--- ")) {
      pos = nextPos;
      continue;
    }
    if (t.startsWith("#") && isHashLicenseHeader(t)) {
      pos = nextPos;
      continue;
    }
    return { slice: text.slice(pos), allComments: false };
  }
  return { slice: "", allComments: true };
}

function isHashLicenseHeader(trimmed: string): boolean {
  if (
    trimmed.startsWith("#!") ||
    trimmed.startsWith("#[") ||
    trimmed.startsWith("#![") ||
    trimmed.startsWith("#include") ||
    trimmed.startsWith("#define") ||
    trimmed.startsWith("#ifdef") ||
    trimmed.startsWith("#ifndef") ||
    trimmed.startsWith("#pragma") ||
    trimmed.startsWith("#if ") ||
    trimmed.startsWith("#endif")
  ) {
    return false;
  }
  const lower = trimmed.toLowerCase();
  return (
    lower.includes("copyright") ||
    lower.includes("spdx-license") ||
    lower.includes("licensed under") ||
    lower.includes("all rights reserved") ||
    lower.includes("permission is hereby") ||
    lower.includes("mit license") ||
    lower.includes("apache license") ||
    lower.includes("bsd ")
  );
}

const PROSE_WORDS = new Set([
  "the",
  "and",
  "that",
  "with",
  "this",
  "from",
  "have",
  "which",
  "their",
  "would",
  "there",
  "about",
  "into",
  "more",
  "other",
  "these",
  "been",
  "also",
  "when",
  "only",
  "than",
  "because",
  "should",
  "without",
  "through",
  "shall",
  "under",
  "software",
  "license",
  "copyright",
  "warranty",
  "however",
  "between",
  "every",
  "where",
]);

/** Single-pass feature extractor (bit-exact with crates/nishiki-detect/src/content.rs). */
function extractFeatures(text: string): number[] {
  const { slice, allComments } = skipLeadingComments(text);
  if (allComments || slice.length === 0) return [];

  const fullBytes = encoder.encode(slice);
  const winLen = Math.min(fullBytes.length, MAX_WINDOW_BYTES);
  const bytes = fullBytes.subarray(0, winLen);

  const seen = new Uint8Array(BITSET_MASK + 1);
  const feats: number[] = [];
  const pushFeat = (h: number) => {
    const slot = h & BITSET_MASK;
    if (seen[slot] === 0) {
      seen[slot] = 1;
      feats.push(h >>> 0);
    }
  };
  const pushMarker = (name: string) => pushFeat(fnv1aStr(4, name));

  let lineStart = true;
  let totalWords = 0;
  let proseWords = 0;
  let codePunct = 0;
  let braces = 0;
  let semis = 0;
  let angleTags = 0;
  let sentences = 0;
  let cssDecls = 0;
  let lineComments = 0;
  let jsonKeys = 0;
  let yamlKeys = 0;
  let tomlKeys = 0;
  let tripleDashes = 0;
  let dollarVars = 0;
  let tsTypes = 0;
  let jsxClose = 0;
  let svelteBlock = 0;
  let lessVars = 0;
  let bladeDirs = 0;
  let i = 0;

  while (i < winLen) {
    const b = bytes[i];
    if (b === 10 || b === 13) {
      lineStart = true;
      i++;
      continue;
    }
    if (b === 32 || b === 9) {
      i++;
      continue;
    }

    if (lineStart) {
      if (b === 91) {
        let j = i + 1;
        while (j < winLen && bytes[j] !== 10 && bytes[j] !== 93) j++;
        if (j < winLen && bytes[j] === 93 && j > i + 1 && j - i <= 40) {
          pushMarker("line_bracket_header");
          tomlKeys++;
        }
      } else if (b === 60) {
        pushMarker("line_lt");
      } else if (b === 45 && i + 1 < winLen && bytes[i + 1] === 32) {
        pushMarker("line_dash_item");
      } else if (b === 43 && i + 2 < winLen && bytes[i + 1] === 43 && bytes[i + 2] === 43) {
        pushMarker("line_diff_plus3");
      } else if (b === 45 && i + 2 < winLen && bytes[i + 1] === 45 && bytes[i + 2] === 45) {
        pushMarker("line_triple_dash");
        tripleDashes++;
      } else if (b === 64 && i + 1 < winLen && bytes[i + 1] === 64) {
        pushMarker("line_diff_hunk");
      } else if (b === 35 && i + 1 < winLen && (bytes[i + 1] === 32 || bytes[i + 1] === 35)) {
        pushMarker("line_md_heading");
      } else if (b === 92 && i + 1 < winLen && isAsciiAlpha(bytes[i + 1])) {
        pushMarker("line_latex_cmd");
      } else if (b === 46 && i + 1 < winLen && isAsciiAlpha(bytes[i + 1])) {
        pushMarker("line_dot_selector");
      } else if (b === 36 && i + 1 < winLen && isAsciiAlpha(bytes[i + 1])) {
        pushMarker("line_dollar_var");
        dollarVars++;
      } else if (b === 64 && i + 1 < winLen && isAsciiAlpha(bytes[i + 1])) {
        pushMarker("line_at_rule");
      } else if (b === 34) {
        let j = i + 1;
        while (j < winLen && bytes[j] !== 10 && bytes[j] !== 34) j++;
        if (j + 1 < winLen && bytes[j] === 34) {
          let k = j + 1;
          while (k < winLen && bytes[k] === 32) k++;
          if (k < winLen && bytes[k] === 58) {
            pushMarker("line_json_key");
            jsonKeys++;
          }
        }
      }
    }

    if (isIdentStart(b)) {
      const start = i;
      i++;
      while (i < winLen && isIdentCont(bytes[i])) i++;
      const tokLen = i - start;
      if (tokLen >= 2 && tokLen <= 24) {
        pushFeat(fnv1aTag(1, bytes, start, i));
        pushFeat(fnv1aTagLower(6, bytes, start, i));
        if (lineStart) {
          pushFeat(fnv1aTag(2, bytes, start, i));
          pushFeat(fnv1aTagLower(7, bytes, start, i));
        }
        totalWords++;
        if (tokLen <= 10) {
          let word = "";
          for (let k = start; k < i; k++) word += String.fromCharCode(bytes[k] | 32);
          if (PROSE_WORDS.has(word)) proseWords++;
        }
      }

      if (i < winLen) {
        const nb = bytes[i];
        if (nb === 58) {
          if (i + 1 < winLen && bytes[i + 1] === 58) {
            pushMarker("ident_double_colon");
          } else if (i + 1 < winLen && bytes[i + 1] === 61) {
            pushMarker("ident_walrus_go");
          } else {
            // Check TypeScript type annotations such as `: string`, `: number`, `: boolean`.
            let k = i + 1;
            while (k < winLen && bytes[k] === 32) k++;
            const tStart = k;
            while (k < winLen && isIdentCont(bytes[k])) k++;
            if (k > tStart && k - tStart <= 12) {
              const tWord = sliceAscii(bytes, tStart, k);
              if (
                tWord === "string" ||
                tWord === "number" ||
                tWord === "boolean" ||
                tWord === "void" ||
                tWord === "unknown" ||
                tWord === "never" ||
                tWord === "any" ||
                tWord === "Record" ||
                tWord === "Promise"
              ) {
                tsTypes++;
                pushMarker("ts_type_annotation");
              }
            }
            if (lineStart) {
              const after = i + 1 < winLen ? bytes[i + 1] : 10;
              if (after === 32 || after === 10 || after === 13) {
                pushMarker("line_key_colon");
                let le = i + 1;
                let lastNonWs = 0;
                while (le < winLen && bytes[le] !== 10) {
                  if (bytes[le] !== 32 && bytes[le] !== 9 && bytes[le] !== 13)
                    lastNonWs = bytes[le];
                  le++;
                }
                if (lastNonWs === 59) {
                  pushMarker("css_prop_decl");
                  cssDecls++;
                } else {
                  pushMarker("yaml_key_colon");
                  yamlKeys++;
                }
              }
            }
          }
        } else if (nb === 33 && i + 1 < winLen && (bytes[i + 1] === 40 || bytes[i + 1] === 91)) {
          pushMarker("rust_macro_call");
        } else if (
          lineStart &&
          nb === 32 &&
          i + 2 < winLen &&
          bytes[i + 1] === 61 &&
          bytes[i + 2] === 32
        ) {
          tomlKeys++;
          pushMarker("line_ident_eq");
        } else if (
          nb === 46 &&
          i + 2 < winLen &&
          bytes[i + 1] === 32 &&
          bytes[i + 2] >= 65 &&
          bytes[i + 2] <= 90
        ) {
          sentences++;
        }
      }
      lineStart = false;
      continue;
    }

    if (b === 123 || b === 125) braces++;
    if (b === 59) semis++;
    if (isCodePunct(b)) codePunct++;
    if (b === 47 && i + 1 < winLen && bytes[i + 1] === 47) {
      lineComments++;
      pushMarker("has_slash_comment");
    }
    if (i + 1 < winLen && isPunctByte(bytes[i + 1])) {
      if (b === 47 && bytes[i + 1] === 62) {
        // `/>` self-closing tag
        jsxClose++;
      } else if (b === 123 && (bytes[i + 1] === 35 || bytes[i + 1] === 47 || bytes[i + 1] === 58)) {
        // `{#if`, `{/if}`, `{:else}` Svelte blocks
        svelteBlock++;
        pushMarker("svelte_mustache_block");
      }
      pushFeat(fnv1aTag(3, bytes, i, i + 2));
      if (i + 2 < winLen && isPunctByte(bytes[i + 2])) {
        pushFeat(fnv1aTag(3, bytes, i, i + 3));
      }
    }
    if (b === 60 && i + 1 < winLen) {
      const nb = bytes[i + 1];
      if (nb === 47 || nb === 33 || nb === 63 || nb === 37) {
        angleTags++;
        const end = Math.min(winLen, i + 8);
        let j = i + 2;
        while (j < end && isAsciiAlpha(bytes[j])) j++;
        pushFeat(fnv1aTagLower(3, bytes, i, j));
      } else if (nb >= 65 && nb <= 90) {
        angleTags++;
        pushMarker("jsx_pascal_tag");
      } else if (nb >= 97 && nb <= 122) {
        angleTags++;
        let j = i + 1;
        while (j < winLen && j < i + 12 && (isAsciiAlpha(bytes[j]) || bytes[j] === 45)) j++;
        pushFeat(fnv1aTagLower(3, bytes, i, j));
      }
    }
    if (
      (b === 35 || b === 64 || b === 92 || b === 36) &&
      i + 1 < winLen &&
      isAsciiAlpha(bytes[i + 1])
    ) {
      if (b === 36) dollarVars++;
      let j = i + 1;
      while (j < winLen && j < i + 20 && isIdentCont(bytes[j])) j++;
      if (b === 64) {
        const atWord = sliceAscii(bytes, i + 1, j);
        if (j < winLen && bytes[j] === 58 && atWord !== "media" && atWord !== "import") {
          lessVars++;
          pushMarker("less_at_var_decl");
        }
        if (
          atWord === "extends" ||
          atWord === "section" ||
          atWord === "endsection" ||
          atWord === "foreach" ||
          atWord === "endforeach" ||
          atWord === "endif" ||
          atWord === "yield" ||
          atWord === "props"
        ) {
          bladeDirs++;
          pushMarker("blade_directive");
        }
      }
      pushFeat(fnv1aTagLower(3, bytes, i, j));
      i = j;
      lineStart = false;
      continue;
    }

    lineStart = false;
    i++;
  }

  if (bytes[0] === 123 || bytes[0] === 91) pushMarker("starts_brace_or_bracket");
  if (
    cssDecls >= 2 &&
    angleTags === 0 &&
    dollarVars === 0 &&
    lessVars === 0 &&
    tripleDashes === 0
  ) {
    pushMarker("pure_css_block");
    pushMarker("pure_css_no_html");
  }
  if (lessVars >= 1 && cssDecls >= 1) pushMarker("less_stylesheet");
  if (bladeDirs >= 1) pushMarker("blade_template");
  if (svelteBlock >= 1) pushMarker("svelte_component");
  if (jsxClose >= 1 && tsTypes >= 1) pushMarker("tsx_component");
  if (jsxClose >= 1 && tsTypes === 0) pushMarker("jsx_component");
  if (cssDecls >= 2 && (dollarVars > 0 || lineComments > 0) && angleTags === 0) {
    pushMarker("scss_style_block");
  }
  if (tripleDashes >= 2 && angleTags >= 1) pushMarker("astro_frontmatter");
  if (tsTypes >= 1) pushMarker("has_ts_types");
  if (angleTags === 0) pushMarker("no_angle_tags");
  if (angleTags >= 2) pushMarker("has_angle_tags");
  if (jsonKeys >= 2 && lineComments === 0) pushMarker("pure_json_obj");
  if (jsonKeys >= 2 && lineComments > 0) pushMarker("jsonc_with_comments");
  if (yamlKeys >= 2 && braces === 0 && semis === 0) pushMarker("pure_yaml_doc");
  if (tomlKeys >= 2 && braces === 0 && semis === 0) pushMarker("pure_toml_doc");
  if (
    totalWords >= 8 &&
    proseWords * 6 >= totalWords &&
    braces === 0 &&
    semis === 0 &&
    angleTags === 0
  ) {
    pushMarker("prose_no_code_syntax");
  }
  if (totalWords >= 10 && proseWords * 5 >= totalWords && codePunct * 30 < winLen) {
    pushMarker("prose_high_ratio");
  }
  if (sentences >= 2 && braces === 0 && semis === 0) {
    pushMarker("prose_sentences");
  }
  return feats;
}

function sliceAscii(bytes: Uint8Array, start: number, end: number): string {
  let out = "";
  for (let k = start; k < end; k++) out += String.fromCharCode(bytes[k]);
  return out;
}
function isAsciiAlpha(b: number): boolean {
  return (b >= 65 && b <= 90) || (b >= 97 && b <= 122);
}
function isIdentStart(b: number): boolean {
  return isAsciiAlpha(b) || b === 95;
}
function isIdentCont(b: number): boolean {
  return isAsciiAlpha(b) || (b >= 48 && b <= 57) || b === 95 || b === 45;
}
function isPunctByte(b: number): boolean {
  return (
    (b >= 33 && b <= 47) || (b >= 58 && b <= 64) || (b >= 91 && b <= 96) || (b >= 123 && b <= 126)
  );
}
function isCodePunct(b: number): boolean {
  return (
    b === 123 ||
    b === 125 ||
    b === 59 ||
    b === 61 ||
    b === 40 ||
    b === 41 ||
    b === 91 ||
    b === 93 ||
    b === 60 ||
    b === 62
  );
}

/** Parses `tests/oracle/SOURCES.md` mapping `<lang>/<stem>` -> upstream repo. */
function parseRepoMap(): Map<string, string> {
  const map = new Map<string, string>();
  const text = readFileSync(SOURCES_MD, "utf8");
  for (const line of text.split("\n")) {
    if (!line.startsWith("| `")) continue;
    const cols = line.split("|").map((c) => c.trim());
    if (cols.length < 4) continue;
    const fixture = cols[1].replace(/^`|`$/g, "");
    const src = cols[2];
    const m = / in ([A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+)/.exec(src);
    if (m) {
      map.set(fixture, m[1].toLowerCase());
    } else if (src.includes("written for nishiki")) {
      map.set(fixture, "nishiki/synthetic");
    } else {
      map.set(fixture, `other/${fixture}`);
    }
  }
  return map;
}

function readOracleFixture(filePath: string): string {
  const raw = readFileSync(filePath, "utf8");
  const lines: string[] = [];
  for (const line of raw.split("\n")) {
    if (line.startsWith("L ")) lines.push(line.slice(2));
  }
  return lines.join("\n");
}

function splitRepoDisjoint(repos: string[]): Set<string> {
  const unique = [...new Set(repos)].sort();
  const heldOut = new Set<string>();
  if (unique.length < 2) return heldOut;
  const real = unique.filter((r) => r !== "nishiki/synthetic");
  const pool = real.length >= 2 ? real : unique;
  const target = Math.max(1, Math.floor(pool.length / 4));
  const sorted = [...pool].sort((a, b) => fnv1aStr(9, a) - fnv1aStr(9, b));
  for (let i = 0; i < target; i++) heldOut.add(sorted[i]);
  return heldOut;
}

interface Sample {
  langIdx: number;
  repo: string;
  fileKey: string;
  text: string;
  feats: number[];
}

function extractPlainProse(raw: string): string[] {
  let inFence = false;
  const prose: string[] = [];
  for (const line of raw.split("\n")) {
    if (line.trim().startsWith("```")) {
      inFence = !inFence;
      continue;
    }
    if (inFence) continue;
    const t = line.trim();
    if (
      t.length >= 28 &&
      !t.startsWith("#") &&
      !t.startsWith("|") &&
      !t.startsWith("-") &&
      !t.startsWith("*") &&
      !t.startsWith("[") &&
      !t.includes("`") &&
      !t.includes("](")
    ) {
      prose.push(t);
    }
  }
  return prose;
}

function loadPlaintextSamples(): { train: Sample[]; eval: Sample[] } {
  const docs: { repo: string; text: string }[] = [
    { repo: "plain/apache", text: readFileSync(join(REPO_ROOT, "LICENSE-APACHE"), "utf8") },
    { repo: "plain/mit", text: readFileSync(join(REPO_ROOT, "LICENSE-MIT"), "utf8") },
  ];
  for (const mdName of ["AGENTS.md", "CODING_STANDARDS.md", "THIRD-PARTY-NOTICES.md"]) {
    const prose = extractPlainProse(readFileSync(join(REPO_ROOT, mdName), "utf8"));
    if (prose.length >= 4) docs.push({ repo: `plain/${mdName}`, text: prose.join("\n") });
  }
  const researchDir = join(REPO_ROOT, "openspec/research");
  for (const name of readdirSync(researchDir).sort()) {
    if (!name.endsWith(".md")) continue;
    const prose = extractPlainProse(readFileSync(join(researchDir, name), "utf8"));
    if (prose.length >= 4) {
      docs.push({ repo: `plain/${name}`, text: prose.join("\n") });
    }
  }
  const train: Sample[] = [];
  const evalSet: Sample[] = [];
  docs.forEach((doc, idx) => {
    const bucket = idx % 4 === 0 ? evalSet : train;
    const lines = doc.text.split("\n");
    for (let s = 0; s < lines.length; s += 6) {
      const chunk = lines
        .slice(s, s + 10)
        .join("\n")
        .trim();
      if (chunk.length < 80) continue;
      const feats = extractFeatures(chunk);
      if (feats.length > 0) {
        bucket.push({
          langIdx: PLAINTEXT_IDX,
          repo: doc.repo,
          fileKey: `${doc.repo}:${s}`,
          text: chunk,
          feats,
        });
      }
    }
  });
  return { train, eval: evalSet };
}

const EMBEDDED_HOSTS = new Set([
  "astro",
  "blade",
  "erb",
  "haml",
  "html",
  "jinja",
  "jsx",
  "markdown",
  "svelte",
  "tsx",
  "vue",
]);

function makeSlices(
  text: string,
  allowMid: boolean,
): { full: string; medium: string[]; short: string[] } {
  const lines = text.split("\n");
  const full = text;
  const medium: string[] = [];
  const short: string[] = [];
  if (lines.length >= 12) {
    medium.push(lines.slice(0, Math.min(24, lines.length)).join("\n"));
    if (allowMid && lines.length >= 36) {
      const mid = Math.floor(lines.length / 2);
      medium.push(lines.slice(mid, Math.min(mid + 24, lines.length)).join("\n"));
    }
  }
  if (lines.length >= 4) {
    const { slice } = skipLeadingComments(text);
    const codeLines = slice.split("\n");
    if (codeLines.length >= 3) {
      short.push(codeLines.slice(0, Math.min(8, codeLines.length)).join("\n"));
      if (allowMid && codeLines.length >= 16) {
        const mid = Math.floor(codeLines.length / 2);
        short.push(codeLines.slice(mid, Math.min(mid + 8, codeLines.length)).join("\n"));
      }
    }
  }
  return { full, medium, short };
}

// 1. Load corpora with strict repo-disjoint split
const repoMap = parseRepoMap();
const trainSamples: Sample[] = [];
const evalFull: Sample[] = [];
const evalMedium: Sample[] = [];
const evalShort: Sample[] = [];

for (let langIdx = 0; langIdx < PLAINTEXT_IDX; langIdx++) {
  const lang = TARGET_LANGS[langIdx];
  const dir = join(ORACLE_DIR, lang);
  let files: string[] = [];
  try {
    if (statSync(dir).isDirectory()) {
      files = readdirSync(dir)
        .filter((f) => f.endsWith(".txt"))
        .sort();
    }
  } catch {
    continue;
  }
  const items = files.map((file) => {
    const stem = file.replace(/\.txt$/, "");
    const repo = repoMap.get(`${lang}/${stem}`) ?? `unknown/${lang}/${stem}`;
    return { file, repo, text: readOracleFixture(join(dir, file)) };
  });
  const heldOutRepos = splitRepoDisjoint(items.map((x) => x.repo));

  for (const item of items) {
    const slices = makeSlices(item.text, !EMBEDDED_HOSTS.has(lang));
    const isEval = heldOutRepos.has(item.repo);
    const fileKey = `${lang}/${item.file}`;
    if (isEval) {
      const fFull = extractFeatures(slices.full);
      if (fFull.length > 0) {
        evalFull.push({ langIdx, repo: item.repo, fileKey, text: slices.full, feats: fFull });
      }
      for (const m of slices.medium) {
        const fm = extractFeatures(m);
        if (fm.length > 0)
          evalMedium.push({ langIdx, repo: item.repo, fileKey, text: m, feats: fm });
      }
      for (const s of slices.short) {
        const fs = extractFeatures(s);
        if (fs.length > 0)
          evalShort.push({ langIdx, repo: item.repo, fileKey, text: s, feats: fs });
      }
    } else {
      for (const chunk of [slices.full, ...slices.medium, ...slices.short]) {
        const feats = extractFeatures(chunk);
        if (feats.length > 0) {
          trainSamples.push({ langIdx, repo: item.repo, fileKey, text: chunk, feats });
        }
      }
    }
  }
}

const plain = loadPlaintextSamples();
trainSamples.push(...plain.train);
const evalPlain = plain.eval;

console.log(
  [
    `loaded train=${trainSamples.length}`,
    `evalFull=${evalFull.length}`,
    `evalMedium=${evalMedium.length}`,
    `evalShort=${evalShort.length}`,
    `evalPlain=${evalPlain.length}`,
  ].join(", "),
);

// 2. Select a balanced vocabulary before training.
// Keep structural markers, top per-class features, and shared keywords.
const MAX_FEATURES_UNUSED = 4800;
const classTotals = new Int32Array(NUM_LANGS);
for (const s of trainSamples) classTotals[s.langIdx]++;
const totalDocs = trainSamples.length;

const featClassFiles = new Map<number, Map<number, Set<string>>>();
const featFiles = new Map<number, Set<string>>();
const featRepos = new Map<number, Set<string>>();
const classFileSets: Set<string>[] = Array.from({ length: NUM_LANGS }, () => new Set<string>());

for (const s of trainSamples) {
  classFileSets[s.langIdx].add(s.fileKey);
  for (const h of s.feats) {
    let fset = featFiles.get(h);
    if (!fset) {
      fset = new Set<string>();
      featFiles.set(h, fset);
    }
    fset.add(s.fileKey);

    let rset = featRepos.get(h);
    if (!rset) {
      rset = new Set<string>();
      featRepos.set(h, rset);
    }
    rset.add(s.repo);

    let m = featClassFiles.get(h);
    if (!m) {
      m = new Map<number, Set<string>>();
      featClassFiles.set(h, m);
    }
    let cf = m.get(s.langIdx);
    if (!cf) {
      cf = new Set<string>();
      m.set(s.langIdx, cf);
    }
    cf.add(s.fileKey);
  }
}

const ALWAYS_KEEP_MARKERS = new Set(
  [
    "line_bracket_header",
    "line_lt",
    "line_dash_item",
    "line_diff_plus3",
    "line_triple_dash",
    "line_diff_hunk",
    "line_md_heading",
    "line_latex_cmd",
    "line_dot_selector",
    "line_dollar_var",
    "line_at_rule",
    "line_json_key",
    "ident_double_colon",
    "ident_walrus_go",
    "ts_type_annotation",
    "line_key_colon",
    "css_prop_decl",
    "yaml_key_colon",
    "rust_macro_call",
    "line_ident_eq",
    "has_slash_comment",
    "jsx_pascal_tag",
    "starts_brace_or_bracket",
    "pure_css_block",
    "pure_css_no_html",
    "less_stylesheet",
    "less_at_var_decl",
    "blade_directive",
    "blade_template",
    "svelte_mustache_block",
    "svelte_component",
    "tsx_component",
    "jsx_component",
    "scss_style_block",
    "astro_frontmatter",
    "has_ts_types",
    "no_angle_tags",
    "has_angle_tags",
    "pure_json_obj",
    "jsonc_with_comments",
    "pure_yaml_doc",
    "pure_toml_doc",
    "prose_no_code_syntax",
    "prose_high_ratio",
    "prose_sentences",
  ].map((m) => fnv1aStr(4, m)),
);

const MAX_FEATURES = 4200;
const selected: number[] = [];
const seenSel = new Set<number>();
const addSel = (h: number) => {
  if (!seenSel.has(h) && selected.length < MAX_FEATURES) {
    seenSel.add(h);
    selected.push(h);
  }
};
for (const h of ALWAYS_KEEP_MARKERS) {
  if (featFiles.has(h)) addSel(h);
}
// Round-robin top 55 cross-file features per language (preferring features seen in >=2 repos).
const perClassLists: number[][] = [];
for (let c = 0; c < NUM_LANGS; c++) {
  const perClass: { hash: number; score: number }[] = [];
  const totalClassFiles = Math.max(1, classFileSets[c].size);
  for (const [h, cm] of featClassFiles.entries()) {
    const cf = cm.get(c);
    if (!cf || cf.size < 2) continue;
    const totalFiles = featFiles.get(h)!.size;
    const repoCount = featRepos.get(h)!.size;
    const precision = cf.size / totalFiles;
    const recall = cf.size / totalClassFiles;
    const repoBoost = repoCount >= 2 ? 2.5 : 0.7;
    const score = repoBoost * precision * Math.sqrt(recall) * Math.log(1 + cf.size);
    perClass.push({ hash: h, score });
  }
  perClass.sort((a, b) => b.score - a.score);
  perClassLists.push(perClass.slice(0, 55).map((x) => x.hash));
}
for (let rank = 0; rank < 55; rank++) {
  for (let c = 0; c < NUM_LANGS; c++) {
    const h = perClassLists[c][rank];
    if (h !== undefined) addSel(h);
  }
}
// Fill remaining budget with multi-repo shared syntax/keyword tokens.
const sharedByRepoDf = [...featRepos.entries()]
  .filter(([, rset]) => rset.size >= 3)
  .sort((a, b) => b[1].size - a[1].size);
for (const [h] of sharedByRepoDf) addSel(h);

const vocabHashes = selected.sort((a, b) => a - b);
const hashToCol = new Map<number, number>();
vocabHashes.forEach((h, idx) => hashToCol.set(h, idx));
const numFeats = vocabHashes.length;
console.log(`selected cross-file vocab=${numFeats} (from ${featFiles.size} raw hashes)`);

const trainCols: number[][] = trainSamples.map((s) => {
  const cols: number[] = [];
  for (const h of s.feats) {
    const c = hashToCol.get(h);
    if (c !== undefined) cols.push(c);
  }
  return cols;
});

// 3. Train L2-regularized multinomial logistic regression directly on those exact 4200 features
const W = new Float32Array(numFeats * NUM_LANGS);
const B = new Float32Array(NUM_LANGS);
const logits = new Float64Array(NUM_LANGS);
const probs = new Float64Array(NUM_LANGS);

const epochs = 42;
const baseLr = 0.35;
const l2 = 4e-5;
let rng = 0x5eed1234;
const nextRand = () => {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return rng;
};
const order = Array.from({ length: trainSamples.length }, (_, i) => i);

for (let ep = 0; ep < epochs; ep++) {
  const lr = baseLr * (1 - ep / (epochs + 3));
  for (let i = order.length - 1; i > 0; i--) {
    const j = nextRand() % (i + 1);
    const tmp = order[i];
    order[i] = order[j];
    order[j] = tmp;
  }
  for (const idx of order) {
    const cols = trainCols[idx];
    if (cols.length === 0) continue;
    const y = trainSamples[idx].langIdx;
    const norm = isqrt(cols.length);
    const invNorm = 1 / norm;
    const clsWeight = Math.min(4.0, Math.pow(36 / Math.max(1, classTotals[y]), 0.65));
    const step = lr * clsWeight * invNorm;

    let maxLogit = -Infinity;
    for (let c = 0; c < NUM_LANGS; c++) {
      let sum = B[c];
      for (const f of cols) sum += W[f * NUM_LANGS + c] * invNorm;
      logits[c] = sum;
      if (sum > maxLogit) maxLogit = sum;
    }
    let expSum = 0;
    for (let c = 0; c < NUM_LANGS; c++) {
      const e = Math.exp(logits[c] - maxLogit);
      probs[c] = e;
      expSum += e;
    }
    for (let c = 0; c < NUM_LANGS; c++) {
      const p = probs[c] / expSum;
      const err = (c === y ? 1 : 0) - p;
      B[c] += lr * clsWeight * 0.25 * err;
      for (const f of cols) {
        const off = f * NUM_LANGS + c;
        W[off] = W[off] * (1 - l2) + step * err;
      }
    }
  }
}

// 4. Quantize directly (minimal threshold so trained decision boundary stays intact!)
let maxAbsW = 0.001;
for (let i = 0; i < W.length; i++) {
  const a = Math.abs(W[i]);
  if (a > maxAbsW) maxAbsW = a;
}
const scale = 127 / maxAbsW;

interface ExportFeature {
  hash: number;
  entries: [number, number][];
}
const kept: ExportFeature[] = [];
for (let f = 0; f < numFeats; f++) {
  const entries: [number, number][] = [];
  for (let c = 0; c < NUM_LANGS; c++) {
    const q = Math.max(-127, Math.min(127, Math.round(W[f * NUM_LANGS + c] * scale)));
    if (Math.abs(q) >= 4) entries.push([c, q]);
  }
  if (entries.length > 0) {
    entries.sort((a, b) => Math.abs(b[1]) - Math.abs(a[1]));
    const trimmed = entries.slice(0, 12).sort((a, b) => a[0] - b[0]);
    kept.push({ hash: vocabHashes[f], entries: trimmed });
  }
}
kept.sort((a, b) => a.hash - b.hash);

const biasesQ: number[] = [];
for (let c = 0; c < NUM_LANGS; c++) {
  biasesQ.push(Math.max(-32000, Math.min(32000, Math.round(B[c] * scale))));
}

const totalWeights = kept.reduce((s, f) => s + f.entries.length, 0);
const estBytes = kept.length * 8 + totalWeights * 2 + NUM_LANGS * 2;
const kib = (estBytes / 1024).toFixed(1);
console.log(
  `exported features=${kept.length}, weights=${totalWeights}, bytes=${estBytes} (${kib} KiB)`,
);

// 5. Evaluate exact quantized i32 inference (matching Rust runtime bit-for-bit!)
const keptHashMap = new Map<number, [number, number][]>();
for (const f of kept) keptHashMap.set(f.hash, f.entries);

function inferQuantized(
  feats: number[],
): { top1: number; top2: number; s1: number; s2: number; margin: number; conf: number } | null {
  if (feats.length === 0) return null;
  const scores = new Int32Array(NUM_LANGS);
  let matched = 0;
  for (const h of feats) {
    const entries = keptHashMap.get(h);
    if (!entries) continue;
    matched++;
    for (const [c, q] of entries) scores[c] += q;
  }
  if (matched === 0) return null;
  const norm = isqrt(matched);
  let top1 = 0;
  let top2 = 1;
  let s1 = -2147483648;
  let s2 = -2147483648;
  for (let c = 0; c < NUM_LANGS; c++) {
    const s = Math.trunc((scores[c] * 16) / norm) + biasesQ[c] * 16;
    if (s > s1) {
      s2 = s1;
      top2 = top1;
      s1 = s;
      top1 = c;
    } else if (s > s2) {
      s2 = s;
      top2 = c;
    }
  }
  const diff = s1 - s2;
  const margin = Math.max(0, Math.min(1, diff / 800));
  const conf = 1 / (1 + Math.exp(-diff / 220));
  return { top1, top2, s1, s2, margin, conf };
}

function evalBucket(name: string, samples: Sample[]) {
  let correct = 0;
  const tp = new Int32Array(NUM_LANGS);
  const fp = new Int32Array(NUM_LANGS);
  const fn = new Int32Array(NUM_LANGS);
  const present = new Set<number>();
  for (const s of samples) {
    present.add(s.langIdx);
    const res = inferQuantized(s.feats);
    const pred = res ? res.top1 : PLAINTEXT_IDX;
    if (pred === s.langIdx) {
      correct++;
      tp[s.langIdx]++;
    } else {
      fp[pred]++;
      fn[s.langIdx]++;
    }
  }
  let f1Sum = 0;
  for (const c of present) {
    const denom = 2 * tp[c] + fp[c] + fn[c];
    f1Sum += denom > 0 ? (2 * tp[c]) / denom : 0;
  }
  const acc = samples.length > 0 ? (100 * correct) / samples.length : 0;
  const macroF1 = present.size > 0 ? (100 * f1Sum) / present.size : 0;
  const summary = `${acc.toFixed(1)}% exact, ${macroF1.toFixed(1)}% macro-F1`;
  console.log(`${name}: ${correct}/${samples.length} (${summary}, ${present.size} langs)`);
  return { correct, total: samples.length, acc, macroF1 };
}

evalBucket("held-out FULL   ", evalFull);
{
  const confs = new Map<string, number>();
  let floatOk = 0;
  for (const s of evalFull) {
    const cols = s.feats.map((h) => hashToCol.get(h)).filter((c): c is number => c !== undefined);
    const inv = 1 / isqrt(cols.length || 1);
    let bestF = 0;
    let bestFS = -Infinity;
    for (let c = 0; c < NUM_LANGS; c++) {
      let sum = B[c];
      for (const f of cols) sum += W[f * NUM_LANGS + c] * inv;
      if (sum > bestFS) {
        bestFS = sum;
        bestF = c;
      }
    }
    if (bestF === s.langIdx) floatOk++;
    const q = inferQuantized(s.feats);
    const pred = q ? q.top1 : PLAINTEXT_IDX;
    if (pred !== s.langIdx) {
      const k = `${TARGET_LANGS[s.langIdx]}->${TARGET_LANGS[pred]}`;
      confs.set(k, (confs.get(k) ?? 0) + 1);
    }
  }
  const pct = ((100 * floatOk) / evalFull.length).toFixed(1);
  console.log(`float FULL      : ${floatOk}/${evalFull.length} (${pct}%)`);
  console.log(
    "top confusions  :",
    [...confs.entries()]
      .sort((a, b) => b[1] - a[1])
      .slice(0, 15)
      .map(([k, v]) => `${k}:${v}`)
      .join(", "),
  );
}
evalBucket("held-out MEDIUM ", evalMedium);
evalBucket("held-out SHORT  ", evalShort);
evalBucket("held-out PLAIN  ", evalPlain);

// Also evaluate on top-25 popular languages (scoped `detect_in` scenario)
const TOP25 = new Set([
  "rust",
  "go",
  "python",
  "javascript",
  "typescript",
  "tsx",
  "c",
  "cpp",
  "csharp",
  "java",
  "kotlin",
  "swift",
  "ruby",
  "php",
  "html",
  "css",
  "scss",
  "sql",
  "shellscript",
  "json",
  "yaml",
  "toml",
  "markdown",
  "xml",
  "docker",
]);
const evalFullTop25 = evalFull.filter((s) => TOP25.has(TARGET_LANGS[s.langIdx]));
let top25Correct = 0;
for (const s of evalFullTop25) {
  const scores = new Int32Array(NUM_LANGS);
  let matched = 0;
  for (const h of s.feats) {
    const entries = keptHashMap.get(h);
    if (!entries) continue;
    matched++;
    for (const [c, q] of entries) scores[c] += q;
  }
  const norm = isqrt(matched || 1);
  let best = PLAINTEXT_IDX;
  let bestS = -2147483648;
  for (let c = 0; c < NUM_LANGS; c++) {
    if (c !== PLAINTEXT_IDX && !TOP25.has(TARGET_LANGS[c])) continue;
    const sc = Math.trunc((scores[c] * 16) / norm) + biasesQ[c] * 16;
    if (sc > bestS) {
      bestS = sc;
      best = c;
    }
  }
  if (best === s.langIdx) top25Correct++;
}
const top25Pct = ((100 * top25Correct) / Math.max(1, evalFullTop25.length)).toFixed(1);
console.log(`held-out TOP-25 scoped FULL: ${top25Correct}/${evalFullTop25.length} (${top25Pct}%)`);

const lines = (...xs: string[]) => xs.join("\n");

// Check sibling disambiguation and comment-header streaming prefixes.
const probeSamples: [string, string][] = [
  [
    "css-comment-only",
    lines("/*", " * Copyright 2026 Example Contributors", " * Licensed under MIT", " */"),
  ],
  [
    "sql-comment-only",
    lines("-- Copyright 2026 Example Contributors", "-- Schema migration for user accounts"),
  ],
  [
    "go-comment-only",
    lines("// SPDX-License-Identifier: Apache-2.0", "// Copyright 2026 Example Contributors"),
  ],
  [
    "css-after-comment",
    lines(
      "/* Copyright 2026 */",
      ".container {",
      "  display: flex;",
      "  background-color: var(--bg);",
      "  padding: 12px 16px;",
      "}",
    ),
  ],
  [
    "sql-after-comment",
    lines(
      "-- Copyright 2026",
      "SELECT u.id, u.email FROM users u WHERE u.active = true ORDER BY u.created_at DESC;",
    ),
  ],
  [
    "go-after-comment",
    lines(
      "// Copyright 2026",
      "package main",
      'import "fmt"',
      "func main() {",
      '  fmt.Println("hello")',
      "}",
    ),
  ],
  [
    "rust-snippet",
    lines("pub fn add(a: usize, b: usize) -> Result<usize, String> {", "  Ok(a + b)", "}"),
  ],
  [
    "ts-snippet",
    lines(
      "export interface User {",
      "  readonly id: string;",
      "  name: string;",
      "}",
      "export function greet(user: User): string {",
      "  return `hi ${user.name}`;",
      "}",
    ),
  ],
  [
    "js-snippet",
    lines(
      "const express = require('express');",
      "function handle(req, res) {",
      "  console.log(req.url);",
      "  res.send('ok');",
      "}",
      "module.exports = { handle };",
    ),
  ],
  [
    "cpp-snippet",
    lines(
      "#include <vector>",
      "#include <iostream>",
      "namespace app {",
      "template <typename T>",
      "class Box { public: std::vector<T> items; };",
      "}",
    ),
  ],
  [
    "c-snippet",
    lines(
      "#include <stdio.h>",
      "#include <stdlib.h>",
      "typedef struct Node { int value; struct Node *next; } Node;",
      'int main(void) { printf("%zu", sizeof(Node)); return 0; }',
    ),
  ],
  [
    "toml-snippet",
    lines(
      "[package]",
      'name = "demo"',
      'version = "0.1.0"',
      'edition = "2024"',
      "[dependencies]",
      'serde = "1.0"',
    ),
  ],
  [
    "yaml-snippet",
    lines(
      "name: ci",
      "on:",
      "  push:",
      "    branches:",
      "      - main",
      "jobs:",
      "  build:",
      "    runs-on: ubuntu-latest",
    ),
  ],
  [
    "json-snippet",
    lines(
      "{",
      '  "name": "demo",',
      '  "version": "1.0.0",',
      '  "private": true,',
      '  "dependencies": { "shiki": "4.6.0" }',
      "}",
    ),
  ],
  [
    "plain-prose",
    [
      "This document explains how the highlighter processes streamed source code across lines.",
      "Every step runs without allocating on the hot path so editors remain responsive.",
    ].join(" "),
  ],
];
for (const [label, text] of probeSamples) {
  const res = inferQuantized(extractFeatures(text));
  const detail = res
    ? `${TARGET_LANGS[res.top1]} (s1=${res.s1}, margin=${res.margin.toFixed(2)})`
    : "None";
  console.log(`probe ${label.padEnd(18)}: ${detail}`);
}

// 6. Write oracle/facts/detect-model.json
mkdirSync(join(REPO_ROOT, "oracle/facts"), { recursive: true });
writeFileSync(
  OUT_FACT,
  `${JSON.stringify(
    {
      measured: "repo-disjoint oracle corpus + plain text, quantized i8 sparse linear model",
      script: "oracle/train-detect.ts",
      languages: TARGET_LANGS,
      biases: biasesQ,
      features: kept.map((f) => [f.hash, f.entries]),
    },
    null,
    2,
  )}\n`,
);
console.log(`wrote ${OUT_FACT}`);
