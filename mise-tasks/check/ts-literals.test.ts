import { describe, expect, test } from "bun:test";
import { findLiteralViolations } from "./ts-literals.ts";

describe("findLiteralViolations", () => {
  test("rejects string literals with multiple escaped newlines", () => {
    const code = 'const sample = "a\\nb\\nc";\n';
    expect(findLiteralViolations("demo.ts", code)).toEqual([
      'demo.ts:1: const sample = "a\\nb\\nc";',
    ]);
  });

  test("rejects static string-literal arrays joined with newlines", () => {
    const code = 'const help = ["line 1", "line 2"].join("\\n");\n';
    expect(findLiteralViolations("demo.ts", code)).toEqual([
      'demo.ts:1: literal array .join("\\n") (use a fixture file or dedent)',
    ]);
  });

  test("allows dynamic joins and single-line literals", () => {
    const code = "const out = lines.join('\\n');\nconst comma = ['a', 'b'].join(', ');\n";
    expect(findLiteralViolations("demo.ts", code)).toEqual([]);
  });
});
