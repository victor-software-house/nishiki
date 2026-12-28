import type { Nishiki } from "@/engine/wasm";
import type { Shell } from "@/linux/boot";
import { torchOf } from "@/stage/scenery";
import { store } from "@/state";
import type { GhosttyViewport } from "@/terminal/ghostty-viewport";
import { $, h, write } from "@/ui/dom";

/** WebAssembly's stack switching, which the browser Linux needs. */
const able = () =>
  new URLSearchParams(location.search).get("sandbox") !== "unsupported" &&
  "Suspending" in WebAssembly;

/** Without any progress for this long, the start has failed. */
const STALL_MS = 20_000;

const TRY = [
  "nishiki demo.rs",
  "nishiki --themes",
  "cat query.sql | nishiki --detect",
  "ls -la",
] as const;

const caret = () => h("i", { class: "caret", "aria-hidden": "true" });

const palette = () => {
  const { bg = "#0d1117", fg = "#e6edf3", scheme = "dark", swatches } = store.theme ?? {};
  return {
    bg,
    fg,
    scheme,
    ...(swatches ? { swatches } : null),
  };
};

const accent = () => (store.theme ? torchOf(store.theme) : "#e3b341");

/** Browser Linux sandbox and opt-in gate; nothing downloads before activation. */
export function sandboxTab(
  engine: () => Promise<Nishiki>,
  spark: (x: number, y: number) => void,
): void {
  const door = $("#door");
  const note = $("#door-note");
  const host = $("#terminal");
  const keys = $<HTMLTextAreaElement>("#keys");
  const tries = $("#tries");
  const again = $("#reboot");
  let run: AbortController | null = null;
  let terminal: GhosttyViewport | null = null;
  let shell: Shell | null = null;

  const show = (...content: Array<HTMLElement>) => {
    door.replaceChildren(...content);
    door.animate(
      [
        { opacity: 0, transform: "translateY(6px)" },
        { opacity: 1, transform: "none" },
      ],
      { duration: 240, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)" },
    );
  };
  const state = (now: "door" | "shell") => {
    door.hidden = now === "shell";
    host.dataset["on"] = String(now === "shell");
    tries.hidden = again.hidden = now !== "shell";
    note.hidden = now === "shell";
  };

  const close = () => {
    run?.abort();
    run = null;
    shell?.stop();
    terminal?.dispose();
    shell = terminal = null;
    host.replaceChildren();
    state("door");
  };

  const idle = (focus = false) => {
    close();
    const boot = h(
      "button",
      { type: "button", class: "boot" },
      h("span", { class: "prompt", "aria-hidden": "true" }, "$"),
      h("span", {}, "boot linux"),
      caret(),
      h("kbd", { "aria-hidden": "true" }, "Enter"),
    );
    boot.addEventListener("click", () => void start());
    show(
      h("h2", {}, "A whole Linux, in this tab."),
      h(
        "p",
        {},
        "It boots on WebAssembly with nishiki installed, so you can highlight your own files in a real shell. Nothing leaves your machine.",
      ),
      boot,
    );
    write(note, "Downloads about 6 MB, only after you start it");
    if (focus) {
      boot.focus();
    }
  };

  const failed = (reason: unknown) => {
    close();
    // A file that is gone means the page is older than the site.
    const old = reason instanceof TypeError && /import|module|fetch/i.test(reason.message);
    const retry = h(
      "button",
      { type: "button", class: "plain" },
      old ? "Reload the page" : "Try again",
    );
    retry.addEventListener("click", () => {
      if (old) {
        location.reload();
      } else {
        void start();
      }
    });
    show(
      h("h2", {}, "Linux did not start."),
      h(
        "p",
        {},
        old
          ? "Its files did not arrive. The page may be older than the site, or the connection dropped."
          : reason instanceof Error
            ? reason.message
            : String(reason),
      ),
      retry,
    );
    write(note, "");
  };

  const start = async () => {
    close();
    const mine = (run = new AbortController());
    const steps = ["Fetching the kernel", "Unpacking it", "Starting the shell"];
    const bar = h("i");
    const progress = h(
      "div",
      {
        class: "progress",
        role: "progressbar",
        "aria-label": "Starting Linux",
        "aria-valuemin": 0,
        "aria-valuemax": 100,
      },
      bar,
    );
    const list = h("ol", { class: "steps" }, ...steps.map((s) => h("li", {}, s)));
    const stop = h("button", { type: "button", class: "plain" }, "Cancel");
    stop.addEventListener("click", () => idle(true));
    show(h("h2", {}, "Starting Linux", caret()), progress, list, stop);
    stop.focus({ preventScroll: true });
    write(note, "");
    let heard = performance.now();
    const watch = window.setInterval(() => {
      if (mine.signal.aborted || shell) {
        clearInterval(watch);
      } else if (performance.now() - heard > STALL_MS) {
        clearInterval(watch);
        failed(new Error("Nothing has happened for 20 seconds, so it was stopped."));
      }
    }, 1000);
    const at = (step: number, share: number) => {
      if (mine.signal.aborted) {
        return;
      }
      heard = performance.now();
      bar.style.transform = `scaleX(${share})`;
      progress.setAttribute("aria-valuenow", String(Math.round(share * 100)));
      [...list.children].forEach((li, i) => {
        li.setAttribute("data-state", i < step ? "done" : i === step ? "now" : "next");
      });
    };
    at(0, 0);
    try {
      const [nishiki, { boot }, { ensureGhosttyReady, GhosttyViewport }] = await Promise.all([
        engine(),
        import("@/linux/boot"),
        import("@/terminal/ghostty-viewport"),
      ]);
      await ensureGhosttyReady();
      if (mine.signal.aborted) {
        return;
      }
      const large = innerWidth >= 1200;
      const hand = document.documentElement.dataset["mode"] === "hand";
      const vp = (terminal = new GhosttyViewport(host, {
        scrollback: 5000,
        palette: palette(),
        interactive: true,
        cell: () =>
          hand
            ? { fontSize: 13, lineHeight: 21 / 13 }
            : large
              ? { fontSize: 15, lineHeight: 24 / 15 }
              : { fontSize: 14, lineHeight: 22 / 14 },
        onData: (data) => type(data),
        onResize: () => host.dispatchEvent(new Event("resized")),
      }));
      vp.setCursorColour(accent());
      const opened = await boot({
        nishiki,
        terminal: vp,
        theme: () => store.now.theme,
        signal: mine.signal,
        progress: (p) =>
          at(
            p.step === "download" ? 0 : p.step === "unpack" ? 1 : 2,
            p.step === "download" ? p.share * 0.8 : p.step === "unpack" ? 0.86 : 0.94,
          ),
        ended: () => idle(true),
      });
      if (mine.signal.aborted) {
        opened.stop();
        return;
      }
      shell = opened;
      state("shell");
      vp.refit();
      if (!hand) {
        vp.focus();
      }
    } catch (error) {
      if (!mine.signal.aborted) {
        failed(error);
      }
    }
  };

  store.on((now, before) => {
    if (now.theme === before.theme || !terminal) {
      return;
    }
    terminal.setPalette(palette());
    terminal.setCursorColour(accent());
  });

  /** Every key strikes the terminal's caret, as it does in the Playground. */
  const type = (data: string) => {
    shell?.write(data);
    const c = terminal?.caret();
    if (!c) {
      return;
    }
    const box = host.getBoundingClientRect();
    spark(box.left + c.x, box.top + c.y + c.cellH / 2);
  };

  // Shift Tab leaves the terminal, which keeps Tab for itself.
  host.addEventListener(
    "keydown",
    (event) => {
      if (event.key === "Tab" && event.shiftKey) {
        event.stopPropagation();
      }
    },
    { capture: true },
  );

  // A phone's keyboard needs a field to write into.
  host.addEventListener("click", () => {
    if (matchMedia("(pointer: coarse)").matches) {
      keys.focus({ preventScroll: true });
    }
  });
  keys.addEventListener("input", () => {
    if (keys.value) {
      type(keys.value.replaceAll("\n", "\r"));
    }
    keys.value = "";
  });
  keys.addEventListener("keydown", (event) => {
    const data = event.key === "Enter" ? "\r" : event.key === "Backspace" ? "\u007f" : null;
    if (data) {
      event.preventDefault();
      type(data);
    }
  });

  let typing = 0;
  for (const line of TRY) {
    const button = h("button", { type: "button" }, line);
    button.addEventListener("click", () => {
      clearInterval(typing);
      const left = [...line.split(""), "\r"];
      typing = window.setInterval(() => {
        const next = left.shift();
        if (next !== undefined && next !== "" && shell) {
          type(next);
        } else {
          clearInterval(typing);
        }
      }, 22);
      if (matchMedia("(pointer: fine)").matches) {
        terminal?.focus();
      }
    });
    tries.append(button);
  }
  again.addEventListener("click", () => void start());

  if (able()) {
    idle();
    return;
  }
  state("door");
  show(
    h("h2", {}, "This browser can't run it yet."),
    h(
      "p",
      {},
      "The Linux here needs a recent WebAssembly feature. It works in Chrome and Edge 137, Firefox 153, Safari 27, and later.",
    ),
    h("p", { class: "small" }, "The stream and the playground work here as they are."),
  );
  write(note, "Needs WebAssembly stack switching");
}
