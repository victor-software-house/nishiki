import cloudflare from "@cloudflare/oxlint-config";
import { defineConfig } from "oxlint";

export default defineConfig({
  extends: [cloudflare],
  env: cloudflare.env,
  ignorePatterns: ["dist/**", "tests/**"],
  jsPlugins: [
    {
      name: "@limegrass/import-alias",
      specifier: "@limegrass/eslint-plugin-import-alias",
    },
  ],
  rules: {
    "@limegrass/import-alias/import-alias": "error",
    "import/no-cycle": "error",
    "import/no-default-export": "error",
    "no-restricted-imports": [
      "error",
      {
        patterns: [
          { group: ["./*", "../*"], message: "Import through the @/* tsconfig alias." },
          { group: ["**/index"], message: "Import the module, not its index." },
        ],
      },
    ],
  },
  overrides: [
    {
      files: ["vite.config.ts", "vitest.config.ts", "playwright.config.ts", "oxlint.config.ts"],
      rules: { "import/no-default-export": "off" },
    },
    {
      // Isolated bridge over ghostty-web 0.4.0 private class fields; remove
      // once upstream exposes public options.
      files: ["src/terminal/ghostty-patch.ts"],
      rules: {
        "quality/no-object-parameters": "off",
        "quality/no-reflect-apply": "off",
        "quality/no-reflect-get": "off",
      },
    },
  ],
});
