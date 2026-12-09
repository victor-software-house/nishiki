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

test("the sandbox composes in, part by part, when its tab shows", async ({ page }) => {
  await page.goto("./");
  await revealStarted(page);
  await page.getByRole("tab", { name: "Sandbox" }).click();
  const parts = page.locator("#sandbox-host-shell .cv");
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

test("high-speed stream finishes cleanly without end-of-stream drop and accepts word selection", async ({
  context,
  page,
}) => {
  const errors: Array<string> = [];
  page.on("pageerror", (err) => errors.push(err.message));
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);

  await page.addInitScript(() => {
    let maxScrollTop = 0;
    let maxDrop = 0;
    let samples = 0;
    const tick = () => {
      const el = document.querySelector<HTMLElement>(".scene .term-host .nk-vt-scroll");
      if (el) {
        const y = el.scrollTop;
        if (y > maxScrollTop) {
          maxScrollTop = y;
        } else if (maxScrollTop - y > maxDrop) {
          maxDrop = maxScrollTop - y;
        }
        samples += 1;
        document.documentElement.dataset["nkMaxDrop"] = String(maxDrop);
        document.documentElement.dataset["nkSamples"] = String(samples);
      }
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });

  await page.goto("./?tps=50000&loop=0");
  await revealStarted(page);

  await expect(page.getByRole("button", { name: "Play (Space)" })).toBeVisible({ timeout: 15_000 });
  await page.waitForTimeout(300);

  const track = await page.evaluate(() => ({
    maxDrop: Number(document.documentElement.dataset["nkMaxDrop"] ?? "-1"),
    samples: Number(document.documentElement.dataset["nkSamples"] ?? "0"),
  }));
  expect(track.samples, "scroll tracker observed frames").toBeGreaterThan(2);
  expect(track.maxDrop, "stream end never jumps scrollTop backward").toBeGreaterThanOrEqual(0);
  expect(track.maxDrop, "stream end never jumps scrollTop backward").toBeLessThanOrEqual(2);

  const slider = page.getByRole("slider", { name: "Timeline scrubber" });
  const nowVal = Number(await slider.getAttribute("aria-valuenow"));
  const maxVal = Number(await slider.getAttribute("aria-valuemax"));
  expect(maxVal, "stream has non-zero timeline duration").toBeGreaterThan(0);
  expect(nowVal, "high-speed stream delivered the final chunk").toBeGreaterThanOrEqual(maxVal - 50);

  const scroller = page.locator(".scene .term-host .nk-vt-scroll").first();
  await expect(scroller).toBeVisible();
  const box = await scroller.boundingBox();
  const stripBox = await page.locator(".scene .win .strip").first().boundingBox();
  expect(box).not.toBeNull();
  if (box) {
    const visibleTop = Math.max(box.y + 18, (stripBox ? stripBox.y + stripBox.height : box.y) + 18);
    const dragEndY = Math.min(box.y + box.height - 18, visibleTop + 120);
    await page.mouse.move(box.x + 16, visibleTop);
    await page.mouse.down();
    await page.mouse.move(box.x + Math.min(280, box.width - 16), dragEndY, { steps: 4 });
    await page.mouse.up();
  }
  await scroller.focus();
  await scroller.press("Control+Shift+C");
  await expect
    .poll(async () => (await page.evaluate(() => navigator.clipboard.readText())).trim().length, {
      message: "drag selection copies non-empty text from the Ghostty terminal",
    })
    .toBeGreaterThan(0);

  await expect
    .poll(
      async () => scroller.evaluate((el) => el.scrollHeight - (el.scrollTop + el.clientHeight)),
      { message: "finished stream settles flush at the bottom without phantom empty rows" },
    )
    .toBeLessThanOrEqual(24);
  const scrollMetrics = await scroller.evaluate((el) => ({
    scrollHeight: el.scrollHeight,
    clientHeight: el.clientHeight,
  }));
  expect(scrollMetrics.scrollHeight).toBeGreaterThan(0);
  expect(scrollMetrics.clientHeight).toBeGreaterThan(0);
  expect(errors).toEqual([]);
});

test("playground keeps the token inspector as a right sidebar on compact desktop widths", async ({
  page,
}) => {
  await page.setViewportSize({ width: 860, height: 680 });
  await page.goto("./");
  await revealStarted(page);
  await page.getByRole("tab", { name: "Playground" }).click();

  const editor = page.getByRole("region", { name: "Code editor viewport" });
  const inspector = page.getByRole("complementary", { name: "Token scope inspector" });
  await expect(editor).toBeVisible();
  await expect(inspector).toBeVisible();

  const editorBox = await editor.boundingBox();
  const inspectorBox = await inspector.boundingBox();
  expect(editorBox).not.toBeNull();
  expect(inspectorBox).not.toBeNull();
  if (editorBox && inspectorBox) {
    expect(
      inspectorBox.x,
      "inspector sits to the right of the editor, never stacked below it",
    ).toBeGreaterThanOrEqual(editorBox.x + editorBox.width - 2);
    expect(
      editorBox.height,
      "editor retains full vertical height next to the sidebar",
    ).toBeGreaterThanOrEqual(260);
  }
});
