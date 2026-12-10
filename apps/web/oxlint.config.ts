import cloudflare from "@cloudflare/oxlint-config";
import { defineConfig } from "oxlint";

export default defineConfig({
  extends: [cloudflare],
  env: cloudflare.env,
  ignorePatterns: ["dist/**", ".cloudflare/**", "tests/**", "src/playground/fixtures/**"],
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
      files: [
        "cloudflare.config.ts",
        "vite.config.ts",
        "vitest.config.ts",
        "playwright.config.ts",
        "oxlint.config.ts",
      ],
      rules: { "import/no-default-export": "off" },
    },
  ],
});
