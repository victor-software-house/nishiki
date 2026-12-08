import { fileURLToPath } from "node:url";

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
      allow: [searchForWorkspaceRoot(process.cwd()), unkernelDir, ghosttyWasmDir],
    },
  },
});
