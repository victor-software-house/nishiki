import { join } from "@/engine/loop";
import { Player } from "@/engine/player";
import type {
  Catalog,
  FromOpener,
  Options,
  Place,
  Reading,
  Strike,
  ThemeEntry,
  ToOpener,
} from "@/engine/protocol";
import { Sheet } from "@/engine/sheet";
import { Sparks } from "@/engine/sparks";
import { read, still } from "@/engine/spring";
import type { Spring } from "@/engine/spring";
import { Nishiki } from "@/engine/wasm";

export type DocumentEvent = Extract<FromOpener, { kind: "document" }>;

/** Seconds the text takes to follow the caret, and to fade between themes and passes. */
const FOLLOW_S = 0.047;
const FADE_S = 0.24;
/** How long a finished document stays before the stream starts over, in milliseconds. */
const REST_MS = 2200;
/** The sparks are thin moving lines. More pixels than this cost memory and show nothing. */
const SKY_DPR = 2;

const isHtmlElement = (el: Element | null): el is HTMLElement =>
  el !== null && "offsetLeft" in el && "offsetTop" in el;

const size = (canvas: HTMLCanvasElement, width: number, height: number) => {
  if (canvas.width !== width) {
    canvas.width = width;
  }
  if (canvas.height !== height) {
    canvas.height = height;
  }
};

/**
 * Streams a document into `view`, and its sparks over the whole page, from one frame of the page's
 * loop. A worker highlights a document before it opens; the text is drawn here.
 *
 * `scroller` is a native scroller over the text, so momentum, the wheel and the scrollbar are the
 * browser's. Scrolling up stops following; the bottom resumes it.
 */
export class Stream {
  readonly ready: Promise<{ readonly catalog: Catalog; readonly nishiki: Nishiki }>;
  readonly opened: Promise<void>;
  reading: Reading | null = null;

  private readonly opener = new Worker(new URL("./opener.ts", import.meta.url), { type: "module" });
  private readonly canvas = document.createElement("canvas");
  private readonly text: CanvasRenderingContext2D;
  private readonly sky: CanvasRenderingContext2D;
  private readonly view: HTMLElement;
  private readonly scroller: HTMLElement;
  private readonly overlay: HTMLCanvasElement;
  private options: Options;
  private readonly spacer = document.createElement("div");
  private readonly sheet = new Sheet();
  readonly sparks = new Sparks();
  private readonly frames = new Set<(reading: Reading) => void>();
  private readonly documents = new Set<(document: DocumentEvent) => void>();
  private readonly wakeLoop = join((now, dt) => this.frame(now, dt));

  private player: Player | null = null;
  private theme: ThemeEntry | null = null;
  private passMs = 0;
  private place_: Place = {
    left: 0,
    top: 0,
    width: 0,
    height: 0,
    viewWidth: 0,
    viewHeight: 0,
    dpr: 1,
  };
  private cut: Spring = still(0);
  private cutBefore = 0;
  private following = true;
  private scrollTop = 0;
  private contentHeight = 0;
  private endedAt = 0;
  private shade = 1;
  private ghost: { readonly image: HTMLCanvasElement; left: number } | null = null;
  private torch: Strike | null = null;
  /** What the text canvas shows, to leave it alone when nothing on it changed. */
  private drawn = "";
  private readonly painted: Array<number> = [];

  /** Until when a scroll event counts as the person's own. */
  private touchedUntil = 0;
  private held = false;
  private scrolledTo = 0;
  private asked = 0;
  private scenario = "";
  private began: () => void = () => undefined;

  constructor(
    view: HTMLElement,
    scroller: HTMLElement,
    overlay: HTMLCanvasElement,
    options: Options,
  ) {
    this.view = view;
    this.scroller = scroller;
    this.overlay = overlay;
    this.options = options;
    const text = this.canvas.getContext("2d");
    const sky = overlay.getContext("2d");
    if (!text || !sky) {
      throw new Error("2D canvas context unavailable");
    }
    this.text = text;
    this.sky = sky;
    this.spacer.className = "spacer";
    scroller.append(this.spacer);
    this.canvas.className = "text";
    this.canvas.setAttribute("aria-hidden", "true");
    view.prepend(this.canvas);

    this.opened = new Promise((resolve) => {
      this.began = resolve;
    });
    this.ready = new Promise((resolve, reject) => {
      this.opener.onerror = (event) => reject(new Error(event.message));
      this.opener.onmessage = ({ data }: MessageEvent<FromOpener>) => {
        if (data.kind === "error") {
          reject(new Error(data.message));
        } else if (data.kind === "document") {
          this.show(data);
        } else {
          void Promise.all([
            Nishiki.from(data.module),
            document.fonts.load('400 14px "Fira Code"'),
          ]).then(([nishiki]) => {
            this.player = new Player(nishiki);
            this.open();
            resolve({ catalog: data.catalog, nishiki });
          }, reject);
        }
      };
    });
    this.send({ kind: "start", base: new URL(import.meta.env.BASE_URL, location.href).href });
    this.place();
    this.watchScroller();
  }

  private send(message: ToOpener): void {
    this.opener.postMessage(message);
  }
  private open(): void {
    const { scenario, theme, tps } = this.options;
    this.send({ kind: "open", id: ++this.asked, scenario, theme, tps });
  }

  /** Puts a prepared document on screen. The old picture fades into the new one. */
  private show(opened: DocumentEvent): void {
    const { player } = this;
    if (!player || opened.id !== this.asked) {
      return;
    }
    if (this.reading) {
      this.keep();
    }
    const other = this.scenario !== this.options.scenario;
    this.scenario = this.options.scenario;
    this.theme = opened.theme;
    this.passMs = opened.passMs;
    if (other) {
      this.rewind(0);
      player.ms = 0;
    }
    player.load(opened.parts, opened.theme.name, this.options.tps);
    this.sparks.setAccent(this.options.accent, opened.theme.scheme === "light");
    this.lay();
    for (const fn of this.documents) {
      fn(opened);
    }
    this.began();
  }

  private lay(): void {
    const { width, height, dpr } = this.place_;
    if (!this.player || this.player.parts.length === 0 || !this.theme || !width) {
      return;
    }
    this.sheet.lay(this.player.parts, this.theme, this.options.metrics, width, height, dpr);
    this.wake();
  }
  private wake(): void {
    this.drawn = "";
    if (this.sheet.rows.length && this.place_.width) {
      this.wakeLoop();
    }
  }

  /** Measures where the canvas sits. Layout offsets, so an entrance under way does not count. */
  place(): void {
    let left = 0;
    let top = 0;
    for (
      let el: HTMLElement | null = this.view;
      el;
      el = isHtmlElement(el.offsetParent) ? el.offsetParent : null
    ) {
      left += el.offsetLeft;
      top += el.offsetTop;
    }
    const { offsetWidth: width, offsetHeight: height } = this.view;
    if (!width) {
      return;
    }
    const dpr = Math.min(3, devicePixelRatio || 1);
    const before = this.place_;
    this.place_ = { left, top, width, height, viewWidth: innerWidth, viewHeight: innerHeight, dpr };
    size(this.canvas, Math.round(width * dpr), Math.round(height * dpr));
    const skyDpr = Math.min(SKY_DPR, dpr);
    size(this.overlay, Math.round(innerWidth * skyDpr), Math.round(innerHeight * skyDpr));
    this.sky.setTransform(skyDpr, 0, 0, skyDpr, 0, 0);
    if (before.width !== width || before.height !== height || before.dpr !== dpr) {
      this.lay();
    } else {
      this.wake();
    }
  }

  set(next: Partial<Options>): void {
    const before = this.options;
    this.options = { ...before, ...next };
    const now = this.options;
    if (!this.player) {
      return;
    }
    this.sparks.setAccent(now.accent, this.theme?.scheme === "light");
    if (before.scenario !== now.scenario || before.theme !== now.theme) {
      this.open();
    } else if (before.tps !== now.tps) {
      this.player.pace(now.tps);
    }
    if (JSON.stringify(before.metrics) !== JSON.stringify(now.metrics)) {
      this.lay();
    }
    this.wake();
  }

  /** The window's top edge, as the set piece moves it. */
  edge(cut: Spring): void {
    this.touchedUntil = 0;
    this.cut = cut;
    this.wake();
  }
  /** Sparks struck by hand, away from the writing. */
  burst(x: number, y: number, count: number, turn?: number, near?: boolean): void {
    if (!this.options.sparks) {
      return;
    }
    this.sparks.burst(x, y, count, turn, near);
    this.wake();
  }
  /** Warms the ground under the hand, or lets it cool. */
  touch(at: { readonly x: number; readonly y: number } | null): void {
    if (!at && !this.sparks.hand) {
      return;
    }
    this.sparks.hand = at;
    this.wake();
  }
  strike(strike: Strike): void {
    this.torch = strike;
    this.wake();
  }

  /** Whether it writes now, whatever the last frame showed. */
  get running(): boolean {
    return this.player?.running ?? false;
  }
  play(): void {
    if (!this.player) {
      return;
    }
    if (this.player.done) {
      this.rewind(0);
    }
    this.player.playing = true;
    this.wake();
  }
  /** Plays on from where it stands. At the end that is the usual rest before the next pass. */
  resume(): void {
    if (this.player) {
      this.player.playing = true;
    }
    this.wake();
  }
  pause(): void {
    if (this.player) {
      this.player.playing = false;
    }
    this.wake();
  }
  restart(): void {
    this.rewind(0);
    this.play();
  }
  follow(): void {
    this.touchedUntil = 0;
    this.following = true;
    this.wake();
  }
  seek(ms: number): void {
    this.go(ms);
    this.follow();
  }

  private rewind(ms: number): void {
    this.go(ms);
    this.touchedUntil = 0;
    this.following = true;
    this.scrollTop = 0;
  }
  private go(ms: number): void {
    this.player?.seek(ms);
    this.shade = 1;
    this.sparks.douse();
    this.wake();
  }

  /** Copies the picture on screen, to fade it into the next one. */
  private keep(): void {
    const image = document.createElement("canvas");
    size(image, this.canvas.width, this.canvas.height);
    image.getContext("2d")?.drawImage(this.canvas, 0, 0);
    this.ghost = { image, left: 1 };
  }

  private frame(now: number, dt: number): boolean {
    const { player, sheet, options } = this;
    if (!player) {
      return false;
    }
    const { padX, padTop, padBottom, gutter, lead, insetTop, insetBottom } = options.metrics;
    const { height, dpr } = this.place_;
    const { value: cut, done: settled } = read(this.cut, now);

    if (
      player.done &&
      player.playing &&
      options.loop &&
      this.following &&
      now - this.endedAt > REST_MS
    ) {
      this.shade = Math.max(0, this.shade - dt / FADE_S);
      if (this.shade === 0) {
        this.rewind(0);
      }
    }
    const wasDone = player.done;
    player.tick(dt);
    if (player.done && !wasDone) {
      this.endedAt = now;
    }
    const { running } = player;

    const { cell, line } = sheet;
    const { row, shown } = sheet.at(player.bytes);
    const current = sheet.rows[row];
    if (!current) {
      return false;
    }
    const above = insetTop + padTop + lead;
    // The row being written always has an empty one under it, even while the text is catching up.
    const below = line * 2 + padBottom + insetBottom;
    const view = height - cut;
    this.contentHeight = above + (row + 1) * line + below;
    const written = current.ends.length ? shown / current.ends.length : 1;
    const bottom = Math.max(0, above + (row + written) * line + below - view);

    // The window's edge moves; the text on screen does not, until its first line reaches the edge.
    const before = this.scrollTop;
    this.scrollTop = Math.max(0, before + cut - this.cutBefore);
    this.cutBefore = cut;
    if (this.following) {
      this.scrollTop += (bottom - this.scrollTop) * (1 - Math.exp(-dt / FOLLOW_S));
      // It may trail by a row or two and no more, or a jump would show empty glass.
      this.scrollTop = Math.min(bottom + line * 2, Math.max(this.scrollTop, bottom - line));
      if (Math.abs(bottom - this.scrollTop) < 0.2) {
        this.scrollTop = bottom;
      }
    } else {
      this.scrollTop = Math.min(this.scrollTop, Math.max(0, this.contentHeight - view));
    }

    const origin = Math.round((cut + above - this.scrollTop) * dpr);
    this.drawText(origin, cut, row, shown, dt);

    const x = padX + gutter + Math.min(shown, sheet.columns) * cell;
    const y = origin / dpr + row * line;
    const inView = y > cut + insetTop - line && y < height - insetBottom + line;
    const { torch, place_: at } = this;
    if (torch && now > torch.end) {
      this.torch = null;
    }
    const along = torch ? (now - torch.start) / (torch.end - torch.start) : -1;
    const head = torch
      ? along >= 0 && along <= 1
        ? {
            x: torch.x + torch.width * along,
            y: torch.y + torch.height * (0.62 + 0.06 * Math.sin(along * 19)),
            depth: 0.7,
            pace: 0,
          }
        : null
      : running && inView && this.following
        ? {
            x: at.left + x + cell / 2,
            y: at.top + y + line / 2,
            pace: (player.totalBytes / player.totalMs) * 1000 * cell,
            depth: Math.min(1, Math.max(0, (y - cut) / Math.max(1, view))),
          }
        : null;
    this.sparks.step(Math.min(dt, 0.05), options.sparks ? head : null, {
      width: at.viewWidth,
      height: at.viewHeight,
    });
    this.sparks.draw(this.sky);

    while (this.painted.length > 0) {
      const oldest = this.painted[0];
      if (oldest === undefined || now - oldest <= 1000) {
        break;
      }
      this.painted.shift();
    }
    this.painted.push(now);
    this.report(current.part, row);

    const resting = player.done && player.playing && options.loop && this.following;
    return (
      running ||
      resting ||
      this.torch !== null ||
      this.ghost !== null ||
      !settled ||
      this.sparks.glowing ||
      before !== this.scrollTop
    );
  }

  private drawText(origin: number, cut: number, row: number, shown: number, dt: number): void {
    const { sheet, text, canvas, options, ghost } = this;
    const { padX, padTop, gutter, insetTop, fontSize } = options.metrics;
    const { height, dpr } = this.place_;
    const key = `${origin} ${cut} ${row} ${shown} ${this.shade}`;
    if (!ghost && key === this.drawn) {
      return;
    }
    this.drawn = ghost ? "" : key;
    const { slot, cell, line } = sheet;
    const edge = (cut + insetTop) * dpr;
    const first = Math.max(0, Math.floor((edge - 24 * dpr - origin) / slot));
    const last = Math.min(row, Math.ceil((height * dpr - origin) / slot));
    const veil = ghost ? Math.max(0, ghost.left) : 0;
    text.globalAlpha = 1;
    text.clearRect(0, 0, canvas.width, canvas.height);
    text.globalAlpha = this.shade * (1 - veil);
    sheet.copy(text, first, last, shown, row, origin);
    const tall = Math.round(fontSize * 1.3);
    const x = padX + gutter + Math.min(shown, sheet.columns) * cell;
    text.fillStyle = options.accent;
    text.fillRect(
      Math.round(x * dpr),
      Math.round(origin + row * slot + ((line - tall) / 2) * dpr),
      Math.round(cell * dpr),
      Math.round(tall * dpr),
    );
    if (ghost) {
      text.globalAlpha = veil;
      text.drawImage(ghost.image, 0, 0);
      ghost.left -= dt / FADE_S;
      if (ghost.left <= 0) {
        this.ghost = null;
      }
    }
    // Rows fade out under the window's top edge.
    if (origin < edge + (14 - padTop) * dpr || cut > 0) {
      const mask = text.createLinearGradient(
        0,
        edge - (insetTop ? 6 * dpr : 0),
        0,
        edge + 14 * dpr,
      );
      mask.addColorStop(0, "#000");
      mask.addColorStop(1, "#0000");
      text.globalAlpha = 1;
      text.globalCompositeOperation = "destination-out";
      text.fillStyle = mask;
      text.fillRect(0, 0, canvas.width, edge + 14 * dpr);
      text.globalCompositeOperation = "source-over";
    }
  }

  private report(chapter: number, row: number): void {
    const {
      player,
      scrollTop,
      contentHeight,
      following,
      passMs,
      options: { metrics },
    } = this;
    if (!player) {
      return;
    }
    const { ms, totalMs, bytes, totalBytes, playing, done } = player;
    const grew = contentHeight !== this.reading?.contentHeight;
    this.reading = {
      ms,
      totalMs,
      bytes,
      totalBytes,
      playing,
      done,
      scrollTop,
      contentHeight,
      following,
      passMs,
      chapter,
      line: row,
      fps: this.rate(),
    };
    if (grew) {
      this.spacer.style.height = `${contentHeight - metrics.lead - metrics.insetTop}px`;
    }
    // Compared with what was written last: asking the scroller would lay the page out in every frame.
    if (
      !this.held &&
      performance.now() > this.touchedUntil &&
      Math.abs(this.scrolledTo - scrollTop) > 0.5
    ) {
      this.scrolledTo = scrollTop;
      this.scroller.scrollTop = scrollTop;
    }
    for (const fn of this.frames) {
      fn(this.reading);
    }
  }

  /** Frames a second over the last second, or over what there is of it. */
  private rate(): number {
    const first = this.painted[0];
    const last = this.painted.at(-1);
    if (first === undefined || last === undefined) {
      return 0;
    }
    const span = last - first;
    return span > 200 ? Math.round(((this.painted.length - 1) * 1000) / span) : 0;
  }

  private watchScroller(): void {
    const { scroller } = this;
    const mine = () => {
      this.touchedUntil = performance.now() + 900;
    };
    scroller.addEventListener(
      "wheel",
      (event) => {
        if (!event.defaultPrevented) {
          mine();
        }
      },
      { passive: true },
    );
    scroller.addEventListener("keydown", mine);
    scroller.addEventListener("pointerdown", () => {
      this.held = true;
      mine();
    });
    scroller.addEventListener("touchmove", mine, { passive: true });
    for (const end of ["pointerup", "pointercancel", "touchend", "touchcancel"]) {
      addEventListener(end, () => {
        if (this.held) {
          this.held = false;
          mine();
        }
      });
    }
    scroller.addEventListener(
      "scroll",
      () => {
        if (!this.held && performance.now() > this.touchedUntil) {
          return;
        }
        mine();
        const { scrollTop, scrollHeight, clientHeight } = scroller;
        this.scrolledTo = scrollTop;
        if (scrollTop + clientHeight >= scrollHeight - this.options.metrics.lineHeight * 1.6) {
          if (!this.following) {
            this.follow();
          }
          return;
        }
        this.following = false;
        this.scrollTop = Math.max(0, scrollTop);
        this.wake();
      },
      { passive: true },
    );
  }

  onFrame(fn: (reading: Reading) => void): void {
    this.frames.add(fn);
  }
  onDocument(fn: (document: DocumentEvent) => void): void {
    this.documents.add(fn);
  }
}
