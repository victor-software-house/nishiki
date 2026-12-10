import { Component, Mount } from "@effect/ui";
import { Effect } from "effect";
import { requestFrame } from "@/stage/frame-clock";

/**
 * The key frames of the stream scene, in order.
 *
 * - `open`: the full heading over the stream window.
 * - `compact`: a small heading, with the install line beside the title, over a taller window.
 * - `full`: the window fills the frame and covers the heading.
 */
const STATES = ["open", "compact", "full"] as const;

type SceneState = (typeof STATES)[number];

/** The open state is skipped when it shows less than this share of the terminal. */
const OPEN_MIN_SHARE = 0.5;

/** The title's height once the heading is compact, before the scale limits apply. */
const COMPACT_TITLE_PX = 62;

/** The smallest and the largest scale of the compact title. */
const COMPACT_SCALE = { min: 0.4, max: 0.62 } as const;

/** The scale of the install line once the heading is compact. */
const COMPACT_ROW_SCALE = 0.92;

/** The gap between the compact title and the install line beside it. */
const COMPACT_SIDE_GAP_PX = 32;

/** The gap between the compact title and the install line under it, on a narrow screen. */
const COMPACT_STACK_GAP_PX = 10;

/** The gap between the compact heading and the window's top edge. */
const COMPACT_WINDOW_GAP_PX = 24;

/** How far the heading rises while the window covers it. */
const COVER_RISE_PX = 18;

/** How far the lede rises while it fades. */
const LEDE_RISE_PX = 10;

/** How far below its place the install line starts when it appears. */
const ROW_ENTER_PX = 10;

/** Below this presence the install line is hidden and moves to its new place. */
const ROW_HIDDEN = 0.04;

/** The wheel travel that moves the scene one state. */
const STEP_PX = 30;

/** A pause between wheel events this long ends a gesture. */
const GESTURE_GAP_MS = 200;

/** A gesture also starts afresh when its events rise this much, once this long has passed since its last step. */
const GESTURE_RISE_PX = 8;
const GESTURE_MIN_LOCK_MS = 600;

/**
 * The further travel, past a step, that moves the same gesture one more state.
 *
 * Each state is a detent.
 * A flick lands on the next state, and a long, deliberate scroll carries on to the one after.
 */
const DETENT_PX = 420;

/** The time a step needs to land before the same gesture can take the next one. */
const DETENT_MS = 320;

/**
 * A gesture's events are momentum once the mean of its last few sizes falls below this share of the few before.
 *
 * Momentum never pushes through a detent, so a flick stops on the next state however far it coasts.
 */
const MOMENTUM_WINDOW = 3;
const MOMENTUM_DECAY = 0.9;

/** The swipe length that moves the scene one state on a touch screen. */
const SWIPE_PX = 40;

/** One integration step of the springs, in seconds. */
const SPRING_STEP_S = 1 / 240;

/**
 * A spring toward a target, with a period in seconds and a bounce from 0 to 1.
 *
 * The period and bounce map to stiffness and damping as SwiftUI's springs do.
 */
interface Spring {
  value: number;
  velocity: number;
  target: number;
  period: number;
  readonly bounce: number;
  readonly rest: number;
}

function spring(value: number, period: number, bounce: number, rest: number): Spring {
  return { value, velocity: 0, target: value, period, bounce, rest };
}

/** Moves a spring forward by `dt` seconds and returns whether it still moves. */
function advance(motion: Spring, dt: number): boolean {
  const stiffness = ((2 * Math.PI) / motion.period) ** 2;
  const damping = (4 * Math.PI * (1 - motion.bounce)) / motion.period;
  for (let left = dt; left > 0; left -= SPRING_STEP_S) {
    const h = Math.min(left, SPRING_STEP_S);
    motion.velocity +=
      (-stiffness * (motion.value - motion.target) - damping * motion.velocity) * h;
    motion.value += motion.velocity * h;
  }
  if (
    Math.abs(motion.value - motion.target) < motion.rest &&
    Math.abs(motion.velocity) < motion.rest * 10
  ) {
    motion.value = motion.target;
    motion.velocity = 0;
    return false;
  }
  return true;
}

function jump(motion: Spring, value: number): void {
  motion.value = value;
  motion.target = value;
  motion.velocity = 0;
}

/**
 * Where the heading and the window sit in each state, in CSS pixels from the heading's top.
 *
 * `open` is the window edge's offset when the heading is full.
 */
interface Fold {
  readonly open: number;
  readonly compact: number;
  readonly titleScale: number;
  readonly rowX: number;
  readonly rowY: number;
  readonly states: ReadonlyArray<SceneState>;
}

function isElement(target: EventTarget): target is HTMLElement {
  return "scrollTop" in target && "classList" in target;
}

/** Whether a node the stage adds or removes is the hero, a stream window or a view, or contains one. */
function isScenePart(node: Node): boolean {
  return (
    isElement(node) &&
    (node.matches(".hero, .win, .view") || node.querySelector(".hero, .win > .view") !== null)
  );
}

/**
 * Measures the stream scene and returns where each state puts the heading and the window.
 *
 * The page gets `--unfold`: the window's layout starts this far above the stage, under the heading.
 * Transforms do not move layout, so the measures hold in every state.
 */
function measure(page: HTMLElement): Fold | null {
  const hero = page.querySelector<HTMLElement>(".scene .hero");
  const stage = page.querySelector<HTMLElement>(".scene .stage");
  const view = page.querySelector<HTMLElement>(".scene .win > .view");
  const title = hero?.querySelector<HTMLElement>("h1");
  const row = hero?.querySelector<HTMLElement>(".row");
  if (!hero || !stage || !view || !title || !row) {
    return null;
  }
  const open = Math.max(0, stage.offsetTop - hero.offsetTop);
  page.style.setProperty("--unfold", `${open}px`);

  const lines = [...title.querySelectorAll<HTMLElement>(":scope > span")];
  const titleWidth = Math.max(0, ...lines.map((line) => line.offsetWidth));
  const titleHeight = title.offsetHeight;
  const titleScale = Math.min(
    COMPACT_SCALE.max,
    Math.max(COMPACT_SCALE.min, COMPACT_TITLE_PX / Math.max(1, titleHeight)),
  );
  const parts = [...row.querySelectorAll<HTMLElement>(":scope > *")];
  const rowWidth = Math.max(
    0,
    ...parts.map((part) => part.offsetLeft + part.offsetWidth - row.offsetLeft),
  );
  const rowHeight = row.offsetHeight;
  const small = titleHeight * titleScale;
  const sideLeft = title.offsetLeft + titleWidth * titleScale + COMPACT_SIDE_GAP_PX;
  const side = sideLeft + rowWidth * COMPACT_ROW_SCALE <= hero.clientWidth;
  const shrink = (rowHeight * (1 - COMPACT_ROW_SCALE)) / 2;
  const rowTop = side
    ? title.offsetTop + (small - rowHeight) / 2
    : title.offsetTop + small + COMPACT_STACK_GAP_PX - shrink;
  const bottom = side
    ? title.offsetTop + Math.max(small, rowHeight - 2 * shrink)
    : rowTop + rowHeight - shrink;
  const shown = view.offsetHeight - open;
  return {
    open,
    compact: Math.min(open, bottom + COMPACT_WINDOW_GAP_PX),
    titleScale,
    rowX: side ? sideLeft - row.offsetLeft : 0,
    rowY: rowTop - row.offsetTop,
    states: shown >= view.offsetHeight * OPEN_MIN_SHARE ? STATES : STATES.slice(1),
  };
}

/**
 * Whether a nested scroller takes this wheel step instead of the scene.
 *
 * The terminal takes it only for history it can reach.
 * While it follows the stream, it has nothing below the writing row to scroll to.
 */
function nestedTakes(event: Event, page: HTMLElement, deltaY: number): boolean {
  for (const target of event.composedPath()) {
    if (target === page) {
      return false;
    }
    if (!isElement(target)) {
      continue;
    }
    const isTerminal = target.classList.contains("nk-vt-scroll");
    if (!isTerminal) {
      const overflow = getComputedStyle(target).overflowY;
      if (overflow !== "auto" && overflow !== "scroll") {
        continue;
      }
    }
    const live =
      isTerminal &&
      target.parentElement?.querySelector(".nk-vt-scrollbar")?.getAttribute("data-live") === "true";
    const room =
      deltaY < 0
        ? target.scrollTop > 0
        : !live && target.scrollTop < target.scrollHeight - target.clientHeight - 1;
    if (room) {
      return true;
    }
  }
  return false;
}

/** Whether a key press belongs to a control, a field or the terminal rather than the scene. */
function keyBelongsElsewhere(event: KeyboardEvent): boolean {
  const target = event.target;
  if (
    event.defaultPrevented ||
    event.metaKey ||
    event.ctrlKey ||
    event.altKey ||
    !(target && isElement(target))
  ) {
    return true;
  }
  return Boolean(
    target.closest(
      "input, textarea, select, [contenteditable], [role='dialog'], [role='listbox'], .nk-vt",
    ) ??
    (event.key === " " && target.closest("button, a")),
  );
}

/** The step a key asks for: one state, or to the first or the last. */
function keyStep(key: string, shift: boolean): number | "first" | "last" | null {
  switch (key) {
    case "ArrowDown":
    case "PageDown":
      return 1;
    case "ArrowUp":
    case "PageUp":
      return -1;
    case " ":
      return shift ? -1 : 1;
    case "Home":
      return "first";
    case "End":
      return "last";
    default:
      return null;
  }
}

/** The window edge's offset of each page, and the views that follow it. */
interface CutWatch {
  cut: number;
  readonly listeners: Set<(cut: number) => void>;
}

const cutWatches = new WeakMap<HTMLElement, CutWatch>();

function cutWatch(page: HTMLElement): CutWatch {
  const known = cutWatches.get(page);
  if (known) {
    return known;
  }
  const fresh: CutWatch = { cut: 0, listeners: new Set() };
  cutWatches.set(page, fresh);
  return fresh;
}

/**
 * Calls `listener` with the height of the band the window edge hides at the top of each view.
 *
 * It calls once at once, then on every change, until the returned function stops it.
 * A terminal passes the band to `GhosttyViewport.setTopInset`, so its first row starts under the edge.
 */
export function watchSceneCut(page: HTMLElement, listener: (cut: number) => void): () => void {
  const watch = cutWatch(page);
  watch.listeners.add(listener);
  listener(watch.cut);
  return () => {
    watch.listeners.delete(listener);
  };
}

function publishCut(page: HTMLElement, cut: number): void {
  const watch = cutWatch(page);
  if (watch.cut === cut) {
    return;
  }
  watch.cut = cut;
  for (const listener of watch.listeners) {
    listener(cut);
  }
}

/** The scene's springs: the window edge, the title, the lede, the cover and the install line. */
interface Motion {
  readonly cut: Spring;
  readonly title: Spring;
  readonly lede: Spring;
  readonly cover: Spring;
  readonly row: Spring;
  readonly rowY: Spring;
}

/** A target that waits for its delay, so the parts of the heading move one after another. */
interface Cue {
  readonly at: number;
  readonly run: () => void;
}

/**
 * The delay in milliseconds before each part moves, going down and going up.
 *
 * Going down, the lede and the install line leave first, the title shrinks, then the window rises.
 * Going up, the window drops first and the heading comes back behind it.
 */
const CUES = {
  down: { lede: 0, row: 0, title: 40, cut: 90, cover: 40 },
  up: { cut: 0, cover: 0, title: 60, row: 90, lede: 180 },
} as const;

/**
 * The stream scene: a frame that fills the screen and moves between three key frames.
 *
 * - The page does not scroll.
 *   A wheel gesture, a swipe or the arrow and page keys move the scene one state.
 * - Springs move each part of the heading and the window's top edge, each in turn.
 *   The install line fades out, moves while hidden and rises into its new place.
 * - The window and its bars stay in view in every state.
 *   The window's layout is its full height, so the terminal never resizes.
 * - Over the terminal, the wheel scrolls its history whenever it has history that way.
 */
export const MountStreamScene = Mount.make("MountStreamScene", { args: {} }, (page: HTMLElement) =>
  Effect.acquireRelease(
    Effect.sync(() => {
      const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
      const motion: Motion = {
        cut: spring(0, 0.72, 0.04, 0.2),
        title: spring(1, 0.6, 0.14, 0.001),
        lede: spring(1, 0.34, 0, 0.005),
        cover: spring(0, 0.5, 0, 0.005),
        row: spring(1, 0.36, 0, 0.005),
        rowY: spring(0, 0.5, 0.18, 0.1),
      };
      let fold: Fold | null = null;
      let state: SceneState = "open";
      let rowSlot: "home" | "compact" = "home";
      let cues: Array<Cue> = [];
      let ticking = false;
      let disposed = false;
      let cancelTick: (() => void) | null = null;
      let last = 0;

      const scene = () => page.querySelector<HTMLElement>(".scene");
      const slotOf = (at: SceneState) => (at === "open" ? "home" : "compact");
      const slotY = (slot: "home" | "compact") => (slot === "home" || !fold ? 0 : fold.rowY);

      const paint = () => {
        const host = scene();
        if (!host || !fold) {
          return;
        }
        const compact = rowSlot === "compact";
        const presence = Math.min(1, Math.max(0, motion.row.value));
        const style = host.style;
        const cut = Math.round(Math.max(0, motion.cut.value) * devicePixelRatio) / devicePixelRatio;
        style.setProperty("--cut", `${cut}px`);
        publishCut(page, cut);
        style.setProperty("--title-scale", motion.title.value.toFixed(4));
        style.setProperty("--lede-o", Math.min(1, Math.max(0, motion.lede.value)).toFixed(3));
        style.setProperty("--lede-y", `${(-LEDE_RISE_PX * (1 - motion.lede.value)).toFixed(2)}px`);
        style.setProperty("--row-o", presence.toFixed(3));
        style.setProperty("--row-x", `${compact ? fold.rowX : 0}px`);
        style.setProperty("--row-y", `${motion.rowY.value.toFixed(2)}px`);
        style.setProperty(
          "--row-scale",
          ((compact ? COMPACT_ROW_SCALE : 1) * (0.97 + 0.03 * presence)).toFixed(4),
        );
        style.setProperty(
          "--hero-o",
          (1 - Math.min(1, Math.max(0, motion.cover.value))).toFixed(3),
        );
        style.setProperty("--hero-y", `${(-COVER_RISE_PX * motion.cover.value).toFixed(2)}px`);
        host.dataset["state"] = state;
        host.querySelector(".hero")?.toggleAttribute("data-faded", motion.cover.target > 0.5);
      };

      const hopRow = () => {
        const want = slotOf(state);
        if (want === rowSlot) {
          motion.row.period = 0.36;
          motion.row.target = 1;
          motion.rowY.target = slotY(rowSlot);
          return;
        }
        motion.row.period = 0.2;
        motion.row.target = 0;
      };

      const step = (dt: number, now: number) => {
        const due = cues.filter((cue) => cue.at <= now);
        cues = cues.filter((cue) => cue.at > now);
        for (const cue of due) {
          cue.run();
        }
        if (motion.row.target === 0 && motion.row.value < ROW_HIDDEN && rowSlot !== slotOf(state)) {
          rowSlot = slotOf(state);
          jump(motion.rowY, slotY(rowSlot) + (still ? 0 : ROW_ENTER_PX));
          motion.rowY.target = slotY(rowSlot);
          motion.row.period = 0.36;
          motion.row.target = 1;
        }
        let moving = cues.length > 0;
        for (const part of [
          motion.cut,
          motion.title,
          motion.lede,
          motion.cover,
          motion.row,
          motion.rowY,
        ]) {
          moving = advance(part, dt) || moving;
        }
        return moving;
      };

      const tick = (now: number) => {
        if (disposed) {
          ticking = false;
          return;
        }
        const dt = Math.min(0.05, Math.max(0, (now - last) / 1000));
        last = now;
        const moving = step(dt, now);
        paint();
        if (moving) {
          cancelTick = requestFrame("stream", tick);
        } else {
          ticking = false;
          cancelTick = null;
        }
      };

      const wake = () => {
        if (!ticking && !disposed) {
          ticking = true;
          last = performance.now();
          cancelTick = requestFrame("stream", tick);
        }
      };

      const targets = (at: SceneState) => {
        if (!fold) {
          return null;
        }
        return {
          cut: at === "open" ? fold.open : at === "compact" ? fold.compact : 0,
          title: at === "open" ? 1 : fold.titleScale,
          lede: at === "open" ? 1 : 0,
          cover: at === "full" ? 1 : 0,
        };
      };

      const go = (next: SceneState) => {
        const goal = targets(next);
        if (!fold || !goal || next === state) {
          return;
        }
        const down = STATES.indexOf(next) > STATES.indexOf(state);
        document.documentElement.classList.add("scene-moved");
        state = next;
        const delay = down ? CUES.down : CUES.up;
        const now = performance.now();
        const at = (ms: number) => now + (still ? 0 : ms);
        cues = [
          { at: at(delay.cut), run: () => (motion.cut.target = goal.cut) },
          { at: at(delay.title), run: () => (motion.title.target = goal.title) },
          { at: at(delay.lede), run: () => (motion.lede.target = goal.lede) },
          { at: at(delay.cover), run: () => (motion.cover.target = goal.cover) },
          { at: at(delay.row), run: hopRow },
        ];
        wake();
      };

      const move = (by: number | "first" | "last") => {
        const states = fold?.states ?? STATES;
        const index = Math.max(0, states.indexOf(state));
        const next =
          by === "first"
            ? 0
            : by === "last"
              ? states.length - 1
              : Math.min(states.length - 1, Math.max(0, index + by));
        const target = states[next];
        if (target) {
          go(target);
        }
      };

      const settle = () => {
        if (disposed) {
          return;
        }
        fold = measure(page);
        if (!fold) {
          return;
        }
        if (!fold.states.includes(state)) {
          state = fold.states[0] ?? "compact";
        }
        const goal = targets(state);
        if (!goal) {
          return;
        }
        cues = [];
        jump(motion.cut, goal.cut);
        jump(motion.title, goal.title);
        jump(motion.lede, goal.lede);
        jump(motion.cover, goal.cover);
        rowSlot = slotOf(state);
        jump(motion.row, 1);
        jump(motion.rowY, slotY(rowSlot));
        paint();
      };

      let travel = 0;
      let lastWheel = Number.NEGATIVE_INFINITY;
      let lastSize = 0;
      let stepped = false;
      let steppedAt = 0;
      let lastSign = 0;
      let sizes: Array<number> = [];
      const coasting = () => {
        if (sizes.length < 2 * MOMENTUM_WINDOW) {
          return false;
        }
        const mean = (from: number) =>
          sizes.slice(from, from + MOMENTUM_WINDOW).reduce((sum, size) => sum + size, 0) /
          MOMENTUM_WINDOW;
        return mean(MOMENTUM_WINDOW) < mean(0) * MOMENTUM_DECAY;
      };
      const onWheel = (event: WheelEvent) => {
        if (
          page.dataset["tab"] !== "stream" ||
          event.ctrlKey ||
          Math.abs(event.deltaX) > Math.abs(event.deltaY)
        ) {
          return;
        }
        const scale = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? page.clientHeight : 1;
        const deltaY = event.deltaY * scale;
        if (nestedTakes(event, page, deltaY)) {
          return;
        }
        event.preventDefault();
        const now = event.timeStamp;
        const gap = now - lastWheel;
        const size = Math.abs(deltaY);
        lastWheel = now;
        const rising = now - steppedAt > GESTURE_MIN_LOCK_MS && size > lastSize + GESTURE_RISE_PX;
        lastSize = size;
        const sign = Math.sign(deltaY);
        if (gap > GESTURE_GAP_MS || (stepped && rising) || (lastSign !== 0 && sign !== lastSign)) {
          stepped = false;
          travel = 0;
          sizes = [];
        }
        lastSign = sign;
        sizes.push(size);
        if (sizes.length > 2 * MOMENTUM_WINDOW) {
          sizes.shift();
        }
        if (!stepped) {
          travel += deltaY;
        } else if (coasting()) {
          travel = 0;
        } else {
          travel += deltaY;
        }
        const need = stepped ? DETENT_PX : STEP_PX;
        const ready = !stepped || now - steppedAt >= DETENT_MS;
        if (ready && Math.abs(travel) >= need) {
          move(Math.sign(travel));
          stepped = true;
          steppedAt = now;
          travel = 0;
        }
      };

      const onKey = (event: KeyboardEvent) => {
        if (page.dataset["tab"] !== "stream" || keyBelongsElsewhere(event)) {
          return;
        }
        const by = keyStep(event.key, event.shiftKey);
        if (by !== null) {
          event.preventDefault();
          move(by);
        }
      };

      let touchY: number | null = null;
      const onTouchStart = (event: TouchEvent) => {
        const touch = event.touches[0];
        touchY =
          event.touches.length === 1 && touch && !nestedTakes(event, page, 0)
            ? touch.clientY
            : null;
      };
      const onTouchEnd = (event: TouchEvent) => {
        const touch = event.changedTouches[0];
        if (touchY === null || !touch || page.dataset["tab"] !== "stream") {
          return;
        }
        const swipe = touchY - touch.clientY;
        touchY = null;
        if (Math.abs(swipe) >= SWIPE_PX) {
          move(Math.sign(swipe));
        }
      };

      const watch = new ResizeObserver(settle);
      const observeParts = () => {
        for (const part of page.querySelectorAll(".scene .hero, .scene .win > .view")) {
          watch.observe(part);
        }
      };
      watch.observe(page);
      observeParts();
      const views = new MutationObserver((records) => {
        if (records.some((r) => [...r.addedNodes, ...r.removedNodes].some(isScenePart))) {
          observeParts();
          settle();
        }
      });
      const stage = page.querySelector(".stage");
      if (stage) {
        views.observe(stage, { childList: true, subtree: true });
      }
      page.addEventListener("wheel", onWheel, { passive: false });
      page.addEventListener("touchstart", onTouchStart, { passive: true });
      page.addEventListener("touchend", onTouchEnd, { passive: true });
      globalThis.addEventListener("keydown", onKey);
      settle();
      return () => {
        disposed = true;
        cancelTick?.();
        watch.disconnect();
        views.disconnect();
        page.removeEventListener("wheel", onWheel);
        page.removeEventListener("touchstart", onTouchStart);
        page.removeEventListener("touchend", onTouchEnd);
        globalThis.removeEventListener("keydown", onKey);
      };
    }),
    (cleanup) => Effect.sync(cleanup),
  ).pipe(Effect.andThen(Effect.never), Effect.as(Component.noop)),
);
