import type { Chapter, Cloth, Reading } from "@/engine/protocol";
import { HOSES } from "@/engine/sparks";
import type { Hose } from "@/engine/sparks";
import type { Stream } from "@/engine/stream";
import { store } from "@/state";
import { drawWave } from "@/ui/cloth";
import { $, count, h, write } from "@/ui/dom";
import { menu } from "@/ui/menu";

const isHose = (value: string): value is Hose => value in HOSES;

const isElement = (target: EventTarget | null): target is Element =>
  target !== null && "nodeType" in target && target.nodeType === Node.ELEMENT_NODE;

export const SPEEDS: ReadonlyArray<readonly [number, string]> = [
  [60, "Reading"],
  [150, "Chat"],
  [400, "Fast"],
  [2000, "Firehose"],
  [10_000, "Flood"],
];
export const FILES: Readonly<Record<string, readonly [string, string]>> = {
  all: ["All five files", ""],
  "polyglot-md": ["polyglot.md", "Six languages"],
  "rust-deep": ["rust-deep.rs", "Generics"],
  "agent-hono-workers": ["hono-cloudflare-workers.md", "Guide"],
  "recolor-stress": ["recolor-stress.rs", "Raw strings"],
  "agent-uv-docker": ["uv-docker.md", "Longest"],
};
const seconds = (ms: number) => (ms / 1000).toFixed(1);

export function streamTab(stream: Stream): void {
  const play = $("#play");
  const timeline = $("#timeline");
  const cloth = $(".cloth", timeline);
  const canvases = [...cloth.querySelectorAll("canvas")];
  const bubble = $("output", timeline);
  const time = $("#time");
  const meter = $("#meter");
  const follow = $("#follow");
  const now = $("#now");
  const speed = $("#pick-speed");
  let woven: Cloth | null = null;
  let chapters: ReadonlyArray<Chapter> = [];
  let playing = false;
  let dragging = false;
  let resume = false;
  let leftAt = 0;
  let shownChapter = "";

  menu($("#pick-file"), {
    label: "Document",
    value: () => store.now.scenario,
    pick: (scenario) => store.set({ scenario }),
    groups: () => [
      {
        choices: [
          {
            value: "all",
            label: FILES["all"]?.[0] ?? "All five files",
            hint: "One after another",
          },
        ],
      },
      {
        choices: Object.entries(FILES)
          .slice(1)
          .map(([value, [label, hint]]) => ({ value, label, hint })),
      },
    ],
    width: 350,
  });

  menu(speed, {
    label: "Speed",
    value: () => [String(store.now.tps), stream.sparks.hose],
    pick: (value) => {
      if (isHose(value)) {
        stream.sparks.hose = value;
      } else {
        store.set({ tps: Number(value) });
      }
    },
    groups: () => [
      {
        choices: SPEEDS.map(([value, name]) => ({
          value: String(value),
          label: `${count(value)} tok/s`,
          hint: name,
        })),
      },
      {
        label: "Sparks from 150 tok/s",
        choices: [
          { value: "sweep", label: "Sweep and jump" },
          { value: "spot", label: "Hold and jump" },
        ],
      },
    ],
    stay: true,
    foot: (close) => {
      const input = h("input", {
        type: "number",
        min: 1,
        max: 100_000,
        step: 1,
        inputmode: "numeric",
        placeholder: "Your own",
        "aria-label": "Your own speed, in tokens per second",
        value: SPEEDS.some(([v]) => v === store.now.tps) ? null : store.now.tps,
      });
      const form = h(
        "form",
        { class: "own", "data-own-keys": "" },
        input,
        h("span", {}, "tok/s"),
        h("button", { type: "submit" }, "Set"),
      );
      form.addEventListener("submit", (event) => {
        event.preventDefault();
        const tps = Math.round(Number(input.value));
        if (!(tps >= 1)) {
          input.focus();
          return;
        }
        store.set({ tps: Math.min(100_000, tps) });
        close();
      });
      return form;
    },
    width: 248,
  });

  const setPlaying = (on: boolean) => {
    if (on) {
      stream.play();
    } else {
      stream.pause();
    }
  };
  play.addEventListener("click", () => setPlaying(!stream.running));
  $("#restart").addEventListener("click", () => stream.restart());
  follow.addEventListener("click", () => stream.follow());

  const at = (event: PointerEvent) => {
    const box = cloth.getBoundingClientRect();
    return Math.min(1, Math.max(0, (event.clientX - box.left) / box.width));
  };
  const point = (share: number) => {
    timeline.style.setProperty("--at", String(share));
    const total = stream.reading?.totalMs ?? 0;
    const chapter =
      chapters.length > 1 ? `${chapters.findLast((c) => c.from <= share)?.file ?? ""} · ` : "";
    write(bubble, `${chapter}${seconds(share * total)} s`);
  };
  const seek = (share: number) => stream.seek(share * (stream.reading?.totalMs ?? 0));
  timeline.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) {
      return;
    }
    timeline.setPointerCapture(event.pointerId);
    dragging = true;
    resume = stream.running;
    timeline.dataset["held"] = "";
    stream.pause();
    point(at(event));
    seek(at(event));
  });
  timeline.addEventListener("pointermove", (event) => {
    point(at(event));
    if (dragging) {
      seek(at(event));
    }
  });
  const drop = () => {
    if (!dragging) {
      return;
    }
    dragging = false;
    delete timeline.dataset["held"];
    if (resume) {
      stream.resume();
    }
  };
  timeline.addEventListener("pointerup", drop);
  timeline.addEventListener("pointercancel", drop);
  timeline.addEventListener("keydown", (event) => {
    const { ms = 0, totalMs = 1 } = stream.reading ?? {};
    const step = Math.max(200, totalMs / 100);
    const to = {
      ArrowRight: ms + step,
      ArrowUp: ms + step,
      ArrowLeft: ms - step,
      ArrowDown: ms - step,
      PageUp: ms + step * 10,
      PageDown: ms - step * 10,
      Home: 0,
      End: totalMs,
    }[event.key];
    if (to === undefined) {
      return;
    }
    event.preventDefault();
    stream.seek(to);
  });

  window.addEventListener("keydown", (event) => {
    if (
      store.now.tab !== "stream" ||
      event.metaKey ||
      event.ctrlKey ||
      event.altKey ||
      event.defaultPrevented
    ) {
      return;
    }
    if (
      isElement(event.target) &&
      event.target.closest("input, textarea, button, a, [data-layer]") !== null
    ) {
      return;
    }
    if (event.key === " ") {
      event.preventDefault();
      setPlaying(!stream.running);
    } else if (event.key.toLowerCase() === "r") {
      stream.restart();
    }
  });

  const weave = () => {
    if (woven) {
      for (const canvas of canvases) {
        drawWave(canvas, woven);
      }
    }
  };
  new ResizeObserver(weave).observe(cloth);
  stream.onDocument((document) => {
    woven = document.cloth;
    chapters = document.chapters;
    weave();
    for (const old of timeline.querySelectorAll(".tick")) {
      old.remove();
    }
    for (const chapter of chapters.slice(1)) {
      cloth.append(h("i", { class: "tick", style: `left:${chapter.from * 100}%` }));
    }
  });

  let meteredAt = 0;
  stream.onFrame((r: Reading) => {
    const share = r.ms / r.totalMs;
    timeline.style.setProperty("--played", share.toFixed(5));
    const running = r.playing && !r.done;
    if (running !== playing || play.dataset["set"] === undefined || play.dataset["set"] === "") {
      playing = running;
      play.dataset["set"] = "";
      play.toggleAttribute("data-on", running || (dragging && resume));
      play.setAttribute("aria-label", running ? "Pause" : "Play");
      play.title = running ? "Pause (Space)" : "Play (Space)";
      document.documentElement.toggleAttribute("data-running", running);
    }
    write(time, `${seconds(r.ms)} / ${seconds(r.totalMs)} s`);
    const chapter = chapters[r.chapter]?.file ?? "";
    if (chapter !== shownChapter) {
      shownChapter = chapter;
      write(now, chapters.length > 1 ? chapter : "");
      show();
    }

    const away = !r.following;
    if (away && !follow.hasAttribute("data-on")) {
      leftAt = r.line;
    }
    follow.toggleAttribute("data-on", away);
    follow.tabIndex = away ? 0 : -1;
    if (away && follow.lastElementChild) {
      const fresh = r.line - leftAt;
      write(
        follow.lastElementChild,
        fresh > 0 ? `${count(fresh)} new ${fresh === 1 ? "line" : "lines"}` : "Back to the end",
      );
    }

    const clock = performance.now();
    if (clock - meteredAt > 500 && running) {
      meteredAt = clock;
      timeline.setAttribute("aria-valuemax", String(Math.round(r.totalMs / 1000)));
      timeline.setAttribute("aria-valuenow", String(Math.round(r.ms / 1000)));
      timeline.setAttribute("aria-valuetext", `${seconds(r.ms)} of ${seconds(r.totalMs)} seconds`);
      if (!meter.firstChild) {
        meter.append(
          h("span", {
            title:
              "Time nishiki took to highlight all of this text, chunk by chunk, in your browser",
          }),
          h("span", { title: "Frames painted over the last second" }),
        );
      }
      if (meter.firstElementChild && meter.lastElementChild) {
        const kib = (r.totalBytes / 1024).toFixed(1);
        write(
          meter.firstElementChild,
          `${kib} KB highlighted in ${r.passMs < 10 ? r.passMs.toFixed(1) : Math.round(r.passMs)} ms`,
        );
        write(meter.lastElementChild, `${r.fps} fps`);
      }
    }
  });

  const show = () => {
    const { scenario, tps } = store.now;
    // A phone's title bar has room for one name, so it shows the file being written.
    const hand = document.documentElement.dataset["mode"] === "hand";
    write(
      $(".label", $("#pick-file")),
      (hand && shownChapter) || (FILES[scenario]?.[0] ?? scenario),
    );
    write($(".label", speed), `${count(tps)} tok/s`);
    speed.setAttribute("aria-label", `Speed: ${count(tps)} tokens per second`);
  };
  store.on(show);
  addEventListener("arranged", show);
  show();
}
