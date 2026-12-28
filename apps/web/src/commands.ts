import type { Stream } from "@/engine/stream";
import { MATERIALS, MELODIES, sound } from "@/sound/audio";
import { SCENES } from "@/stage/scenery";
import { isSceneName, isTab, store } from "@/state";
import { FILES, SPEEDS } from "@/tabs/stream";
import { $, count } from "@/ui/dom";
import { menu } from "@/ui/menu";
import type { Group } from "@/ui/menu";

/** Everything the page can do, by name. What takes a choice shows its choices once something is typed. */
export function commands(stream: Stream): void {
  const run: Readonly<Record<string, (value: string) => void>> = {
    go: (tab) => {
      if (isTab(tab)) {
        store.set({ tab });
      }
    },
    play: () => {
      store.set({ tab: "stream" });
      if (stream.reading?.playing === true && !stream.reading.done) {
        stream.pause();
      } else {
        stream.play();
      }
    },
    restart: () => {
      store.set({ tab: "stream" });
      stream.restart();
    },
    copy: () => $("#install").click(),
    wrap: () => {
      store.set({ tab: "playground" });
      $("#wrap").click();
    },
    sparks: () => store.set({ sparks: !store.now.sparks }),
    theme: (theme) => store.set({ theme }),
    scene: (scene) => {
      if (isSceneName(scene)) {
        store.set({ scene });
      }
    },
    file: (scenario) => store.set({ scenario, tab: "stream" }),
    speed: (tps) => store.set({ tps: Number(tps) }),
    sound: (material) => {
      const found = MATERIALS.find((m) => m.value === material);
      if (found) {
        sound.choose({ material: found.value });
      }
    },
    tune: (tune) => {
      const found = MELODIES.find((m) => m.value === tune);
      if (found) {
        sound.choose({ tune: found.value });
      }
    },
    open: (url) => {
      window.open(url, "_blank", "noopener");
    },
  };
  const { toggle } = menu($("#find"), {
    label: "Commands",
    search: "Type a command or a theme",
    middle: true,
    value: () => "",
    pick: (value) => {
      const [name = "", ...rest] = value.split(":");
      run[name]?.(rest.join(":"));
    },
    groups: (query) => {
      const running = stream.reading?.playing === true && !stream.reading.done;
      const base: Array<Group> = [
        {
          label: "Go to",
          choices: [
            { value: "go:stream", label: "Stream" },
            { value: "go:playground", label: "Playground" },
            { value: "go:sandbox", label: "Sandbox" },
          ].filter((c) => c.value !== `go:${store.now.tab}`),
        },
        {
          label: "Actions",
          choices: [
            {
              value: "play",
              label: running ? "Pause the stream" : "Play the stream",
              hint: "Space",
            },
            { value: "restart", label: "Start over", hint: "R" },
            { value: "copy", label: "Copy the install command" },
            { value: "wrap", label: "Wrap long lines" },
            { value: "sparks", label: store.now.sparks ? "Turn sparks off" : "Turn sparks on" },
          ],
        },
        {
          label: "Links",
          choices: [
            { value: "open:https://docs.rs/nishiki", label: "Docs" },
            { value: "open:https://github.com/victor-software-house/nishiki", label: "GitHub" },
          ],
        },
      ];
      if (!query) {
        return base;
      }
      return [
        ...base,
        {
          label: "Theme",
          choices: (store.catalog?.themes ?? []).map((t) => ({
            value: `theme:${t.name}`,
            label: t.name,
            dots: t.swatches,
          })),
        },
        {
          label: "Scene",
          choices: SCENES.map((s) => ({ value: `scene:${s.name}`, label: s.label })),
        },
        {
          label: "Document",
          choices: Object.entries(FILES).map(([id, [label]]) => ({ value: `file:${id}`, label })),
        },
        {
          label: "Speed",
          choices: SPEEDS.map(([tps, name]) => ({
            value: `speed:${tps}`,
            label: `${count(tps)} tok/s`,
            hint: name,
          })),
        },
        {
          label: "Sound",
          choices: MATERIALS.map((m) => ({ value: `sound:${m.value}`, label: m.label })),
        },
        {
          label: "Tune",
          choices: MELODIES.map((m) => ({ value: `tune:${m.value}`, label: m.label })),
        },
      ];
    },
  });
  const mac = /Mac|iPhone|iPad/.test(navigator.platform);
  if (!mac) {
    $("#find kbd").textContent = "Ctrl K";
  }
  window.addEventListener("keydown", (event) => {
    if (
      event.defaultPrevented ||
      event.key.toLowerCase() !== "k" ||
      !(mac ? event.metaKey : event.ctrlKey) ||
      event.altKey ||
      event.shiftKey
    ) {
      return;
    }
    event.preventDefault();
    toggle();
  });
}
