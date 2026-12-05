import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import tailwindcss from "@tailwindcss/vite";
import type { Plugin } from "vite";
import { defineConfig } from "vite";

function computePublicHash(filename: string, fallback: string): string {
  const filePath = fileURLToPath(new URL(`./public/${filename}`, import.meta.url));
  if (!existsSync(filePath)) {
    return fallback;
  }
  return createHash("sha256").update(readFileSync(filePath)).digest("hex").slice(0, 12);
}

const base = process.env.VITE_BASE ?? "/";
const wasmHash = computePublicHash("nishiki.wasm", "dev");
const ghosttyHash = computePublicHash("ghostty-vt.wasm", "1.0.2");

function preloadWasmPlugin(): Plugin {
  const tags = [
    `    <link rel="preload" href="${base}nishiki.wasm?v=${wasmHash}" as="fetch" crossorigin />`,
    `    <link rel="preload" href="${base}ghostty-vt.wasm?v=${ghosttyHash}" as="fetch" crossorigin />`,
  ].join("\n");
  return {
    name: "nishiki-preload-wasm",
    transformIndexHtml(html) {
      return html.replace("</head>", `${tags}\n  </head>`);
    },
  };
}

export default defineConfig({
  base,
  define: {
    __WASM_HASH__: JSON.stringify(wasmHash),
    __GHOSTTY_HASH__: JSON.stringify(ghosttyHash),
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
    cssCodeSplit: true,
    reportCompressedSize: true,
  },
  server: {
    port: 47_835,
    fs: {
      strict: false,
    },
  },
});
