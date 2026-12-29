import { expect, test } from "@playwright/test";

const EXPECTED_FONTS = [
	"Bricolage Grotesque:200 800",
	"Fira Code:400 500",
	"Fira Code:600 700",
	"Fira Lines:400 700",
	"Geist:400 700",
	"Kin Serif:500",
] as const;

test.describe("nishiki shore web workbench", () => {
	test.use({ contextOptions: { reducedMotion: "reduce" } });

	test("preserves the /8/ visual, font, audio, scene, and tab baseline on desktop", async ({
		page,
	}) => {
		test.setTimeout(60_000);
		const errors: Array<string> = [];
		page.on("pageerror", (error) => {
			errors.push(`pageerror: ${error.message}`);
		});
		page.on("console", (msg) => {
			if (msg.type() === "error") {
				errors.push(`console.error: ${msg.text()}`);
			}
		});

		await page.goto("/", { waitUntil: "networkidle" });
		await page.waitForFunction(() => document.documentElement.hasAttribute("data-ready"), {
			timeout: 15_000,
		});
		await page.evaluate(async () => {
			await document.fonts.ready;
		});

		await expect(page).toHaveTitle("nishiki 錦");

		const loadedFonts = await page.evaluate(() => {
			const loaded = new Set<string>();
			for (const font of document.fonts) {
				if (font.status === "loaded") {
					loaded.add(`${font.family.replaceAll('"', "")}:${font.weight}`);
				}
			}
			return [...loaded].toSorted();
		});
		expect(loadedFonts).toEqual([...EXPECTED_FONTS]);

		await expect(page.locator("canvas.scenery")).toBeVisible();
		await expect(page.locator("canvas.sky")).toBeVisible();
		await expect(page.locator("#install")).toContainText("cargo add nishiki");
		await expect(page.locator("#tab-stream")).toHaveAttribute("aria-selected", "true");
		await expect(page.locator("#tab-playground")).toHaveAttribute("aria-selected", "false");
		await expect(page.locator("#tab-sandbox")).toHaveAttribute("aria-selected", "false");

		// Sound and music menu preserves all instruments, tunes, and playback modes.
		await page.locator("#pick-sound").click();
		const soundDialog = page.getByRole("dialog", { name: "Sound" });
		await expect(soundDialog).toBeVisible();
		await expect(soundDialog.getByRole("option")).toHaveText([
			"Mallet",
			"Glass",
			"Switch",
			"Off",
			"Embers",
			"Morning",
			"River",
			"Play the tune",
			"Stay quiet",
		]);
		await page.keyboard.press("Escape");

		// Theme menu preserves all 4 photographic scenes.
		await page.locator("#pick-theme").click();
		const themeDialog = page.getByRole("dialog", { name: "Theme and scene" });
		await expect(themeDialog).toBeVisible();
		const sceneButtons = themeDialog.getByRole("group", { name: "Scene" }).getByRole("button");
		await expect(sceneButtons).toHaveCount(4);
		await expect(sceneButtons.nth(0)).toHaveAccessibleName("North coast");
		await expect(sceneButtons.nth(1)).toHaveAccessibleName("Pine ridge");
		await expect(sceneButtons.nth(2)).toHaveAccessibleName("Dunes");
		await expect(sceneButtons.nth(3)).toHaveAccessibleName("High ridge");
		await page.keyboard.press("Escape");
		await expect(themeDialog).toBeHidden();

		// Playground tab activates and highlights code via nishiki_wasm.
		await page.locator("#tab-playground").click();
		await expect(page.locator("#tab-playground")).toHaveAttribute("aria-selected", "true");
		await expect(page.locator("html")).toHaveAttribute("data-tab", "playground");

		// Sandbox tab activates cleanly.
		await page.locator("#tab-sandbox").click();
		await expect(page.locator("#tab-sandbox")).toHaveAttribute("aria-selected", "true");
		await expect(page.locator("html")).toHaveAttribute("data-tab", "sandbox");

		expect(errors).toEqual([]);
	});

	test("renders cleanly at mobile viewport without errors", async ({ page }) => {
		const errors: Array<string> = [];
		page.on("pageerror", (error) => {
			errors.push(`pageerror: ${error.message}`);
		});
		page.on("console", (msg) => {
			if (msg.type() === "error") {
				errors.push(`console.error: ${msg.text()}`);
			}
		});

		await page.setViewportSize({ width: 390, height: 844 });
		await page.goto("/", { waitUntil: "networkidle" });
		await page.waitForFunction(() => document.documentElement.hasAttribute("data-ready"), {
			timeout: 15_000,
		});

		await expect(page.locator("canvas.scenery")).toBeVisible();
		await expect(page.locator("#tab-stream")).toBeVisible();
		expect(errors).toEqual([]);
	});
});
