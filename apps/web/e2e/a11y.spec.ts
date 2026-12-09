import { AxeBuilder } from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

async function ready(page: Page): Promise<void> {
  await expect(page.locator("html")).toHaveClass(/\bgo\b/);
}

async function analyzeBlocking(page: Page) {
  const results = await new AxeBuilder({ page }).analyze();
  return results.violations
    .filter(
      (v) =>
        v.id === "region" ||
        v.id === "scrollable-region-focusable" ||
        v.impact === "critical" ||
        (v.impact === "serious" && v.id !== "color-contrast"),
    )
    .map((v) => ({
      id: v.id,
      impact: v.impact,
      nodes: v.nodes.length,
      targets: v.nodes.map((n) => n.target),
    }));
}

test("Stream tab has no critical, landmark, or keyboard-scroll axe violations", async ({
  page,
}) => {
  await page.goto("./");
  await ready(page);
  expect(await analyzeBlocking(page)).toEqual([]);
});

test("Playground tab has no critical, landmark, or keyboard-scroll axe violations", async ({
  page,
}) => {
  await page.goto("./");
  await ready(page);
  await page.getByRole("tab", { name: "Playground" }).click();
  await expect(page.locator("#playground-host-shell [role='textbox']")).toBeVisible();
  expect(await analyzeBlocking(page)).toEqual([]);
});

test("Sandbox tab has no critical, landmark, or keyboard-scroll axe violations", async ({
  page,
}) => {
  await page.goto("./");
  await ready(page);
  await page.getByRole("tab", { name: "Sandbox" }).click();
  await expect(page.getByRole("button", { name: "Boot Linux 7.x" })).toBeVisible();
  expect(await analyzeBlocking(page)).toEqual([]);
});
