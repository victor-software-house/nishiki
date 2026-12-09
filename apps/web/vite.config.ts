import { fileURLToPath } from "node:url";

import tailwindcss from "@tailwindcss/vite";
import type { Plugin } from "vite";
import { defineConfig, searchForWorkspaceRoot } from "vite";

const base = process.env.VITE_BASE ?? "/";

/**
 * The installed unkernel package's directory.
 *
 * Bun links packages from a cache outside the workspace.
 * The dev server must serve this directory, since the sandbox fetches unkernel's wasm from it.
 */
const unkernelDir = fileURLToPath(new URL(".", import.meta.resolve("unkernel/web")));

/**
 * Injects `<link rel="preload" as="fetch" crossorigin>` hints for every
 * content-hashed WebAssembly asset emitted by Rollup so browsers stream and
 * compile WASM modules in parallel with initial document parsing.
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
          .filter((fileName) => fileName.endsWith(".wasm"))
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
  plugins: [tailwindcss(), preloadEmittedWasmPlugin()],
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
      allow: [searchForWorkspaceRoot(process.cwd()), unkernelDir],
    },
  },
});
