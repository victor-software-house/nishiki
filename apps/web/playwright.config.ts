import process from "node:process";
import { defineConfig, devices } from "@playwright/test";

const port = 4173;
const base = process.env["VITE_BASE"] ?? "/";
const isCi = Boolean(process.env["CI"]);
const executablePath = process.env["PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH"];

/**
 * Runs the browser tests in `e2e/` against the production bundle in `dist/`, served by `vp preview`.
 *
 * `mise run //apps/web:e2e` builds the bundle first.
 */
export default defineConfig({
	testDir: "e2e",
	forbidOnly: isCi,
	workers: 1,
	reporter: isCi ? [["github"], ["list"]] : "list",
	use: {
		baseURL: `http://127.0.0.1:${port}${base}`,
		trace: "retain-on-failure",
		...(executablePath !== undefined && executablePath !== ""
			? { launchOptions: { executablePath } }
			: null),
	},
	projects: [
		{
			name: "chromium",
			use: { ...devices["Desktop Chrome"], viewport: { width: 1440, height: 900 } },
		},
	],
	webServer: {
		command: `./node_modules/.bin/vp preview --port ${port} --strictPort --host 127.0.0.1`,
		url: `http://127.0.0.1:${port}${base}`,
		reuseExistingServer: !isCi,
	},
});
