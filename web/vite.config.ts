import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import tailwindcss from "@tailwindcss/vite";
import type { Plugin } from "vite";
import { defineConfig } from "vite";

function computeWasmHash(): string {
  const wasmPath = fileURLToPath(new URL("./public/nishiki.wasm", import.meta.url));
  if (!existsSync(wasmPath)) {
    return "dev";
  }
  return createHash("sha256").update(readFileSync(wasmPath)).digest("hex").slice(0, 12);
}

const base = process.env.VITE_BASE ?? "/";
const wasmHash = computeWasmHash();

function preloadWasmPlugin(): Plugin {
  const href = `${base}nishiki.wasm?v=${wasmHash}`;
  return {
    name: "nishiki-preload-wasm",
    transformIndexHtml(html) {
      return html.replace(
        "</head>",
        `    <link rel="preload" href="${href}" as="fetch" crossorigin />\n  </head>`,
      );
    },
  };
}

export default defineConfig({
  base,
  define: {
    __WASM_HASH__: JSON.stringify(wasmHash),
  },
  plugins: [tailwindcss(), preloadWasmPlugin()],
  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
    },
  },
  build: {
    target: "es2022",
    sourcemap: false,
  },
  server: {
    port: 47_835,
    proxy: {
      "/api": "http://127.0.0.1:47834",
      "/ws": {
        target: "ws://127.0.0.1:47834",
        ws: true,
      },
    },
  },
});
