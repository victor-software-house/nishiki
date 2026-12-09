import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

/** Waits for the load reveal to start, which sets `go` on the root element. */
async function revealStarted(page: Page): Promise<void> {
  await expect(page.locator("html")).toHaveClass(/\bgo\b/);
}

/**
 * One scroll gesture over the stream window, then 600 ms on the page clock for the scene to answer it.
 *
 * The scene starts a new wheel gesture after a 200 ms gap in `event.timeStamp`.
 * That time stamp follows real time and not the page clock.
 * So the step first waits 250 ms of real time.
 * The page clock stays paused through that wait, so the reveal's own end cannot fire.
 */
async function scrollStep(page: Page): Promise<void> {
  await page.waitForTimeout(250);
  await page.mouse.move(600, 400);
  await page.mouse.wheel(0, 120);
  await page.clock.runFor(600);
}

test("a scroll during the load reveal fades the heading and keeps the window's reveal", async ({
  page,
}) => {
  await page.clock.install();
  await page.goto("./");
  await revealStarted(page);
  await page.clock.pauseAt(await page.evaluate(() => Date.now() + 100));
  await scrollStep(page);
  const windowReveal = await page
    .locator(".scene .win")
    .evaluate((win) => win.getAnimations().map((a) => a.playState));
  expect(windowReveal, "the window's reveal runs on after the first scroll").toContain("running");
  await scrollStep(page);
  const heading = await page.locator(".scene .hero h1").evaluate((h1) => {
    const style = getComputedStyle(h1);
    return {
      revealEnded: document.documentElement.classList.contains("settled"),
      opacity: Number(style.opacity),
      fade: Number(style.getPropertyValue("--hero-o").trim() || "1"),
    };
  });
  expect(heading.revealEnded, "the check runs before the reveal's own end").toBe(false);
  expect(heading.fade, "two scroll steps fade the heading out").toBeLessThan(0.1);
  expect(heading.opacity, "the heading follows the scene's fade").toBeCloseTo(heading.fade, 1);
});

test("the playground composes in, part by part, when its tab shows", async ({ page }) => {
  await page.goto("./");
  await revealStarted(page);
  await page.getByRole("tab", { name: "Playground" }).click();
  const parts = page.locator("#playground-host-shell .cv");
  await expect(parts.first()).toBeVisible();
  const readDelays = () =>
    parts.evaluateAll((els) =>
      els.flatMap((part) =>
        part.getAnimations().map((a) => Number(a.effect?.getTiming().delay ?? -1)),
      ),
    );
  await expect.poll(async () => (await readDelays()).length).toBeGreaterThan(1);
  const delays = await readDelays();
  expect(delays).toEqual([...delays].sort((a, b) => a - b));
});
