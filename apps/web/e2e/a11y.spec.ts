import { AxeBuilder } from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

async function ready(page: Page): Promise<void> {
  await expect(page.locator("html")).toHaveClass(/\bgo\b/);
}

test("Stream tab has no critical, landmark, or keyboard-scroll axe violations", async ({
  page,
}) => {
  await page.goto("./");
  await ready(page);

  const results = await new AxeBuilder({ page }).analyze();
  const blocking = results.violations.filter((v) => {
    if (v.id === "region" || v.id === "scrollable-region-focusable") {
      return true;
    }
    if (v.impact === "critical") {
      return true;
    }
    if (v.impact === "serious" && v.id !== "color-contrast") {
      return true;
    }
    return false;
  });

  expect(blocking.map((v) => ({ id: v.id, impact: v.impact, nodes: v.nodes.length }))).toEqual([]);
});

test("Playground tab has no serious or critical axe violations", async ({ page }) => {
  await page.goto("./");
  await ready(page);
  await page.getByRole("tab", { name: "Playground" }).click();
  await expect(page.locator("#playground-host-shell [role='textbox']")).toBeVisible();

  const results = await new AxeBuilder({ page }).analyze();
  const blocking = results.violations.filter(
    (v) => v.impact === "critical" || v.impact === "serious" || v.id === "region",
  );

  expect(blocking.map((v) => ({ id: v.id, impact: v.impact, nodes: v.nodes.length }))).toEqual([]);
});

test("Sandbox tab has no serious or critical axe violations", async ({ page }) => {
  await page.goto("./");
  await ready(page);
  await page.getByRole("tab", { name: "Sandbox" }).click();
  await expect(page.getByRole("button", { name: "Boot Linux 7.x" })).toBeVisible();

  const results = await new AxeBuilder({ page }).analyze();
  const blocking = results.violations.filter(
    (v) => v.impact === "critical" || v.impact === "serious" || v.id === "region",
  );

  expect(blocking.map((v) => ({ id: v.id, impact: v.impact, nodes: v.nodes.length }))).toEqual([]);
});
