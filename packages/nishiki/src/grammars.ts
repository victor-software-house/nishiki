/**
 * Language registry metadata and custom TextMate grammar JSON helpers.
 */

/** Backing tier for a language in nishiki. */
export type GrammarTier = "compiled" | "textmate" | "custom";

/** Metadata for a known language entry. */
export interface LanguageInfo {
  readonly id: string;
  readonly tier: GrammarTier;
}

/** Capture rule inside a TextMate grammar pattern. */
export interface GrammarCapture {
  readonly name?: string;
  readonly patterns?: ReadonlyArray<GrammarPattern>;
}

/** Pattern rule inside a TextMate grammar JSON object. */
export interface GrammarPattern {
  readonly name?: string;
  readonly match?: string;
  readonly begin?: string;
  readonly end?: string;
  readonly while?: string;
  readonly contentName?: string;
  readonly include?: string;
  readonly captures?: Readonly<Record<string, GrammarCapture>>;
  readonly beginCaptures?: Readonly<Record<string, GrammarCapture>>;
  readonly endCaptures?: Readonly<Record<string, GrammarCapture>>;
  readonly whileCaptures?: Readonly<Record<string, GrammarCapture>>;
  readonly patterns?: ReadonlyArray<GrammarPattern>;
  readonly applyEndPatternLast?: number | boolean;
}

/** Concrete TextMate grammar JSON object accepted by `registerGrammar`. */
export interface GrammarInput {
  readonly name?: string;
  readonly scopeName?: string;
  readonly fileTypes?: ReadonlyArray<string>;
  readonly foldingStartMarker?: string;
  readonly foldingStopMarker?: string;
  readonly patterns?: ReadonlyArray<GrammarPattern>;
  readonly repository?: Readonly<Record<string, GrammarPattern>>;
  readonly injections?: Readonly<Record<string, GrammarPattern>>;
}

/** Custom grammar registration accepted by `createHighlighter`. */
export interface CustomGrammarRegistration {
  readonly name: string;
  readonly grammar: string | GrammarInput;
}

/** All 80 compiled built-in language IDs in alphabetical order. */
export const COMPILED_LANGUAGES = [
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
  "csv",
  "cue",
  "dart",
  "diff",
  "docker",
  "dotenv",
  "elixir",
  "erb",
  "gdscript",
  "git-commit",
  "git-rebase",
  "go",
  "graphql",
  "hack",
  "haml",
  "haskell",
  "hcl",
  "hlsl",
  "html",
  "html-derivative",
  "ini",
  "java",
  "javascript",
  "jinja",
  "json",
  "json5",
  "jsonc",
  "jsonl",
  "jsx",
  "julia",
  "kdl",
  "kotlin",
  "latex",
  "less",
  "log",
  "lua",
  "make",
  "markdown",
  "matlab",
  "mermaid",
  "nix",
  "nushell",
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
  "ssh-config",
  "svelte",
  "swift",
  "systemd",
  "tex",
  "toml",
  "tsv",
  "tsx",
  "typescript",
  "vb",
  "vue",
  "xml",
  "yaml",
  "zig",
] as const;

/** Union of all compiled language IDs. */
export type CompiledLanguageName = (typeof COMPILED_LANGUAGES)[number];

const COMPILED_LANGUAGE_SET = new Set<string>(COMPILED_LANGUAGES);

const LEGACY_LANGUAGE_ALIASES = new Map<string, CompiledLanguageName>([
  ["dockerfile", "docker"],
  ["env", "dotenv"],
  ["shell", "shellscript"],
]);

function canonicalLanguageName(name: string): string {
  const normalized = name.toLowerCase();
  return LEGACY_LANGUAGE_ALIASES.get(normalized) ?? normalized;
}

/** Returns `true` when `name` matches a compiled built-in language ID or alias. */
export function isCompiledLanguage(name: string): boolean {
  return COMPILED_LANGUAGE_SET.has(canonicalLanguageName(name));
}

/** Returns metadata for a compiled language, or `undefined` if not compiled. */
export function getLanguageInfo(name: string): LanguageInfo | undefined {
  const id = canonicalLanguageName(name);
  if (!COMPILED_LANGUAGE_SET.has(id)) {
    return undefined;
  }
  return {
    id,
    tier: "compiled",
  };
}

/**
 * Validates and serializes a custom TextMate grammar JSON string or object
 * for `registerGrammar`.
 */
export function normalizeGrammarJson(input: string | GrammarInput): string {
  if (typeof input === "string") {
    const trimmed = input.trim();
    if (trimmed.length === 0) {
      throw new Error("Grammar JSON string cannot be empty");
    }
    return trimmed;
  }
  const { scopeName } = input;
  if (typeof scopeName !== "string" || scopeName.trim().length === 0) {
    throw new Error('Custom TextMate grammar object must define a non-empty "scopeName"');
  }
  return JSON.stringify(input);
}
