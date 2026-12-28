import type { Stream } from "@/engine/stream";
import { sound } from "@/sound/audio";
import { store } from "@/state";
import { $, calm } from "@/ui/dom";

const CONTROL = "button, a, .row, [role=slider]";
const TOUCHES = ".pane, .strip, .foot, .body, .menu, .top, .hero h1, .lede";

const isElement = (target: EventTarget | null): target is Element =>
  target !== null && "nodeType" in target && target.nodeType === Node.ELEMENT_NODE;

const strikeAt = (stream: Stream, x: number, y: number, count: number, turn: number) => {
  stream.burst(x, y, count, turn);
  sound.strike(x, Math.min(1, 0.5 + count / 40));
};

const schemeOf = (name: string) => store.catalog?.themes.find((t) => t.name === name)?.scheme;

/** What the hand does to the page: every press is heard, and the ground gives sparks where it is struck. */
export function listen(stream: Stream): void {
  let held = false;
  document.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || !isElement(event.target)) {
      return;
    }
    const control = event.target.closest(CONTROL);
    if (control) {
      // The timeline plucks its own notes.
      if (control.matches(".timeline")) {
        return;
      }
      held = true;
      sound.press(event.clientX);
      return;
    }
    if (event.target.closest(TOUCHES) || calm.matches) {
      return;
    }
    let last = { x: event.clientX, y: event.clientY };
    strikeAt(stream, last.x, last.y, 22, -90);
    // Dragged along the stone, it leaves sparks behind the hand.
    const move = (next: PointerEvent) => {
      const [dx, dy] = [next.clientX - last.x, next.clientY - last.y];
      const far = Math.hypot(dx, dy);
      if (far < 14) {
        return;
      }
      last = { x: next.clientX, y: next.clientY };
      strikeAt(
        stream,
        last.x,
        last.y,
        Math.min(9, 2 + Math.round(far / 14)),
        (Math.atan2(-dy, -dx) * 180) / Math.PI,
      );
    };
    addEventListener("pointermove", move);
    const stop = () => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", stop);
      removeEventListener("pointercancel", stop);
    };
    addEventListener("pointerup", stop);
    addEventListener("pointercancel", stop);
  });
  document.addEventListener("pointermove", (event) => {
    if (event.pointerType === "touch" || calm.matches) {
      return;
    }
    const free = isElement(event.target) && !event.target.closest(`${CONTROL}, ${TOUCHES}`);
    stream.touch(free ? { x: event.clientX, y: event.clientY } : null);
  });
  document.documentElement.addEventListener("pointerleave", () => stream.touch(null));

  // The playhead grinds along the timeline.
  const timeline = $("#timeline");
  let ground = 0;
  let part = -1;
  const grind = (event: PointerEvent) => {
    const box = $(".cloth", timeline).getBoundingClientRect();
    if (event.clientX < box.left || event.clientX > box.right) {
      return;
    }
    const at = Math.floor(((event.clientX - box.left) / box.width) * 32);
    if (at !== part) {
      sound.pluck(at, event.clientX);
    }
    part = at;
    if (Math.abs(event.clientX - ground) < 9 || calm.matches) {
      return;
    }
    stream.burst(event.clientX, box.top - 1, 4, event.clientX < ground ? -35 : -145, false);
    ground = event.clientX;
  };
  timeline.addEventListener("pointerdown", (event) => {
    part = -1;
    if (event.button === 0) {
      grind(event);
    }
  });
  timeline.addEventListener("pointermove", (event) => {
    if (timeline.dataset["held"] !== undefined) {
      grind(event);
    }
  });

  for (const type of ["pointerup", "pointercancel"]) {
    addEventListener(type, () => {
      if (held) {
        held = false;
        sound.release();
      }
    });
  }

  document.addEventListener("keydown", (event) => {
    if (event.metaKey || event.ctrlKey || event.altKey || !isElement(event.target)) {
      return;
    }
    if (event.target.matches("textarea, input, .nk-vt-scroll")) {
      const key =
        event.key === " "
          ? "space"
          : event.key === "Enter"
            ? "enter"
            : event.key === "Backspace" || event.key === "Delete"
              ? "delete"
              : event.key.length === 1
                ? "printable"
                : null;
      if (key) {
        sound.key(key);
      }
    } else if ((event.key === "Enter" || event.key === " ") && event.target.closest(CONTROL)) {
      sound.press();
    }
  });

  // A new hour comes up under one soft note, and a finished document is told by another.
  store.on((now, before) => {
    if (now.theme === before.theme) {
      return;
    }
    if (schemeOf(now.theme) !== schemeOf(before.theme)) {
      sound.hour(schemeOf(now.theme) === "light");
    }
  });
  let done = false;
  stream.onFrame((r) => {
    if (r.done && !done && r.playing) {
      sound.done(0.5);
    }
    done = r.done;
  });
}
