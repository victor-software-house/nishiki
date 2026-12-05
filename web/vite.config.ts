import { fileURLToPath } from "node:url";

import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

export default defineConfig({
  base: process.env.VITE_BASE ?? "/",
  plugins: [tailwindcss()],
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
