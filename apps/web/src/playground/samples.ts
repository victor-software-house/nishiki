import demoRs from "@/playground/fixtures/demo.rs?raw";
import demoTs from "@/playground/fixtures/demo.ts?raw";
import deploySh from "@/playground/fixtures/deploy.sh?raw";
import nestedMd from "@/playground/fixtures/nested.md?raw";
import querySql from "@/playground/fixtures/query.sql?raw";
import replyMd from "@/playground/fixtures/reply.md?raw";
import sandboxReadme from "@/playground/fixtures/sandbox-readme.txt?raw";
import workerPy from "@/playground/fixtures/worker.py?raw";

export interface PlaygroundSample {
  readonly id: string;
  readonly label: string;
  readonly language: string;
  readonly filename: string;
  readonly code: string;
}

function trimTrailingNewline(raw: string): string {
  return raw.endsWith("\n") ? raw.slice(0, -1) : raw;
}

export const PLAYGROUND_SAMPLES: ReadonlyArray<PlaygroundSample> = [
  {
    id: "markdown-llm",
    label: "Markdown LLM Reply (Polyglot)",
    language: "markdown",
    filename: "reply.md",
    code: trimTrailingNewline(replyMd),
  },
  {
    id: "nested-markdown",
    label: "Nested Fences · Polyglot MD",
    language: "markdown",
    filename: "nested.md",
    code: trimTrailingNewline(nestedMd),
  },
  {
    id: "rust-lexer",
    label: "Rust · Zero-Alloc Highlighter",
    language: "rust",
    filename: "demo.rs",
    code: trimTrailingNewline(demoRs),
  },
  {
    id: "typescript-effect",
    label: "TypeScript · Effect UI & Schema",
    language: "typescript",
    filename: "demo.ts",
    code: trimTrailingNewline(demoTs),
  },
  {
    id: "python-async",
    label: "Python · Async Pipeline",
    language: "python",
    filename: "worker.py",
    code: trimTrailingNewline(workerPy),
  },
  {
    id: "sql-cte",
    label: "SQL · Benchmark Summary CTE",
    language: "sql",
    filename: "query.sql",
    code: trimTrailingNewline(querySql),
  },
  {
    id: "shell-script",
    label: "Shell · Release Verification",
    language: "shellscript",
    filename: "deploy.sh",
    code: trimTrailingNewline(deploySh),
  },
];

export type SandboxFileMap = { readonly [filename: string]: string };

export function sandboxWorkFiles(): SandboxFileMap {
  const entries: Array<readonly [string, string]> = [["README.txt", sandboxReadme]];
  for (const sample of PLAYGROUND_SAMPLES) {
    entries.push([sample.filename, `${sample.code}\n`]);
  }
  return Object.fromEntries(entries);
}
