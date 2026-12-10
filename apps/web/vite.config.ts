import { fileURLToPath } from "node:url";
import { cloudflare } from "@cloudflare/vite-plugin";
import tailwindcss from "@tailwindcss/vite";
import type { Plugin } from "vite";
import { defineConfig, searchForWorkspaceRoot } from "vite";

const base = process.env.VITE_BASE ?? "/";

/**
 * Package directories Bun links from its cache outside the workspace.
 * The dev server must allow them so the sandbox and terminal load their wasm assets.
 */
const unkernelDir = fileURLToPath(new URL(".", import.meta.resolve("unkernel/web")));
const ghosttyWasmDir = fileURLToPath(
  new URL(".", import.meta.resolve("@victor-software-house/ghostty-wasm/ghostty-vt-small.wasm")),
);

const INITIAL_WASM_PREFIXES = ["nishiki_wasm-", "ghostty-vt-small-"] as const;

/**
 * Adds `<link rel="preload" as="fetch" crossorigin>` hints for the initial-paint
 * WebAssembly files (`nishiki_wasm` and `ghostty-vt-small`).
 * Opt-in sandbox binaries stay out of initial preload so first load stays lean.
 */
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
          .sort()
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
  plugins: [cloudflare(), tailwindcss(), preloadEmittedWasmPlugin()],
  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
    },
  },
  build: {
    target: "es2022",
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
});
