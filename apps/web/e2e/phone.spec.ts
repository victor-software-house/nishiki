import { AxeBuilder } from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import type { Locator, Page } from "@playwright/test";

test.use({ viewport: { width: 390, height: 844 }, hasTouch: true });

async function ready(page: Page): Promise<void> {
  await expect(page.locator("html")).toHaveClass(/\bsettled\b/, { timeout: 10_000 });
}

/** Every axe violation on the page, WCAG AA colour contrast and target size included. */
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

/** The element's box, which the test needs to exist. */
async function box(page: Page, selector: string) {
  const found = await page.locator(selector).first().boundingBox();
  expect(found, `${selector} has a box`).not.toBeNull();
  return found ?? { x: 0, y: 0, width: 0, height: 0 };
}

/** Whether nothing covers the centre of the element, so a sighted keyboard user sees its focus. */
async function uncovered(target: Locator): Promise<boolean> {
  return target.first().evaluate((el) => {
    const r = el.getBoundingClientRect();
    const hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
    return hit !== null && el.contains(hit);
  });
}

test("a phone gets one 44 px app bar and the tabs in a bar at the bottom", async ({ page }) => {
  await page.goto("./");
  await ready(page);

  const top = await box(page, ".top");
  expect(top.height).toBe(44);
  for (const name of ["Docs", "X (@verymuchvictor)", "GitHub"]) {
    await expect(page.getByRole("link", { name, exact: true })).toBeVisible();
  }
  await expect(page.getByRole("button", { name: "Open the command palette" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Change the photograph" })).toBeVisible();

  const nav = page.getByRole("navigation", { name: "Primary" });
  const navBox = await nav.boundingBox();
  expect(navBox).not.toBeNull();
  if (navBox) {
    expect(navBox.y + navBox.height, "the tab bar sits on the bottom edge").toBeCloseTo(844, 0);
    expect(navBox.width).toBe(390);
  }
  expect(await nav.evaluate((el) => getComputedStyle(el).display)).not.toBe("contents");

  await page.getByRole("tab", { name: "Playground" }).click();
  await expect(page.getByRole("tab", { name: "Playground" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
});

test("the phone playground keeps one row above the code and runs edge to edge", async ({
  page,
}) => {
  await page.goto("./?tab=playground");
  await ready(page);

  const code = page.getByRole("region", { name: "Code editor viewport" });
  await expect(code).toBeVisible();
  const codeBox = await code.boundingBox();
  expect(codeBox).not.toBeNull();
  if (codeBox) {
    expect(codeBox.y, "the app bar and one playground row sit above line 1").toBeLessThanOrEqual(
      90,
    );
    expect(codeBox.x).toBe(0);
    expect(codeBox.width).toBe(390);
  }
  await expect(page.locator(".nk-pg-toolbar")).toBeHidden();
  await expect(page.locator(".nk-pg-status")).toBeHidden();
  await expect(page.getByRole("button", { name: "Stream", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Wrap lines" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Show token inspector" })).toBeVisible();
});

test("tabbing along the sample strip brings each focused tab wholly into view", async ({
  page,
}) => {
  await page.goto("./?tab=playground");
  await ready(page);

  const tabs = page.locator(".nk-sample-tab");
  await tabs.first().focus();
  const count = await tabs.count();
  for (let i = 1; i < count; i += 1) {
    await page.keyboard.press("Tab");
    await expect(tabs.nth(i)).toBeFocused();
    await expect
      .poll(() => uncovered(tabs.nth(i)), { message: `sample tab ${i} is in view` })
      .toBe(true);
  }
});

test("the settings sheet opens, keeps an inner Escape for its popup, and closes", async ({
  page,
}) => {
  await page.goto("./?tab=playground");
  await ready(page);

  const toggle = page.getByRole("button", { name: "Playground settings" });
  const sheet = page.getByRole("group", { name: "Playground settings" });
  await toggle.click();
  await expect(toggle).toHaveAttribute("aria-expanded", "true");
  await expect(sheet).toBeVisible();
  await expect(sheet).toBeFocused();
  for (const name of ["Language", "Theme"]) {
    await expect(page.getByRole("combobox", { name, exact: true })).toBeVisible();
  }
  await expect(page.getByRole("button", { name: "CSS Custom Highlight API" })).toBeVisible();

  await page.getByRole("combobox", { name: "Theme", exact: true }).click();
  await expect(page.getByRole("combobox", { name: "Search theme", exact: true })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(sheet, "Escape in the popup closes only the popup").toBeVisible();

  await page.keyboard.press("Escape");
  await expect(sheet).toBeHidden();
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await expect(toggle).toBeFocused();

  await toggle.click();
  await expect(sheet).toBeVisible();
  await page.getByRole("button", { name: "Close settings" }).click();
  await expect(sheet).toBeHidden();
});

test("tabbing out of the settings sheet dismisses it, so focus never lands under it", async ({
  page,
}) => {
  await page.goto("./?tab=playground");
  await ready(page);

  const sheet = page.getByRole("group", { name: "Playground settings" });
  await page.getByRole("button", { name: "Playground settings" }).click();
  await expect(sheet).toBeFocused();
  await page.getByRole("button", { name: "Close settings" }).focus();
  await page.keyboard.press("Tab");
  await expect(sheet).toBeHidden();
  await expect

    .poll(() => uncovered(page.locator(":focus")), { message: "the focused control is in view" })
    .toBe(true);
});

test("the inspector is a bottom sheet that only its Inspect button opens", async ({ page }) => {
  await page.goto("./?tab=playground");
  await ready(page);

  const body = page.locator(".nk-pg-body");
  await expect(body).toHaveAttribute("data-inspect", "false");
  await page.getByRole("textbox", { name: "Code" }).click({ position: { x: 24, y: 10 } });
  await page.waitForTimeout(150);
  await expect(body, "a tap in the code never raises the sheet").toHaveAttribute(
    "data-inspect",
    "false",
  );

  await page.getByRole("button", { name: "Show token inspector" }).click();
  await expect(body).toHaveAttribute("data-inspect", "true");
  const inspector = await box(page, ".nk-pg-inspector-cell");
  expect(inspector.x).toBe(0);
  expect(inspector.width).toBe(390);
  await page.waitForTimeout(300);
  const wrap = page.getByRole("button", { name: "Wrap lines" });
  expect(await uncovered(wrap), "Wrap stays above the sheet").toBe(true);

  await page.getByRole("button", { name: "Close token inspector" }).click();
  await expect(body).toHaveAttribute("data-inspect", "false");
});

test("the inspector sheet follows a drag down on its head and dismisses", async ({ page }) => {
  await page.goto("./?tab=playground");
  await ready(page);

  await page.getByRole("button", { name: "Show token inspector" }).click();
  const body = page.locator(".nk-pg-body");
  await expect(body).toHaveAttribute("data-inspect", "true");
  await page.waitForTimeout(300);
  const head = await box(page, ".nk-pg-inspector-head");
  const x = head.x + head.width / 2;
  const y = head.y + 12;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y + 180, { steps: 8 });
  await page.mouse.up();
  await expect(body).toHaveAttribute("data-inspect", "false");
});

for (const tab of ["Stream", "Playground", "Sandbox"]) {
  test(`the phone ${tab} tab has no axe violations`, async ({ page }) => {
    await page.goto("./");
    await ready(page);
    await page.getByRole("tab", { name: tab }).click();
    await page.waitForTimeout(700);
    expect(await violations(page)).toEqual([]);
  });
}

test("the phone playground with both sheets open has no axe violations", async ({ page }) => {
  await page.goto("./?tab=playground");
  await ready(page);
  await page.getByRole("button", { name: "Show token inspector" }).click();
  await page.getByRole("button", { name: "Playground settings" }).click();
  await expect(page.getByRole("group", { name: "Playground settings" })).toBeVisible();
  await page.waitForTimeout(400);
  expect(await violations(page)).toEqual([]);
});

test("wider screens never show the phone parts", async ({ page }) => {
  await page.setViewportSize({ width: 780, height: 720 });
  await page.goto("./?tab=playground");
  await ready(page);
  await expect(page.locator(".nk-pg-toolbar")).toBeVisible();
  await expect(page.locator(".nk-pg-quick")).toBeHidden();
  await expect(page.locator(".nk-pg-sheet-head")).toBeHidden();
  await expect(page.locator(".tabs .ic").first()).toBeHidden();
  const nav = await box(page, "nav[aria-label='Primary']");
  expect(nav.y, "the tabs stay in the header row").toBeLessThan(64);
});
