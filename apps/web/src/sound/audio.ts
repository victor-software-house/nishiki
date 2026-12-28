import { beat, beatOf, hz, stepOf, TUNES } from "@/sound/score";
import type { TuneName } from "@/sound/score";
import { BAR, click, contact, knock, MALLET, ring, struck, swell, Synth } from "@/sound/synth";
import type { Layer } from "@/sound/synth";

export type Material = "mallet" | "glass" | "switch" | "off";
export type Score = "tune" | "quiet";
interface Choice<T> {
  readonly value: T;
  readonly label: string;
}
export const MATERIALS: ReadonlyArray<Choice<Material>> = [
  { value: "mallet", label: "Mallet" },
  { value: "glass", label: "Glass" },
  { value: "switch", label: "Switch" },
  { value: "off", label: "Off" },
];
export const MELODIES: ReadonlyArray<Choice<TuneName>> = [
  { value: "embers", label: "Embers" },
  { value: "morning", label: "Morning" },
  { value: "river", label: "River" },
];
export const SCORES: ReadonlyArray<Choice<Score>> = [
  { value: "tune", label: "Play the tune" },
  { value: "quiet", label: "Stay quiet" },
];

const KEY = "nishiki-sound-kept";
const HEARD = "nishiki-heard";
const [material, tune, score] = (localStorage.getItem(KEY) ?? "").split(" ");
/** A pause this long starts the tune again. */
const PAUSE_MS = 1500;
/** With nothing to play for this long, the sound device is let go. */
const IDLE_MS = 2500;
/** Seconds of the stream's tune that are planned ahead of the frame. */
const AHEAD_S = 0.15;
/** Browsers let sound begin only inside one of these. */
const GESTURES = ["pointerdown", "mousedown", "pointerup", "touchend", "click", "keydown"] as const;
const across = (x: number) => Math.max(-0.7, Math.min(0.7, (x / innerWidth) * 1.4 - 0.7));

/** Everything the page sounds like: presses walk through a tune, and the stream plays the same tune while it writes. */
class Sound {
  material: Material = MATERIALS.find((m) => m.value === material)?.value ?? "mallet";
  tune: TuneName = MELODIES.find((m) => m.value === tune)?.value ?? "embers";
  score: Score = SCORES.find((m) => m.value === score)?.value ?? "tune";
  private context: AudioContext | null = null;
  private synth: Synth | null = null;
  private started = false;
  private step = -1;
  private walked = 0;
  private writing = false;
  private count = 0;
  private due = 0;
  private idle = 0;

  constructor() {
    for (const type of GESTURES) {
      addEventListener(
        type,
        () => {
          if (navigator.userActivation?.hasBeenActive !== false) {
            this.wake();
          }
        },
        { capture: true, passive: true },
      );
    }
    document.addEventListener("visibilitychange", () => {
      if (document.hidden) {
        void this.context?.suspend();
      } else if (this.started) {
        this.wake();
      }
    });
    // After a reload some browsers let a page that was already heard go on by itself. Others wait for a gesture again.
    const heard = sessionStorage.getItem(HEARD);
    if (heard !== null && heard !== "") {
      this.wake();
    }
  }

  get on(): boolean {
    return this.material !== "off";
  }
  /** On, but the browser waits for a first click or key. */
  get waiting(): boolean {
    return this.on && !this.started;
  }

  private wake(): void {
    if (!this.on || this.context?.state === "running") {
      return;
    }
    if (!this.context) {
      const context = new AudioContext({ latencyHint: "interactive" });
      context.addEventListener("statechange", () => {
        if (context.state !== "running" || this.started) {
          return;
        }
        this.started = true;
        sessionStorage.setItem(HEARD, "yes");
        dispatchEvent(new Event("sound"));
      });
      this.context = context;
      this.synth = new Synth(context);
    }
    void this.context.resume().catch(() => undefined);
    this.rest();
  }
  /** Lets the device go once nothing has played for a while. */
  private rest(): void {
    clearTimeout(this.idle);
    this.idle = window.setTimeout(() => {
      if (!this.writing) {
        void this.context?.suspend();
      }
    }, IDLE_MS);
  }
  private play(...sound: Parameters<Synth["play"]>): void {
    if (!this.on || !this.synth) {
      return;
    }
    if (this.started) {
      this.wake();
    }
    this.synth.play(...sound);
    this.rest();
  }

  choose(next: {
    readonly material?: Material;
    readonly tune?: TuneName;
    readonly score?: Score;
  }): void {
    Object.assign(this, next);
    localStorage.setItem(KEY, `${this.material} ${this.tune} ${this.score}`);
    if (!this.on) {
      this.stop();
      void this.context?.suspend();
    } else {
      this.wake();
      this.step = -1;
      // Played alone, a choice is told apart. A stream that is writing plays it at once.
      if (next.score === undefined && !this.writing) {
        for (let i = 0; i < 8; i++) {
          this.note(i, 0.9, 0.12 + i * 0.15);
        }
      }
    }
    dispatchEvent(new Event("sound"));
  }

  /** A pitch struck on the chosen material. */
  private struck(halfTones: number): ReadonlyArray<Layer> {
    const pitch = hz(halfTones);
    return this.material === "glass"
      ? [contact(3200, 0.14), ...struck(pitch * 2, 0.6, 0.095, BAR)]
      : this.material === "switch"
        ? [...click(4000, 0.3), ...swell(pitch / 4, 1.1, 0.085, 0.05)]
        : [contact(1500, 0.2), ...struck(pitch, 0.7, 0.13, MALLET)];
  }
  private low(halfTones: number): ReadonlyArray<Layer> {
    return swell(hz(halfTones - 12), 1.5, this.material === "switch" ? 0.03 : 0.045);
  }

  /** One note of the tune. */
  private note(index: number, level = 1, after = 0, pan = 0): void {
    const { notes, low } = TUNES[this.tune];
    const at = index % notes.length;
    const pitch = notes[at];
    if (pitch !== undefined) {
      this.play(this.struck(pitch), { level, after, pan, room: 0.22, voice: "tune" });
    }
    if (at % 4 === 0) {
      const bass = low[at / 4];
      if (bass !== undefined) {
        this.play(this.low(bass), { level, after, room: 0.2, voice: "low" });
      }
    }
  }

  /** The stream, once a frame. It plays the tune in time while it writes, and stops with the writing. */
  write(running: boolean, tps: number): void {
    const { context, synth } = this;
    if (!running || !this.on || this.score === "quiet" || !this.started || !context || !synth) {
      this.stop();
      return;
    }
    if (context.state !== "running") {
      if (!this.writing) {
        this.wake();
      }
      return;
    }
    const now = context.currentTime;
    if (!this.writing) {
      this.writing = true;
      this.due = now + 0.05;
      this.count = Math.ceil(this.count / 32) * 32;
      synth.open(true);
    }
    // A page that was held up picks up the beat from here.
    if (this.due < now) {
      this.due = now;
    }
    for (; this.due < now + AHEAD_S; this.due += beatOf(tps), this.count++) {
      const { note, low, level } = beat(TUNES[this.tune], this.count);
      const after = this.due - now;
      if (note !== null) {
        synth.play(this.struck(note), {
          level: level * 0.36,
          after,
          pan: ((note % 5) - 2) * 0.14,
          voice: "score",
          score: true,
        });
      }
      if (low !== null) {
        synth.play(this.low(low), { level: 0.4, after, voice: "score low", score: true });
      }
    }
  }
  private stop(): void {
    if (!this.writing) {
      return;
    }
    this.writing = false;
    this.synth?.open(false);
    this.rest();
  }

  /** A control goes down: the next note of the tune. */
  press(x = innerWidth / 2): void {
    const now = performance.now();
    this.step = now - this.walked > PAUSE_MS ? 0 : this.step + 1;
    this.walked = now;
    this.note(this.step, 1, 0, across(x) * 0.5);
  }
  release(): void {
    this.play([ring(this.material === "mallet" ? 2400 : 4800, 0.07)], { room: 0.1 });
  }
  /** The light in a list moves to another row. */
  row(index: number): void {
    this.play(
      [
        contact(2200, 0.05),
        ...struck(hz(stepOf(index) + 12), 0.09, 0.032, this.material === "glass" ? BAR : MALLET),
      ],
      { room: 0.14 },
    );
  }
  /** The timeline acts as a music box where each segment maps to one note. */
  pluck(part: number, x: number): void {
    this.note(part, 0.62, 0, across(x));
  }
  key(key: "printable" | "space" | "delete" | "enter"): void {
    const [body, level] = (
      { printable: [305, 0.8], space: [220, 1], delete: [250, 0.75], enter: [180, 1.15] } as const
    )[key];
    this.play(
      [
        ring(4200, 0.16),
        ring(2835, 0.08, 2),
        knock(body * (0.94 + Math.random() * 0.12), 0.03, 0.03),
      ],
      { level, room: 0.1 },
    );
  }
  /** Something worked: the first chord of the tune, spread. */
  done(level = 1): void {
    const { notes } = TUNES[this.tune];
    [notes[0], notes[1], (notes[3] % 12) + 12].forEach((n, i) =>
      this.play([contact(1200, 0.08), ...struck(hz(n), 1.3, 0.07, MALLET, 0.005)], {
        level,
        after: i * 0.07,
        room: 0.4,
      }),
    );
  }
  /** The hour turns: two slow notes, up to the morning and down to the night. */
  hour(light: boolean): void {
    for (const [i, n] of (light ? [0, 7] : [7, 0]).entries()) {
      this.play(swell(hz(n - 12), 1.6, 0.05, 0.3), { after: i * 0.28, room: 0.4 });
    }
  }
  /** The hand strikes the rock. */
  strike(x: number, force: number): void {
    this.play([ring(1500 * (0.75 + Math.random() * 0.6), 0.4, 2.2)], {
      level: force * force,
      pan: across(x),
      room: 0.14,
    });
  }
}
export const sound = new Sound();
