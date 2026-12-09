import { AxeBuilder } from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

async function ready(page: Page): Promise<void> {
  await expect(page.locator("html")).toHaveClass(/\bsettled\b/, { timeout: 10_000 });
}

/** Every axe violation on the page, WCAG AA colour contrast included. */
async function violations(page: Page) {
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"])
    .analyze();
  return results.violations.map((v) => ({
    id: v.id,
    impact: v.impact,
    targets: v.nodes.map((n) => n.target),
  }));
}

test("Stream tab has no axe violations", async ({ page }) => {
  await page.goto("./");
  await ready(page);
  expect(await violations(page)).toEqual([]);
});

test("Playground tab has no axe violations", async ({ page }) => {
  await page.goto("./");
  await ready(page);
  await page.getByRole("tab", { name: "Playground" }).click();
  await expect(page.locator("#playground-host-shell [role='textbox']")).toBeVisible();
  await expect(page.locator(".nk-pg-status-mode")).toBeVisible();
  expect(await violations(page)).toEqual([]);
});

test("Playground with the inspector closed has no axe violations", async ({ page }) => {
  await page.goto("./");
  await ready(page);
  await page.getByRole("tab", { name: "Playground" }).click();
  await expect(page.locator("#playground-host-shell [role='textbox']")).toBeVisible();
  await page.getByRole("button", { name: "Close token inspector" }).click();
  const toggle = page.locator("[data-inspector-toggle]");
  await expect(toggle).toBeVisible();
  await expect.poll(() => toggle.evaluate((el) => getComputedStyle(el).opacity)).toBe("1");
  expect(await violations(page)).toEqual([]);
});

test("Playground with an open combobox has no axe violations", async ({ page }) => {
  await page.goto("./");
  await ready(page);
  await page.getByRole("tab", { name: "Playground" }).click();
  await page.getByRole("combobox", { name: "Theme", exact: true }).click();
  await expect(page.getByRole("combobox", { name: "Search theme", exact: true })).toBeFocused();
  expect(await violations(page)).toEqual([]);
});

test("Sandbox tab has no axe violations", async ({ page }) => {
  await page.goto("./");
  await ready(page);
  await page.getByRole("tab", { name: "Sandbox" }).click();
  await expect(page.getByRole("button", { name: "Boot Linux 7.x" })).toBeVisible();
  expect(await violations(page)).toEqual([]);
});
