import cloudflareLint from "@cloudflare/oxlint-config/vite-plus";
import { defineConfig } from "vite-plus";

export default defineConfig({
  build: {
    target: "es2024",
    sourcemap: true,
    lib: {
      entry: {
        index: "src/index.ts",
        wasm: "src/wasm.ts",
        dom: "src/dom.ts",
      },
      formats: ["es"],
    },
    rolldownOptions: {
      external: [/^@victor-software-house\/nishiki(\/.*)?$/],
    },
  },
  test: {
    environment: "happy-dom",
    include: ["src/**/*.test.ts"],
  },
  fmt: {
    useTabs: false,
    tabWidth: 2,
    printWidth: 100,
    singleQuote: false,
    jsxSingleQuote: false,
    quoteProps: "as-needed",
    trailingComma: "all",
    semi: true,
    arrowParens: "always",
    bracketSpacing: true,
    ignorePatterns: ["dist/**", "*.md", "*.json"],
  },
  lint: {
    extends: [cloudflareLint],
    env: cloudflareLint.env,
    ignorePatterns: [...cloudflareLint.ignorePatterns, "dist/**"],
    options: { typeAware: true, typeCheck: true },
    rules: {
      "no-console": "error",
      "import/no-cycle": "error",
      "import/no-default-export": "error",
      "typescript/no-explicit-any": "error",
      "typescript/no-non-null-assertion": "error",
      "typescript/consistent-type-imports": "error",
      "typescript/no-floating-promises": "error",
      "typescript/no-misused-promises": "error",
      "typescript/await-thenable": "error",
      "typescript/strict-boolean-expressions": "error",
      "typescript/no-unnecessary-type-assertion": "error",
      "typescript/no-unsafe-type-assertion": "error",
      "typescript/no-unsafe-assignment": "error",
      "typescript/no-unsafe-call": "error",
      "typescript/no-unsafe-member-access": "error",
      "typescript/no-unsafe-return": "error",
      "typescript/no-unsafe-argument": "error",
      "typescript/consistent-type-assertions": "error",
      "typescript/no-deprecated": "error",
    },
    overrides: [{ files: ["**/*.config.ts"], rules: { "import/no-default-export": "off" } }],
  },
});
