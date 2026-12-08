import { defineConfig, devices } from "@playwright/test";

const port = 4173;
const base = process.env.VITE_BASE ?? "/";

/**
 * Runs the browser tests in `e2e/` against the production bundle in `dist/`, served by `vite preview`.
 *
 * `mise run //apps/web:e2e` builds the bundle first.
 */
export default defineConfig({
  testDir: "e2e",
  forbidOnly: Boolean(process.env.CI),
  ...(process.env.CI ? { workers: 1 } : {}),
  reporter: process.env.CI ? [["github"], ["list"]] : "list",
  use: {
    baseURL: `http://127.0.0.1:${port}${base}`,
    trace: "retain-on-failure",
  },
  projects: [
    {
      name: "chromium",
      use: { ...devices["Desktop Chrome"], viewport: { width: 1190, height: 770 } },
    },
  ],
  webServer: {
    command: `vite preview --port ${port} --strictPort --host 127.0.0.1`,
    url: `http://127.0.0.1:${port}${base}`,
    reuseExistingServer: !process.env.CI,
  },
});
