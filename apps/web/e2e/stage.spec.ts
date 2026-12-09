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

/** Whether an element's content fits its box, so it neither scrolls nor clips. */
async function fits(page: Page, selector: string): Promise<boolean> {
  return page
    .locator(selector)
    .first()
    .evaluate((node) => node.scrollWidth <= node.clientWidth);
}

for (const width of [780, 860, 960]) {
  test(`playground toolbar and status bar keep one row at ${width} px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 720 });
    await page.goto("./");
    await revealStarted(page);
    await page.getByRole("tab", { name: "Playground" }).click();
    const theme = page.getByRole("combobox", { name: "Theme", exact: true });
    await expect(theme).toContainText("github-dark-default");
    await expect(page.locator(".nk-pg-status-mode")).toHaveAttribute("data-renderer", /.+/);

    expect(await fits(page, ".nk-pg-toolbar"), "toolbar never scrolls sideways").toBe(true);
    expect(await fits(page, ".nk-pg-status"), "status bar never clips").toBe(true);
    expect(await theme.evaluate((node) => node.scrollWidth <= node.clientWidth)).toBe(true);
    expect(
      await page
        .locator(".nk-pg-toolbar")
        .evaluate((node) => ("offsetHeight" in node ? Number(node.offsetHeight) : 0)),
    ).toBe(46);
    expect(
      await page
        .locator(".nk-pg-status")
        .evaluate((node) => ("offsetHeight" in node ? Number(node.offsetHeight) : 0)),
    ).toBe(28);
    await expect(page.locator(".nk-pg-status")).not.toContainText("github-dark-default");
  });
}

test("the inspector splitter resizes by key, collapses and keeps its width", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("./");
  await revealStarted(page);
  await page.getByRole("tab", { name: "Playground" }).click();

  const splitter = page.getByRole("separator", { name: "Resize token inspector" });
  await expect(splitter).toHaveAttribute("aria-valuenow", "300");
  await splitter.focus();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("Shift+ArrowLeft");
  await expect(splitter).toHaveAttribute("aria-valuenow", "364");

  await page.getByRole("button", { name: "Close token inspector" }).click();
  await expect(page.locator(".nk-pg-body")).toHaveAttribute("data-inspect", "false");
  await page.getByRole("button", { name: "Show token inspector" }).click();
  await expect(page.locator(".nk-pg-body")).toHaveAttribute("data-inspect", "true");

  await page.reload();
  await revealStarted(page);
  await page.getByRole("tab", { name: "Playground" }).click();
  await expect(splitter).toHaveAttribute("aria-valuenow", "364");
  await expect(page.getByRole("button", { name: "Wrap lines" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("the language combobox searches inside its popup and picks with Enter", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("./");
  await revealStarted(page);
  await page.getByRole("tab", { name: "Playground" }).click();

  const language = page.getByRole("combobox", { name: "Language", exact: true });
  await expect(language).toContainText("Auto");
  await expect(page.getByRole("button", { name: /^Search/ })).toHaveCount(0);

  await language.click();
  const search = page.getByRole("combobox", { name: "Search language", exact: true });
  await expect(search).toBeFocused();
  await search.fill("pyth");
  await expect(page.getByRole("option", { name: /^python/ })).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(search).toBeHidden();
  await expect(language).toContainText("python");

  await language.click();
  await page.keyboard.press("Escape");
  await expect(language).toBeFocused();
});

/** Whether each token mark is set, and how many ranges the selection holds. */
async function marks(page: Page) {
  return page.evaluate(() => ({
    active: CSS.highlights.has("nk-active-token"),
    hover: CSS.highlights.has("nk-hover-token"),
    ranges: document.getSelection()?.rangeCount ?? 0,
  }));
}

test("closing the inspector clears its marks, and a click in the editor reopens it", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("./");
  await revealStarted(page);
  await page.getByRole("tab", { name: "Playground" }).click();

  const code = page.getByRole("textbox", { name: "Code" });
  const body = page.locator(".nk-pg-body");
  await code.click({ position: { x: 24, y: 10 } });
  await expect.poll(async () => (await marks(page)).active).toBe(true);

  await page.getByRole("button", { name: "Close token inspector" }).click();
  await expect(body).toHaveAttribute("data-inspect", "false");
  expect(await marks(page)).toEqual({ active: false, hover: false, ranges: 0 });

  await code.hover({ position: { x: 60, y: 10 } });
  await page.waitForTimeout(150);
  await expect(body, "hover alone never reopens the inspector").toHaveAttribute(
    "data-inspect",
    "false",
  );
  expect((await marks(page)).hover).toBe(false);

  await code.click({ position: { x: 24, y: 10 } });
  await expect(body).toHaveAttribute("data-inspect", "true");
  await expect.poll(async () => (await marks(page)).active).toBe(true);
});

test("the inspector splitter follows a pointer drag and resets on double-click", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("./");
  await revealStarted(page);
  await page.getByRole("tab", { name: "Playground" }).click();

  const splitter = page.getByRole("separator", { name: "Resize token inspector" });
  await expect(splitter).toHaveAttribute("aria-valuenow", "300");
  const box = await splitter.boundingBox();
  expect(box).not.toBeNull();
  if (box) {
    const x = box.x + box.width / 2;
    const y = box.y + box.height / 2;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x - 60, y, { steps: 6 });
    await page.mouse.up();
  }
  const width = Number(await splitter.getAttribute("aria-valuenow"));
  expect(width).toBeGreaterThanOrEqual(350);
  expect(width).toBeLessThanOrEqual(370);

  await splitter.dblclick();
  await expect(splitter).toHaveAttribute("aria-valuenow", "300");
});

for (const width of [1024, 1280]) {
  test(`the stream strip shows the whole scenario label at ${width} px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 });
    await page.goto("./");
    await revealStarted(page);
    const labels = page.locator(".strip .path .ff-select-trigger > .truncate");
    await expect(labels.first()).toBeVisible();
    const clipped = await labels.evaluateAll((spans) =>
      spans.filter((span) => span.scrollWidth > span.clientWidth).map((span) => span.textContent),
    );
    expect(clipped, "no scenario label ends in an ellipsis while the strip has room").toEqual([]);
  });
}

test("playground editor supports word-grouped Cmd/Ctrl+Z undo and redo", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("./?tab=playground");
  await revealStarted(page);

  const editor = page.locator("#playground-host-shell [role='textbox']");
  await expect(editor).toBeVisible();
  const initial = (await editor.textContent()) ?? "";
  await editor.click();
  await page.keyboard.press("End");
  await page.keyboard.type("alpha ");
  await page.keyboard.type("beta");
  await expect(editor).toContainText("alpha beta");

  await page.keyboard.press("ControlOrMeta+z");
  await expect(editor).toContainText("alpha ");
  await expect(editor).not.toContainText("alpha beta");

  await page.keyboard.press("ControlOrMeta+z");
  expect((await editor.textContent()) ?? "").toBe(initial);

  await page.keyboard.press("ControlOrMeta+Shift+z");
  await expect(editor).toContainText("alpha ");
});

/**
 * Records each transition that starts on the element `selector` finds, and on its descendants.
 *
 * Each entry reads `<data-inspect of .nk-pg-body>:<target>:<property>`, in the element's `data-transitions`.
 * The target is `self`, `icon` for an icon button inside, or `other`.
 */
async function recordTransitions(page: Page, selector: string): Promise<void> {
  await page.evaluate((sel) => {
    const target = document.querySelector<HTMLElement>(sel);
    if (!target) {
      return;
    }
    target.dataset["transitions"] = "";
    target.addEventListener("transitionrun", (ev) => {
      const node = ev.target;
      if (
        typeof node !== "object" ||
        node === null ||
        !("className" in node) ||
        typeof node.className !== "string" ||
        !("propertyName" in ev) ||
        typeof ev.propertyName !== "string"
      ) {
        return;
      }
      const inspect = document.querySelector(".nk-pg-body")?.getAttribute("data-inspect") ?? "";
      const kind =
        node === target
          ? "self"
          : node.className.split(" ").includes("nk-pg-icon")
            ? "icon"
            : "other";
      const prev = target.dataset["transitions"] ?? "";
      target.dataset["transitions"] =
        `${prev}${prev ? "," : ""}${inspect}:${kind}:${ev.propertyName}`;
    });
  }, selector);
}

test("playground inspector sidebar and its toggle beside Wrap lines animate on close and open", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("./?tab=playground");
  await revealStarted(page);

  const body = page.locator(".nk-pg-body");
  const reveal = page.locator(".nk-pg-reveal");
  const toggle = page.locator("[data-inspector-toggle]");
  const wrap = page.getByRole("button", { name: "Wrap lines" });
  await expect(body).toHaveAttribute("data-inspect", "true");
  await expect(reveal).toHaveAttribute("inert", "");
  await expect(toggle).toBeHidden();
  await recordTransitions(page, ".nk-pg-body");
  await recordTransitions(page, ".nk-pg-reveal");

  const head = await page.locator(".nk-pg-editor-head").boundingBox();
  const wrapOpen = await wrap.boundingBox();
  expect(head).not.toBeNull();
  expect(wrapOpen).not.toBeNull();
  if (head && wrapOpen) {
    expect(
      head.x + head.width - (wrapOpen.x + wrapOpen.width),
      "Wrap lines sits at the right edge while the inspector is open",
    ).toBeLessThanOrEqual(4);
  }

  await page.getByRole("button", { name: "Close token inspector" }).click();
  await expect(body).toHaveAttribute("data-inspect", "false");
  await expect
    .poll(async () => (await body.getAttribute("data-transitions")) ?? "")
    .toContain("false:self:grid-template-columns");
  await expect
    .poll(async () => (await reveal.getAttribute("data-transitions")) ?? "")
    .toContain("false:self:width");
  await expect
    .poll(async () => (await reveal.getAttribute("data-transitions")) ?? "")
    .toContain("false:icon:opacity");
  await expect(toggle).toBeVisible();
  await expect.poll(() => toggle.evaluate((el) => getComputedStyle(el).opacity)).toBe("1");

  const headClosed = await page.locator(".nk-pg-editor-head").boundingBox();
  const wrapClosed = await wrap.boundingBox();
  const toggleBox = await toggle.boundingBox();
  expect(headClosed).not.toBeNull();
  expect(wrapClosed).not.toBeNull();
  expect(toggleBox).not.toBeNull();
  if (headClosed && wrapClosed && toggleBox) {
    expect(
      headClosed.x + headClosed.width - (wrapClosed.x + wrapClosed.width),
      "Wrap lines left room at the right edge for the toggle",
    ).toBeGreaterThanOrEqual(30);
    expect(toggleBox.x, "the toggle sits right of Wrap lines").toBeGreaterThanOrEqual(
      wrapClosed.x + wrapClosed.width,
    );
    expect(
      headClosed.x + headClosed.width - (toggleBox.x + toggleBox.width),
      "the toggle sits at the right edge once revealed",
    ).toBeLessThanOrEqual(4);
    expect(toggleBox.width).toBe(28);
  }

  await toggle.click();
  await expect(body).toHaveAttribute("data-inspect", "true");
  await expect
    .poll(async () => (await body.getAttribute("data-transitions")) ?? "")
    .toContain("true:self:grid-template-columns");
  await expect
    .poll(async () => (await reveal.getAttribute("data-transitions")) ?? "")
    .toContain("true:self:width");
  await expect(reveal).toHaveAttribute("inert", "");
  await expect(toggle).toBeHidden();
  await expect(page.locator(".ff-tooltip", { hasText: "Show token inspector" })).toHaveCount(0);
});

test("closing the inspector from the keyboard returns focus to its toggle", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("./?tab=playground");
  await revealStarted(page);

  const close = page.getByRole("button", { name: "Close token inspector" });
  const toggle = page.locator("[data-inspector-toggle]");
  await close.focus();
  await page.keyboard.press("Enter");
  await expect(page.locator(".nk-pg-body")).toHaveAttribute("data-inspect", "false");
  await expect(toggle).toBeFocused();

  await page.keyboard.press("Enter");
  await expect(page.locator(".nk-pg-body")).toHaveAttribute("data-inspect", "true");
  await expect(page.locator(".nk-pg-reveal")).toHaveAttribute("inert", "");
});
