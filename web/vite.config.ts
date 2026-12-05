import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [tailwindcss()],
  resolve: {
    alias: {
      "@": new URL("./src", import.meta.url).pathname,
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
