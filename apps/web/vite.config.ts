import { fileURLToPath } from "node:url";
import cloudflareLint from "@cloudflare/oxlint-config/vite-plus";
import { cloudflare } from "@cloudflare/vite-plugin";
import type { Plugin } from "vite-plus";
import { defineConfig, searchForWorkspaceRoot } from "vite-plus";

const base = process.env["VITE_BASE"] ?? "/";

const beside = (name: string): string => fileURLToPath(new URL(".", import.meta.resolve(name)));

const unkernelDir = beside("unkernel/web");
const ghosttyWasmDir = beside("@victor-software-house/ghostty-wasm/ghostty-vt-small.wasm");

const INITIAL_WASM_PREFIXES = ["nishiki_wasm-", "ghostty-vt-small-"] as const;

function preloadEmittedWasmPlugin(): Plugin {
	return {
		name: "nishiki-preload-wasm",
		transformIndexHtml: {
			order: "post",
			handler(html, ctx) {
				if (!ctx.bundle) {
					return html;
				}
				const tags = Object.keys(ctx.bundle)
					.filter((fileName) => {
						if (!fileName.endsWith(".wasm")) {
							return false;
						}
						const asset = fileName.slice(fileName.lastIndexOf("/") + 1);
						return INITIAL_WASM_PREFIXES.some((prefix) => asset.startsWith(prefix));
					})
					.toSorted()
					.map(
						(fileName) =>
							`    <link rel="preload" href="${base}${fileName}" as="fetch" crossorigin />`,
					)
					.join("\n");
				return tags ? html.replace("</head>", `${tags}\n  </head>`) : html;
			},
		},
	};
}

export default defineConfig({
	base,
	plugins: [cloudflare(), preloadEmittedWasmPlugin()],
	resolve: { tsconfigPaths: true },
	worker: { format: "es" },
	optimizeDeps: { exclude: ["unkernel", "@victor-software-house/ghostty-wasm"] },
	build: {
		target: "es2024",
		sourcemap: false,
		cssCodeSplit: true,
		reportCompressedSize: true,
	},
	server: {
		port: 47_835,
		fs: {
			allow: [searchForWorkspaceRoot(process.cwd()), unkernelDir, ghosttyWasmDir],
		},
	},
	test: {
		environment: "happy-dom",
		include: ["src/**/*.test.ts"],
	},
	fmt: {
		useTabs: true,
		printWidth: 100,
		singleQuote: false,
		jsxSingleQuote: false,
		quoteProps: "as-needed",
		trailingComma: "all",
		semi: true,
		arrowParens: "always",
		bracketSpacing: true,
		sortImports: { ignoreCase: true, newlinesBetween: false },
		ignorePatterns: [
			"dist/**",
			".cloudflare/**",
			".config/mise/**",
			"public/**",
			"src/samples/**",
			"wasm/**",
			"*.md",
			"*.mdx",
			"*.yml",
			"*.yaml",
			"*.toml",
			"*.html",
		],
	},
	lint: {
		extends: [cloudflareLint],
		env: cloudflareLint.env,
		ignorePatterns: [
			...cloudflareLint.ignorePatterns,
			"dist/**",
			".cloudflare/**",
			".config/mise/**",
			"public/**",
			"src/samples/**",
			"wasm/**",
		],
		jsPlugins: [
			{ name: "@limegrass/import-alias", specifier: "@limegrass/eslint-plugin-import-alias" },
		],
		options: { typeAware: true, typeCheck: true },
		rules: {
			"no-console": "error",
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
			"vite-plus/vitest-matcher-types": "error",
		},
		overrides: [
			{ files: ["**/*.config.ts"], rules: { "import/no-default-export": "off" } },
			{ files: ["tests/**"], rules: { "no-console": "off" } },
		],
	},
});
