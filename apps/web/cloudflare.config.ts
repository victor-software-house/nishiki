import { defineConfig } from "cf/config";

export default defineConfig({
  worker: {
    name: "nishiki-web",
    compatibilityDate: "2026-11-27",
    workersDev: false,
    previewUrls: false,
    domains: ["nishiki.vsh.dev"],
  },
});
