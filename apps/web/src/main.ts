import { commands } from "@/commands";
import "@/styles/base.css";
import "@/styles/stage.css";
import "@/styles/window.css";
import "@/styles/tabs.css";
import "@/styles/menu.css";
import "@/styles/hand.css";
import { costs } from "@/engine/loop";
import type { Metrics } from "@/engine/protocol";
import { Stream } from "@/engine/stream";
import type { Nishiki } from "@/engine/wasm";
import { listen } from "@/hand";
import { MATERIALS, MELODIES, SCORES, sound } from "@/sound/audio";
import { dress, picture, Scenery, SCENES, torchOf } from "@/stage/scenery";
import { isTab, store } from "@/state";
import type { Tab } from "@/state";
import { playgroundTab } from "@/tabs/playground";
import { sandboxTab } from "@/tabs/sandbox";
import { streamTab } from "@/tabs/stream";
import { $, calm, h, write } from "@/ui/dom";
import { closeMenus, menu } from "@/ui/menu";

const root = document.documentElement;
const px = (name: string) => Number.parseFloat(getComputedStyle(root).getPropertyValue(name)) || 0;
const isElement = (target: EventTarget | null): target is Element =>
  target !== null && "nodeType" in target && target.nodeType === Node.ELEMENT_NODE;
const glow = (el: HTMLElement) => $("i", el);
const wait = (ms: number) =>
  new Promise<void>((resolve) => {
    setTimeout(resolve, ms);
  });
const desk = matchMedia(
  "(min-width: 980px) and (min-height: 560px), (min-width: 700px) and (min-height: 640px)",
);
const flat = matchMedia("(orientation: landscape)");
const pane = $(".pane");
const scroller = $("#scroller");
const hero = $(".hero");
const tabs = $(".tabs");

const top = $(".top");
const slot = $(".slot");
const out = $(".out");
const themeButton = $("#pick-theme");
const pickers = [$("#pick-language"), $("#wrap")] as const;

/** Puts each part where the hand that uses the page can reach it, before anything is measured. */
function arrange(): void {
  const mode = desk.matches ? "desk" : "hand";
  const lies = !desk.matches && flat.matches;
  if (root.dataset["mode"] === mode && root.dataset["flat"] === String(lies)) {
    return;
  }
  root.dataset["mode"] = mode;
  root.dataset["flat"] = String(lies);
  if (desk.matches) {
    $("main").prepend(hero);
    $(".mark").after(tabs);
    top.append(out);
    $(".strip").prepend(slot);
    $("[data-for=playground]", slot).append(pickers[0]);
    $(".one").prepend(pickers[1]);
    $(".strip").append(themeButton);
  } else {
    scroller.prepend(hero);
    if (lies) {
      $(".mark").after(tabs);
    } else {
      $(".foot").append(tabs);
    }
    $(".aside").append(out);
    top.append(slot);
    $("#tools").append(...pickers);
    tabs.append(themeButton);
  }
  dispatchEvent(new Event("arranged"));
}

function metrics(): Metrics {
  if (desk.matches) {
    if (innerWidth >= 2200 && innerHeight >= 1100) {
      return {
        fontSize: 19,
        lineHeight: 34,
        padX: 32,
        padTop: 16,
        padBottom: 12,
        gutter: 68,
        lead: 0,
        insetTop: 0,
        insetBottom: 0,
      };
    }
    if (innerWidth >= 1700) {
      return {
        fontSize: 17,
        lineHeight: 30,
        padX: 30,
        padTop: 14,
        padBottom: 10,
        gutter: 60,
        lead: 0,
        insetTop: 0,
        insetBottom: 0,
      };
    }
    const large = innerWidth >= 1200;
    return {
      fontSize: large ? 15 : 14,
      lineHeight: large ? 26 : 24,
      padX: large ? 26 : 20,
      padTop: 14,
      padBottom: 8,
      gutter: large ? 52 : 44,
      lead: 0,
      insetTop: 0,
      insetBottom: 0,
    };
  }
  const foot = $(".foot").getBoundingClientRect();
  return {
    fontSize: 13,
    lineHeight: 21,
    padX: Math.max(16, px("--side")),
    padTop: 20,
    padBottom: 6,
    gutter: 0,
    lead: hero.offsetHeight,
    insetTop: $(".top").offsetHeight,
    insetBottom: innerHeight - foot.top,
  };
}

arrange();
const stream = new Stream($("#body-stream"), scroller, $<HTMLCanvasElement>(".sky"), {
  scenario: store.now.scenario,
  theme: store.now.theme,
  tps: store.now.tps,
  loop: true,
  sparks: store.now.sparks && !calm.matches,
  accent: "#e3b341",
  metrics: metrics(),
});
const { sparks } = stream;
const scenery = new Scenery(sparks);
stream.onFrame((reading) => {
  sound.write(reading.playing && !reading.done, store.now.tps);
  raise(reading.scrollTop);
  scenery.wake();
});
let engine: Promise<Nishiki> | null = null;
const loadEngine = () => (engine ??= stream.ready.then(({ nishiki }) => nishiki));
const playground = playgroundTab(loadEngine, (x, y) => {
  if (!calm.matches) {
    stream.burst(x, y, 5, 10, Math.random() < 0.4);
  }
});
streamTab(stream);
sandboxTab(loadEngine, (x, y) => {
  if (!calm.matches && store.now.sparks) {
    stream.burst(x, y, 4, 10, Math.random() < 0.4);
  }
});

/* Theme and scene, in one menu: what colours the code, and where it is written. */
const FIRST = [
  "github-dark-default",
  "monokai",
  "tokyo-night",
  "catppuccin-mocha",
  "rose-pine",
  "vesper",
  "nord",
  "dracula",
  "one-dark-pro",
  "night-owl",
  "gruvbox-dark-medium",
];
const rank = (name: string) =>
  (FIRST.indexOf(name) + FIRST.length + 1) % (FIRST.length + 1) ||
  (FIRST[0] === name ? -1 : FIRST.length + 1);
menu(themeButton, {
  label: "Theme and scene",
  search: "Find a theme",
  value: () => store.now.theme,
  pick: (theme) => store.set({ theme }),
  groups: () => {
    const all = store.catalog?.themes ?? [];
    const choice = (t: (typeof all)[number]) => ({
      value: t.name,
      label: t.name,
      dots: t.swatches,
    });
    const night = {
      label: "Night",
      choices: all
        .filter((t) => t.scheme === "dark")
        .toSorted((a, b) => rank(a.name) - rank(b.name))
        .map(choice),
    };
    const day = {
      label: "Day",
      choices: all
        .filter((t) => t.scheme === "light")
        .toSorted(
          (a, b) =>
            Number(b.name === "github-light-default") - Number(a.name === "github-light-default"),
        )
        .map(choice),
    };
    return store.theme?.scheme === "light" ? [day, night] : [night, day];
  },
  head: () => {
    const strip = h("div", {
      class: "scenes",
      role: "group",
      "aria-label": "Scene",
      "data-own-keys": "",
    });
    const scheme = store.theme?.scheme ?? "dark";
    for (const { name, label, flip } of SCENES) {
      const button = h("button", {
        type: "button",
        "aria-pressed": String(name === store.now.scene),
        "aria-label": label,
        title: label,
        style: `background-image:url(${picture(name, scheme, "-thumb")})`,
        ...(flip ? { "data-flip": "" } : null),
      });
      button.addEventListener("click", () => {
        store.set({ scene: name });
        for (const other of strip.children) {
          other.setAttribute("aria-pressed", String(other === button));
        }
      });
      strip.append(button);
    }
    return strip;
  },
  width: 320,
});

function wear(): void {
  const theme = store.theme;
  if (!theme) {
    return;
  }
  dress(theme);
  $(".dots", themeButton).replaceChildren(
    ...theme.swatches.map((c) => h("i", { style: `background:${c}` })),
  );
  write($(".label", themeButton), theme.name);
  themeButton.setAttribute("aria-label", `Theme and scene: ${theme.name}`);
  void scenery.show(store.now.scene, theme, theme.scheme);
}

/* Tabs share one window. Leaving the stream gives it the whole view; coming back restores the scene. */
const buttons = [...tabs.querySelectorAll<HTMLButtonElement>("[role=tab]")];
const mark = $(".tab-mark");
function underline(): void {
  const chosen = buttons.find((b) => b.dataset["to"] === store.now.tab);
  if (!chosen) {
    return;
  }
  mark.style.transform = `translateX(${chosen.offsetLeft}px)`;
  mark.style.width = `${chosen.offsetWidth}px`;
}
let playingBefore = false;
function showTab(tab: Tab, before?: Tab): void {
  root.dataset["tab"] = tab;
  for (const button of buttons) {
    const on = button.dataset["to"] === tab;
    button.setAttribute("aria-selected", String(on));
    button.tabIndex = on ? 0 : -1;
  }
  for (const part of document.querySelectorAll<HTMLElement>("[data-for]")) {
    part.inert = part.dataset["for"] !== tab;
  }
  themeButton.inert = false;
  underline();
  if (tab === "playground") {
    playground.open();
  }
  if (before === "stream") {
    playingBefore = stream.reading?.playing === true;
    stream.pause();
  }
  if (tab === "stream" && before && playingBefore && stream.reading?.done !== true) {
    stream.play();
  }
  measure();
}
for (const button of buttons) {
  button.addEventListener("click", () => {
    const to = button.dataset["to"];
    if (isTab(to)) {
      store.set({ tab: to });
    }
  });
}
tabs.addEventListener("keydown", (event) => {
  const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
  if (step === undefined || !isElement(event.target) || !event.target.matches("[role=tab]")) {
    return;
  }
  const next =
    buttons[
      (buttons.findIndex((b) => b.dataset["to"] === store.now.tab) + step + buttons.length) %
        buttons.length
    ];
  if (!next) {
    return;
  }
  next.focus();
  const to = next.dataset["to"];
  if (isTab(to)) {
    store.set({ tab: to });
  }
});

menu($("#pick-sound"), {
  label: "Sound",
  value: () => [`sound:${sound.material}`, `tune:${sound.tune}`, `score:${sound.score}`],
  pick: (value) => {
    const [what, name] = value.split(":");
    if (what === "tune") {
      const found = MELODIES.find((m) => m.value === name);
      if (found) {
        sound.choose({ tune: found.value });
      }
    } else if (what === "score") {
      const found = SCORES.find((m) => m.value === name);
      if (found) {
        sound.choose({ score: found.value });
      }
    } else {
      const found = MATERIALS.find((m) => m.value === name);
      if (found) {
        sound.choose({ material: found.value });
      }
    }
  },
  groups: () => [
    { label: "Instrument", choices: MATERIALS.map((m) => ({ ...m, value: `sound:${m.value}` })) },
    { label: "Tune", choices: MELODIES.map((m) => ({ ...m, value: `tune:${m.value}` })) },
    { label: "While it writes", choices: SCORES.map((m) => ({ ...m, value: `score:${m.value}` })) },
  ],
  stay: true,
  width: 180,
});
const heard = () => {
  const button = $("#pick-sound");
  button.toggleAttribute("data-on", !sound.on);
  button.toggleAttribute("data-wait", sound.waiting);
  button.setAttribute("aria-label", sound.on ? "Sound" : "Sound is off");
  button.title = sound.waiting ? "Sound starts with your first click" : "Sound";
};
heard();
addEventListener("sound", heard);

/** What sparks can strike: the controls on the bar, and the rim of the glass. */
function measure(): void {
  const seen = pane.getBoundingClientRect();
  // On a phone the glass runs past the screen, so only its top edge shows, and only until the text has the whole page.
  const box = desk.matches
    ? seen
    : new DOMRect(
        seen.left - 40,
        seen.top - (seen.top < 1 ? 60 : 0),
        seen.width + 80,
        seen.height + 120,
      );
  scenery.fit(box, Number.parseFloat(getComputedStyle(pane).borderTopLeftRadius) || 0);
  sparks.pane = desk.matches ? box : null;
  const shown = desk.matches
    ? [
        ...document.querySelectorAll<HTMLElement>(
          ".foot [data-for]:not([inert]) :is(.icon, .pick, .cloth)",
        ),
      ].filter((el) => el.offsetWidth)
    : [];
  // The dock of a phone is one solid block.
  sparks.solids = desk.matches
    ? shown.map((el) => el.getBoundingClientRect())
    : [$(".foot").getBoundingClientRect()];
}

/** The canvas draws the glass, so it follows the pane while the pane slides to its place. */
function slide(): void {
  measure();
  scenery.wake();
  if (pane.getAnimations().length) {
    requestAnimationFrame(slide);
  }
}
pane.addEventListener("transitionrun", (event) => {
  if (event.target === pane && event.propertyName === "transform") {
    slide();
  }
});

const install = $("#install");
let copied = 0;
install.addEventListener("click", () => {
  void (async () => {
    await navigator.clipboard.writeText("cargo add nishiki").catch(() => undefined);
    install.dataset["on"] = "";
    sound.done();
    const at = $(".swap", install).getBoundingClientRect();
    stream.burst(at.left + at.width / 2, at.top + at.height / 2, 14, -90, false);
    write($(".sr", install), "Copied");
    clearTimeout(copied);
    copied = window.setTimeout(() => {
      delete install.dataset["on"];
      write($(".sr", install), "");
    }, 1600);
  })();
});

store.on((now, before) => {
  if (now.tab !== before.tab) {
    closeMenus();
    showTab(now.tab, before.tab);
  }
  if (now.theme !== before.theme || now.scene !== before.scene) {
    wear();
  }
  if (now.sparks !== before.sparks) {
    stream.set({ sparks: now.sparks && !calm.matches });
  }
  if (now.theme !== before.theme || now.scenario !== before.scenario || now.tps !== before.tps) {
    const theme = store.theme;
    stream.set({
      theme: now.theme,
      scenario: now.scenario,
      tps: now.tps,
      ...(theme ? { accent: torchOf(theme) } : null),
    });
  }
});

function refit(): void {
  arrange();
  lead = hero.offsetTop + hero.offsetHeight;
  risen = -1;
  stream.place();
  stream.set({ metrics: metrics() });
  underline();
  raise();
  measure();
  void scenery.show(store.now.scene, store.theme, store.theme?.scheme ?? guess());
}
let fitting = 0;
addEventListener("resize", () => {
  cancelAnimationFrame(fitting);
  fitting = requestAnimationFrame(refit);
});

/** On a phone the glass follows the first line up the screen, in the frame that moved it. */
let lead = 0;
let risen = -1;
function raise(scrolled = scroller.scrollTop): void {
  if (desk.matches) {
    return;
  }
  const rise = Math.max(0, lead - scrolled);
  if (rise === risen) {
    return;
  }
  risen = rise;
  pane.style.setProperty("--rise", `${rise.toFixed(1)}px`);
  pane.style.setProperty("--corner", `${Math.min(26, rise).toFixed(1)}px`);
  measure();
}

/** Heating the word: the torch crosses it once, when nishiki is ready, and then drops to the first line. */
async function strike(): Promise<void> {
  const [word, stop] = [...document.querySelectorAll<HTMLElement>(".struck")];
  if (!word || !stop) {
    return;
  }
  const visible = store.now.tab === "stream";
  if (calm.matches || !visible) {
    word.dataset["lit"] = "";
    stop.dataset["lit"] = "";
    return;
  }
  const box = word.getBoundingClientRect();
  const duration = 620;
  const start = performance.now() + 40;
  stream.strike({
    x: box.left,
    y: box.top,
    width: box.width,
    height: box.height,
    start,
    end: start + duration,
  });
  const sweep = [{ clipPath: "inset(-10% 100% -10% 0)" }, { clipPath: "inset(-10% -4% -10% 0)" }];
  const run = glow(word).animate(sweep, { duration, delay: 40, fill: "both" });
  setTimeout(() => {
    stop.dataset["lit"] = "";
  }, duration + 120);
  await run.finished;
  word.dataset["lit"] = "";
  run.cancel();
}

/** The hour of a theme, before nishiki is there to tell. */
const guess = () =>
  /light|latte|dawn|lotus|ochin|bright/.test(store.now.theme) ? "light" : "dark";

async function boot(): Promise<void> {
  measure();
  void scenery.show(store.now.scene, undefined, guess());
  await Promise.race([
    Promise.all(
      [
        '680 60px "Bricolage Grotesque"',
        '400 15px "Geist"',
        '400 14px "Fira Code"',
        '600 14px "Fira Code"',
      ]
        .map((f) => document.fonts.load(f))
        .concat(
          document.fonts.load('500 20px "Kin Serif"', "錦"),
          ...["", "italic "].map((style) =>
            document.fonts.load(`${style}400 14px "Fira Lines"`, "│"),
          ),
        ),
    ),
    wait(1500),
  ]);
  refit();
  showTab(store.now.tab);
  // The entrance plays once. Later layout changes apply immediately.
  root.dataset["ready"] = "in";
  setTimeout(() => {
    root.dataset["ready"] = "";
  }, 1600);
  const entered = wait(calm.matches ? 0 : 780);
  const { catalog } = await stream.ready;
  store.catalog = catalog;
  if (!store.theme) {
    store.set({ theme: "github-dark-default" });
  }
  wear();
  const theme = store.theme;
  if (theme) {
    stream.set({ accent: torchOf(theme) });
  }
  await Promise.all([stream.opened, entered]);
  measure();
  await strike();
  // On a phone the code pushes the heading off the screen, so it gets a moment to be read first.
  if (!desk.matches && !calm.matches) {
    await wait(1300);
  }
  if (store.now.tab === "stream") {
    stream.play();
  } else {
    playingBefore = true;
  }
  (window.requestIdleCallback ?? setTimeout)(() => void loadEngine());
}

boot().catch(() => {
  root.dataset["ready"] = "";
  $("#scroller").append(
    h(
      "p",
      { class: "failed", role: "alert" },
      "nishiki could not start in this browser. The docs and the source are linked above.",
    ),
  );
});
listen(stream);
commands(stream);
if (import.meta.env.DEV) {
  Object.assign(window, { costs, stream, store, scenery, sound });
}
