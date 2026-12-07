import type { LibGhosttyVtExports, RgbColor, ScrollbarInfo } from "@/terminal/libghostty-vt";
import {
  allocOpaqueHandle,
  CELL_WIDE_SPACER_TAIL,
  CELL_WIDE_WIDE,
  ensureLibGhosttyReady,
  getLibGhosttySync,
  GHOSTTY_SUCCESS,
  parseHexRgb,
  RS_CELL_BG_COLOR,
  RS_CELL_FG_COLOR,
  RS_CELL_GRAPHEMES_UTF8,
  RS_CELL_RAW,
  RS_CELL_STYLE,
  RS_DATA_CURSOR,
  RS_DATA_DIRTY,
  RS_DATA_ROW_ITERATOR,
  RS_DIRTY_FALSE,
  RS_DIRTY_FULL,
  RS_ROW_CELLS,
  RS_ROW_DIRTY,
  RS_ROW_VIEWPORT_Y,
  SCROLL_BOTTOM,
  SCROLL_DELTA,
  STYLE_FLAG_BOLD,
  STYLE_FLAG_FAINT,
  STYLE_FLAG_INVERSE,
  STYLE_FLAG_INVISIBLE,
  STYLE_FLAG_ITALIC,
  STYLE_FLAG_STRIKETHROUGH,
  STYLE_FLAG_UNDERLINE_MASK,
  TERM_DATA_SCROLLBAR,
  TERM_OPT_COLOR_BG,
  TERM_OPT_COLOR_CURSOR,
  TERM_OPT_COLOR_FG,
  TERM_OPT_SCROLLBACK_MAX_LINES,
} from "@/terminal/libghostty-vt";
import { requestFrame } from "@/stage/frame-clock";
import type { ColourLift } from "@/stage/look";
import type { CaretSample } from "@/stage/sparks";

export interface ThemePalette {
  readonly bg: string;
  readonly fg: string;
}

export interface CellMetrics {
  readonly width: number;
  readonly height: number;
  readonly ascent: number;
}

export interface GridSize {
  readonly cols: number;
  readonly rows: number;
}

export const THEME_PALETTES = {
  "github-dark-default": { bg: "#0d1117", fg: "#e6edf3" },
  "github-dark": { bg: "#24292e", fg: "#e1e4e8" },
  monokai: { bg: "#272822", fg: "#f8f8f2" },
  "tokyo-night": { bg: "#1a1b26", fg: "#c0caf5" },
  "catppuccin-mocha": { bg: "#1e1e2e", fg: "#cdd6f4" },
  "rose-pine": { bg: "#191724", fg: "#e0def4" },
  dracula: { bg: "#282a36", fg: "#f8f8f2" },
  nord: { bg: "#2e3440", fg: "#d8dee9" },
  "vitesse-dark": { bg: "#121212", fg: "#dbd7ca" },
} as const satisfies Record<string, ThemePalette>;

const dynamicPalettes = new Map<string, ThemePalette>();

export function registerThemePalettes(
  themes: ReadonlyArray<{ readonly name: string; readonly bg: string; readonly fg: string }>,
): void {
  for (const t of themes) {
    dynamicPalettes.set(t.name, { bg: t.bg, fg: t.fg });
  }
}

export function resolvePalette(name: string): ThemePalette {
  const dyn = dynamicPalettes.get(name);
  if (dyn) {
    return dyn;
  }
  const entry = Object.entries(THEME_PALETTES).find(([k]) => k === name);
  return entry ? entry[1] : THEME_PALETTES["github-dark-default"];
}

export function ensureGhosttyReady(): Promise<void> {
  return ensureLibGhosttyReady().then(() => undefined);
}

/** The terminal's font size and line height, as a multiple of the font size. */
export interface CellStyle {
  readonly fontSize: number;
  readonly lineHeight: number;
}

const DEFAULT_CELL: CellStyle = { fontSize: 14, lineHeight: 1.42 };
const defaultCell = (): CellStyle => DEFAULT_CELL;
const CURSOR_HEX = "#e3b341";

const encoder = new TextEncoder();
const decoder = new TextDecoder();

function getTermFont(): string {
  const raw = getComputedStyle(document.documentElement).getPropertyValue("--term-font").trim();
  return raw || '"Geist Mono", ui-monospace, Menlo, monospace';
}

export function measureCell(style: CellStyle = DEFAULT_CELL): CellMetrics {
  const fontSize = style.fontSize;
  const dpr = window.devicePixelRatio || 1;
  const ctx = document.createElement("canvas").getContext("2d");
  if (!ctx) {
    return { width: 8.4, height: Math.ceil(fontSize * style.lineHeight), ascent: fontSize };
  }
  ctx.font = `400 ${fontSize}px ${getTermFont()}`;
  const m = ctx.measureText("M");
  const width = Math.max(5, Math.round(m.width * dpr) / dpr);
  const rawH =
    m.fontBoundingBoxAscent > 0 && m.fontBoundingBoxDescent >= 0
      ? m.fontBoundingBoxAscent + m.fontBoundingBoxDescent
      : fontSize * 1.25;
  const height = Math.max(fontSize + 4, Math.ceil(Math.max(rawH, fontSize * style.lineHeight)));
  const ascent = Math.round((height - rawH) * 0.5 + (m.fontBoundingBoxAscent || fontSize * 0.85));
  return { width, height, ascent };
}

function rgbCss(r: number, g: number, b: number): string {
  return `rgb(${r} ${g} ${b})`;
}

function keyEventToVt(ev: KeyboardEvent): string | null {
  if (ev.metaKey) {
    return null;
  }
  if (ev.ctrlKey && !ev.altKey && ev.key.length === 1) {
    const code = ev.key.toUpperCase().charCodeAt(0);
    if (code >= 64 && code <= 95) {
      return String.fromCharCode(code - 64);
    }
  }
  switch (ev.key) {
    case "Enter":
      return "\r";
    case "Backspace":
      return "\u007f";
    case "Tab":
      return ev.shiftKey ? "\u001b[Z" : "\t";
    case "Escape":
      return "\u001b";
    case "ArrowUp":
      return "\u001b[A";
    case "ArrowDown":
      return "\u001b[B";
    case "ArrowRight":
      return "\u001b[C";
    case "ArrowLeft":
      return "\u001b[D";
    case "Home":
      return "\u001b[H";
    case "End":
      return "\u001b[F";
    case "Delete":
      return "\u001b[3~";
    case "PageUp":
      return "\u001b[5~";
    case "PageDown":
      return "\u001b[6~";
    default:
      if (ev.key.length === 1 && !ev.ctrlKey && !ev.altKey) {
        return ev.key;
      }
      return null;
  }
}

export interface GhosttyHostOptions {
  readonly scrollback: number;
  readonly palette: ThemePalette;
  readonly interactive?: boolean;
  readonly onData?: (data: string) => void;
  readonly onResize?: (cols: number, rows: number) => void;
  /** The font size and line height, read again on every resize. */
  readonly cell?: () => CellStyle;
  /** Empty rows kept below the writing row while the view follows it. */
  readonly spareRows?: number;
  /** Scrolls through each row while it is written, instead of a whole row at a time. */
  readonly glide?: boolean;
  /**
   * The height the view shows, in CSS pixels inside the host's padding, given the row height.
   *
   * The view then sizes its host to it.
   * Without it, the view shows what its host fits.
   */
  readonly fitHeight?: (rowHeight: number) => number;
  readonly colours?: ColourLift;
}

interface CursorState {
  readonly inViewport: boolean;
  readonly visible: boolean;
  readonly x: number;
  readonly y: number;
}

/** The follow scroll's exponential time constant, in seconds: the hero page's 140 ms ease. */
const FOLLOW_TAU_S = 0.14 / 3;
/** The weight one finished row has in the running row width. */
const ROW_WIDTH_WEIGHT = 0.2;

/**
 * A libghostty-vt terminal drawn on a Canvas2D grid inside a native scroller.
 *
 * The scroller contains an empty spacer as tall as the scrollback.
 * The canvas has a row for every row the view cuts, and moves with the scroll position.
 * While the view follows the writing row, each frame eases the scroll toward the row being written.
 * Frames run in the shared frame clock's scroll phase, after the stream wrote its text.
 */
export class GhosttyViewport {
  private readonly api: LibGhosttyVtExports;
  private readonly host: HTMLElement;
  private readonly canvas: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D;
  private readonly scroller: HTMLDivElement;
  private readonly spacer: HTMLDivElement;
  private readonly scrollTrack: HTMLDivElement;
  private readonly scrollThumb: HTMLDivElement;
  private readonly jumpLiveBtn: HTMLButtonElement;
  private readonly cleanupFns: Array<() => void> = [];

  private readonly term: number;
  private readonly rs: number;
  private readonly rowIt: number;
  private readonly rowCells: number;

  private readonly scratchPtr: number;
  private readonly handleBufPtr: number;
  private readonly gbufPtr: number;
  private readonly utf8Ptr: number;
  private readonly scrollBufPtr: number;
  private readonly stylePtr: number;
  private readonly fgPtr: number;
  private readonly bgPtr: number;
  private readonly cellRawPtr: number;

  private metrics: CellMetrics;
  private dpr: number;
  private palette: ThemePalette;
  private fgRgb: RgbColor;
  private bgRgb: RgbColor;
  private cursorRgb: RgbColor;
  private fontBase: string;
  private readonly cellStyle: () => CellStyle;
  private cell: CellStyle;
  private readonly spareRows: number;
  private readonly glide: boolean;
  private readonly fitHeight: ((rowHeight: number) => number) | null;
  private colours: ColourLift | null;

  /** The height the view shows inside the host's padding, in CSS pixels. */
  private viewHeight = 0;
  /** The rows the view shows whole. */
  private visibleRows = 0;
  private padTop = 0;
  private padBottom = 0;
  private padLeft = 0;
  private padRight = 0;
  private following = true;
  private jumpNext = true;
  private followY = 0;
  private placedY = 0;
  private placedScrollTop = -1;
  private spacerHeight = -1;
  private bottomInset = 0;
  private insetSlack = 0;
  private heldLine = 0;
  private cursorLine = 0;
  private cursorCol = 0;
  private rowWidth = 40;
  private rowWidthLine = -1;
  private rowWidthMax = 0;
  private awayLine: number | null = null;
  private pillText = "";
  private canvasY = 0;
  private lastCursorRow = -1;
  private lastCursorCol = 0;
  private lastFrame = 0;
  private full = true;
  private cancelFrame: (() => void) | null = null;
  private refitSoon: () => void = () => undefined;

  cols = 0;
  rows = 0;

  constructor(host: HTMLElement, opts: GhosttyHostOptions) {
    const api = getLibGhosttySync();
    if (!api) {
      throw new Error("ensureGhosttyReady() must resolve before constructing GhosttyViewport");
    }
    this.api = api;
    this.host = host;
    this.palette = opts.palette;
    this.fgRgb = parseHexRgb(opts.palette.fg);
    this.bgRgb = parseHexRgb(opts.palette.bg);
    this.cursorRgb = parseHexRgb(CURSOR_HEX);
    this.fontBase = getTermFont();
    this.cellStyle = opts.cell ?? defaultCell;
    this.spareRows = opts.spareRows ?? 0;
    this.glide = opts.glide ?? false;
    this.fitHeight = opts.fitHeight ?? null;
    this.colours = opts.colours ?? null;
    this.cell = this.cellStyle();
    this.metrics = measureCell(this.cell);
    this.dpr = window.devicePixelRatio || 1;

    host.style.position = "relative";
    this.measureGrid();

    this.term = allocOpaqueHandle(api, (slot) =>
      api.ghostty_terminal_new(0, slot, this.cols, this.rows),
    );
    this.rs = allocOpaqueHandle(api, (slot) => api.ghostty_render_state_new(0, slot));
    this.rowIt = allocOpaqueHandle(api, (slot) =>
      api.ghostty_render_state_row_iterator_new(0, slot),
    );
    this.rowCells = allocOpaqueHandle(api, (slot) =>
      api.ghostty_render_state_row_cells_new(0, slot),
    );

    this.scratchPtr = api.ghostty_wasm_alloc(64);
    this.handleBufPtr = api.ghostty_wasm_alloc(8);
    this.gbufPtr = api.ghostty_wasm_alloc(12);
    this.utf8Ptr = api.ghostty_wasm_alloc(64);
    this.scrollBufPtr = api.ghostty_wasm_alloc(24);
    this.stylePtr = api.ghostty_wasm_alloc(16);
    this.fgPtr = api.ghostty_wasm_alloc(4);
    this.bgPtr = api.ghostty_wasm_alloc(4);
    this.cellRawPtr = api.ghostty_wasm_alloc(16);

    if (opts.scrollback > 0) {
      new DataView(api.memory.buffer).setUint32(this.scratchPtr, opts.scrollback, true);
      api.ghostty_terminal_set(this.term, TERM_OPT_SCROLLBACK_MAX_LINES, this.scratchPtr);
    }
    this.applyColorsToWasm();

    this.canvas = document.createElement("canvas");
    this.canvas.className = "nk-vt-canvas";
    this.canvas.setAttribute("aria-hidden", "true");
    const ctx = this.canvas.getContext("2d");
    if (!ctx) {
      throw new Error("2D canvas context unavailable");
    }
    this.ctx = ctx;

    this.scroller = document.createElement("div");
    this.scroller.className = "nk-vt-scroll";
    this.scroller.tabIndex = 0;
    this.scroller.setAttribute("role", opts.interactive ? "textbox" : "log");
    this.scroller.setAttribute("aria-label", opts.interactive ? "Terminal" : "Streamed code");
    this.spacer = document.createElement("div");
    this.spacer.className = "nk-vt-spacer";
    this.scroller.append(this.spacer);

    this.scrollTrack = document.createElement("div");
    this.scrollTrack.className = "nk-vt-scrollbar";
    this.scrollThumb = document.createElement("div");
    this.scrollThumb.className = "nk-vt-scrollbar-thumb";
    this.scrollTrack.append(this.scrollThumb);

    this.jumpLiveBtn = document.createElement("button");
    this.jumpLiveBtn.type = "button";
    this.jumpLiveBtn.className = "nk-vt-jump-live hidden";
    this.jumpLiveBtn.addEventListener("click", () => {
      this.scrollToBottom();
    });

    host.replaceChildren(this.canvas, this.scroller, this.scrollTrack, this.jumpLiveBtn);
    this.sizeCanvas();

    const onScroll = () => {
      const top = this.scroller.scrollTop;
      if (Math.abs(top - this.placedScrollTop) <= 1.5) {
        return;
      }
      const max = this.scroller.scrollHeight - this.scroller.clientHeight;
      if (this.following && top < this.placedScrollTop) {
        this.following = false;
        this.awayLine = this.cursorLine;
      } else if (!this.following && top >= max - 1) {
        this.following = true;
        this.awayLine = null;
      }
      this.placedScrollTop = top;
      this.wake();
    };
    this.scroller.addEventListener("scroll", onScroll, { passive: true });
    this.cleanupFns.push(() => this.scroller.removeEventListener("scroll", onScroll));

    let draggingBar = false;
    const scrollFromBarY = (clientY: number) => {
      const rect = this.scrollTrack.getBoundingClientRect();
      const max = this.scroller.scrollHeight - this.scroller.clientHeight;
      if (rect.height <= 0 || max <= 0) {
        return;
      }
      const ratio = Math.max(0, Math.min(1, (clientY - rect.top) / rect.height));
      this.scroller.scrollTop = ratio * max;
    };
    const onBarDown = (ev: PointerEvent) => {
      draggingBar = true;
      this.scrollTrack.setPointerCapture(ev.pointerId);
      this.scrollTrack.dataset["drag"] = "true";
      scrollFromBarY(ev.clientY);
    };
    const onBarMove = (ev: PointerEvent) => {
      if (draggingBar) {
        scrollFromBarY(ev.clientY);
      }
    };
    const onBarUp = (ev: PointerEvent) => {
      draggingBar = false;
      delete this.scrollTrack.dataset["drag"];
      if (this.scrollTrack.hasPointerCapture(ev.pointerId)) {
        this.scrollTrack.releasePointerCapture(ev.pointerId);
      }
    };
    this.scrollTrack.addEventListener("pointerdown", onBarDown);
    this.scrollTrack.addEventListener("pointermove", onBarMove);
    this.scrollTrack.addEventListener("pointerup", onBarUp);
    this.scrollTrack.addEventListener("pointercancel", onBarUp);
    this.cleanupFns.push(() => {
      this.scrollTrack.removeEventListener("pointerdown", onBarDown);
      this.scrollTrack.removeEventListener("pointermove", onBarMove);
      this.scrollTrack.removeEventListener("pointerup", onBarUp);
      this.scrollTrack.removeEventListener("pointercancel", onBarUp);
    });

    if (opts.onData) {
      const sendData = opts.onData;
      const onKeyDown = (ev: KeyboardEvent) => {
        const seq = keyEventToVt(ev);
        if (seq !== null) {
          ev.preventDefault();
          sendData(seq);
        }
      };
      const onPaste = (ev: ClipboardEvent) => {
        const text = ev.clipboardData?.getData("text");
        if (text) {
          ev.preventDefault();
          sendData(text);
        }
      };
      this.scroller.addEventListener("keydown", onKeyDown);
      this.scroller.addEventListener("paste", onPaste);
      this.cleanupFns.push(() => {
        this.scroller.removeEventListener("keydown", onKeyDown);
        this.scroller.removeEventListener("paste", onPaste);
      });
    }

    let resizeTimer: ReturnType<typeof setTimeout> | undefined;
    const onResize = () => {
      clearTimeout(resizeTimer);
      resizeTimer = setTimeout(() => {
        if (this.host.clientWidth < 32) {
          return;
        }
        const before = { cols: this.cols, rows: this.rows, rowHeight: this.metrics.height };
        this.cell = this.cellStyle();
        this.metrics = measureCell(this.cell);
        this.dpr = window.devicePixelRatio || 1;
        this.measureGrid();
        if (
          before.cols === this.cols &&
          before.rows === this.rows &&
          before.rowHeight === this.metrics.height
        ) {
          this.wake();
          return;
        }
        this.api.ghostty_terminal_resize(
          this.term,
          this.cols,
          this.rows,
          Math.round(this.metrics.width),
          Math.round(this.metrics.height),
        );
        this.sizeCanvas();
        this.full = true;
        this.jumpNext = true;
        this.wake();
        opts.onResize?.(this.cols, this.rows);
      }, 45);
    };
    this.refitSoon = onResize;
    const ro = new ResizeObserver(onResize);
    ro.observe(host);
    if (this.fitHeight) {
      window.addEventListener("resize", onResize);
    }
    this.cleanupFns.push(() => {
      clearTimeout(resizeTimer);
      ro.disconnect();
      window.removeEventListener("resize", onResize);
    });

    this.wake();
  }

  /**
   * Reads the host's padding and sets the view height, the grid size and, with `fitHeight`, the host height.
   *
   * With `glide`, the grid has every row the view cuts, plus one for the row that scrolls in.
   */
  private measureGrid(): void {
    const style = getComputedStyle(this.host);
    this.padTop = Number.parseFloat(style.paddingTop) || 0;
    this.padBottom = Number.parseFloat(style.paddingBottom) || 0;
    this.padLeft = Number.parseFloat(style.paddingLeft) || 0;
    this.padRight = Number.parseFloat(style.paddingRight) || 0;
    const rowHeight = Math.max(1, this.metrics.height);
    if (this.fitHeight) {
      this.viewHeight = Math.max(4 * rowHeight, this.fitHeight(rowHeight));
      this.host.style.height = `${this.viewHeight + this.padTop + this.padBottom}px`;
    } else {
      this.viewHeight = Math.max(
        4 * rowHeight,
        this.host.clientHeight - this.padTop - this.padBottom,
      );
    }
    this.visibleRows = Math.floor(this.viewHeight / rowHeight);
    const usableW = this.host.clientWidth - this.padLeft - this.padRight;
    this.cols = Math.max(40, Math.min(400, Math.floor(usableW / Math.max(1, this.metrics.width))));
    this.rows = this.glide ? Math.ceil(this.viewHeight / rowHeight) + 1 : this.visibleRows;
  }

  private sizeCanvas(): void {
    const cssW = Math.ceil(this.cols * this.metrics.width);
    const cssH = Math.ceil(this.rows * this.metrics.height);
    this.canvas.style.width = `${cssW}px`;
    this.canvas.style.height = `${cssH}px`;
    this.canvas.width = Math.ceil(cssW * this.dpr);
    this.canvas.height = Math.ceil(cssH * this.dpr);
    this.ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    this.ctx.textBaseline = "alphabetic";
    this.ctx.textAlign = "left";
  }

  private applyColorsToWasm(): void {
    const u8 = new Uint8Array(this.api.memory.buffer);
    u8[this.scratchPtr] = this.fgRgb.r;
    u8[this.scratchPtr + 1] = this.fgRgb.g;
    u8[this.scratchPtr + 2] = this.fgRgb.b;
    this.api.ghostty_terminal_set(this.term, TERM_OPT_COLOR_FG, this.scratchPtr);

    u8[this.scratchPtr] = this.bgRgb.r;
    u8[this.scratchPtr + 1] = this.bgRgb.g;
    u8[this.scratchPtr + 2] = this.bgRgb.b;
    this.api.ghostty_terminal_set(this.term, TERM_OPT_COLOR_BG, this.scratchPtr);

    u8[this.scratchPtr] = this.cursorRgb.r;
    u8[this.scratchPtr + 1] = this.cursorRgb.g;
    u8[this.scratchPtr + 2] = this.cursorRgb.b;
    this.api.ghostty_terminal_set(this.term, TERM_OPT_COLOR_CURSOR, this.scratchPtr);
  }

  setPalette(pal: ThemePalette): void {
    this.palette = pal;
    this.fgRgb = parseHexRgb(pal.fg);
    this.bgRgb = parseHexRgb(pal.bg);
    this.applyColorsToWasm();
    this.full = true;
    this.wake();
  }

  setCursorColour(hex: string): void {
    this.cursorRgb = parseHexRgb(hex);
    this.applyColorsToWasm();
    this.full = true;
    this.wake();
  }

  /** Measures the host again, after something above it changed its place on the page. */
  refit(): void {
    this.refitSoon();
  }

  /** Repaints every row after the colour lift changed. */
  repaint(): void {
    this.full = true;
    this.wake();
  }

  /** The writing position as painted in the last frame, in CSS pixels from the host's top left. */
  caret(): CaretSample | null {
    if (this.lastCursorRow < 0) {
      return null;
    }
    return {
      col: this.lastCursorCol,
      row: this.cursorLine,
      x: this.padLeft + this.lastCursorCol * this.metrics.width,
      y: this.canvasY + this.lastCursorRow * this.metrics.height,
      cellW: this.metrics.width,
      cellH: this.metrics.height,
    };
  }

  /** The writing row, counted from the first row of the scrollback, after every byte written so far. */
  writtenLine(): number {
    this.locateCursor(false);
    return this.cursorLine;
  }

  /**
   * Sets how much of the view's bottom is out of sight, in CSS pixels, as under a bar that covers it.
   *
   * While the view follows, the writing row stays above that part.
   * A larger inset scrolls the view on with it, without easing, so the writing row keeps its place on screen.
   * A smaller one leaves the view where it is, and the rows below the writing row fill as the stream writes.
   */
  setBottomInset(px: number): void {
    const inset = Math.max(0, px);
    if (inset === this.bottomInset) {
      return;
    }
    if (this.following) {
      const change = inset - this.bottomInset;
      const used = Math.min(this.insetSlack, Math.max(0, change));
      this.insetSlack += change < 0 ? -change : -used;
      this.followY += Math.max(0, change - used);
    }
    this.bottomInset = inset;
    this.wake();
  }

  /** The writing row from which the view starts to scroll while it follows. */
  steadyLine(): number {
    const shown = Math.floor((this.viewHeight - this.bottomInset) / this.metrics.height);
    return Math.max(0, shown - 1 - this.spareRows);
  }

  readScrollbar(): ScrollbarInfo {
    this.api.ghostty_terminal_get(this.term, TERM_DATA_SCROLLBAR, this.scratchPtr);
    const dv = new DataView(this.api.memory.buffer);
    const total = Number(dv.getBigUint64(this.scratchPtr, true));
    const offset = Number(dv.getBigUint64(this.scratchPtr + 8, true));
    const len = Number(dv.getBigUint64(this.scratchPtr + 16, true));
    return { total, offset, len };
  }

  /** Follows the writing row again, from wherever the view was. */
  scrollToBottom(): void {
    this.following = true;
    this.jumpNext = true;
    this.awayLine = null;
    this.wake();
  }

  /**
   * Resets the terminal screen and scrollback and writes a complete snapshot.
   * The view follows the writing row again, without easing.
   */
  resetAndWrite(ansi: string): void {
    this.api.ghostty_terminal_reset(this.term);
    this.applyColorsToWasm();
    this.following = true;
    this.jumpNext = true;
    this.awayLine = null;
    this.rowWidthLine = -1;
    this.full = true;
    this.writeRaw(ansi);
  }

  /** Writes bytes into the terminal. The next frame paints them. */
  writeRaw(chunk: Uint8Array | string): void {
    const bytes = typeof chunk === "string" ? encoder.encode(chunk) : chunk;
    if (bytes.length === 0) {
      return;
    }
    const ptr = this.api.ghostty_wasm_alloc(bytes.length);
    try {
      new Uint8Array(this.api.memory.buffer, ptr, bytes.length).set(bytes);
      this.api.ghostty_terminal_vt_write(this.term, ptr, bytes.length);
    } finally {
      this.api.ghostty_wasm_free(ptr, bytes.length);
    }
    this.wake();
  }

  private wake(): void {
    this.cancelFrame ??= requestFrame("scroll", this.onFrame);
  }

  private readonly onFrame = (now: number): void => {
    this.cancelFrame = null;
    this.frame(now);
  };

  private moveViewport(kind: number, delta: number): void {
    const dv = new DataView(this.api.memory.buffer);
    dv.setInt32(this.scrollBufPtr, kind, true);
    dv.setInt32(this.scrollBufPtr + 8, delta, true);
    this.api.ghostty_terminal_scroll_viewport(this.term, this.scrollBufPtr);
  }

  private readCursorState(): CursorState {
    const dv = new DataView(this.api.memory.buffer);
    dv.setUint32(this.scratchPtr, 20, true);
    this.api.ghostty_render_state_get(this.rs, RS_DATA_CURSOR, this.scratchPtr);
    const cur = new DataView(this.api.memory.buffer);
    return {
      inViewport: cur.getUint8(this.scratchPtr + 4) !== 0,
      x: cur.getUint16(this.scratchPtr + 6, true),
      y: cur.getUint16(this.scratchPtr + 8, true),
      visible: cur.getUint8(this.scratchPtr + 11) !== 0,
    };
  }

  /**
   * Updates the render state and finds the writing row in the scrollback.
   *
   * When the cursor sits outside the terminal's viewport, the viewport moves to the bottom to find it.
   * With `track`, the running row width learns from the cursor.
   */
  private locateCursor(track: boolean): ScrollbarInfo {
    let sb = this.readScrollbar();
    this.api.ghostty_render_state_update(this.rs, this.term);
    let cur = this.readCursorState();
    if (!cur.inViewport) {
      this.moveViewport(SCROLL_BOTTOM, 0);
      sb = this.readScrollbar();
      this.api.ghostty_render_state_update(this.rs, this.term);
      cur = this.readCursorState();
      this.full = true;
    }
    if (cur.inViewport) {
      const line = sb.offset + cur.y;
      this.cursorLine = line;
      this.cursorCol = cur.x;
      if (!track) {
        return sb;
      }
      if (line === this.rowWidthLine + 1 && this.rowWidthLine >= 0) {
        this.rowWidth += (Math.max(1, this.rowWidthMax) - this.rowWidth) * ROW_WIDTH_WEIGHT;
      }
      if (line !== this.rowWidthLine) {
        this.rowWidthLine = line;
        this.rowWidthMax = cur.x;
      } else {
        this.rowWidthMax = Math.max(this.rowWidthMax, cur.x);
      }
    }
    return sb;
  }

  /**
   * The scroll position that keeps the writing row `spareRows` above the view's bottom edge and its inset.
   *
   * With `glide`, the position moves through the writing row as the row fills.
   * Without it, the position stays on whole rows.
   */
  private followGoal(): number {
    const rowHeight = this.metrics.height;
    if (!this.glide) {
      const rows = Math.max(0, this.cursorLine + 1 + this.spareRows - this.visibleRows);
      return rows * rowHeight + this.bottomInset;
    }
    const frac = Math.min(1, this.cursorCol / Math.max(8, this.rowWidth));
    const bottom = (this.cursorLine + 1 + this.spareRows + frac) * rowHeight + this.bottomInset;
    return Math.max(0, bottom - this.viewHeight);
  }

  /**
   * Sets the spacer height, so that the scroller reaches every row and the inset under the writing row.
   *
   * The spacer also stays tall enough for `scrollY`, where the view stays while its inset shrinks.
   */
  private sizeSpacer(totalRows: number, scrollY: number): void {
    const pads = this.padTop + this.padBottom;
    const rows = Math.max(totalRows, this.cursorLine + this.spareRows + 2);
    const height = Math.max(
      Math.ceil(rows * this.metrics.height + pads + this.bottomInset),
      Math.ceil(scrollY + this.viewHeight + pads),
    );
    if (height !== this.spacerHeight) {
      this.spacerHeight = height;
      this.spacer.style.height = `${height}px`;
    }
  }

  private frame(now: number): void {
    const dt = this.lastFrame > 0 ? Math.min(0.05, Math.max(0, (now - this.lastFrame) / 1000)) : 0;
    this.lastFrame = now;
    const rowHeight = this.metrics.height;
    let sb = this.locateCursor(true);

    let settling = false;
    if (this.following) {
      if (this.cursorLine < this.heldLine) {
        this.insetSlack = 0;
      }
      this.heldLine = this.cursorLine;
      const natural = this.followGoal();
      const goal = Math.max(natural, Math.min(this.followY, natural + this.insetSlack));
      this.insetSlack = goal - natural;
      if (!this.glide || this.jumpNext || goal < this.followY - this.viewHeight) {
        this.followY = goal;
      } else {
        this.followY += (goal - this.followY) * (1 - Math.exp(-dt / FOLLOW_TAU_S));
        if (Math.abs(goal - this.followY) < 0.05) {
          this.followY = goal;
        }
      }
      const lagCap = rowHeight * Math.max(0.5, this.spareRows - 0.5);
      if (goal - this.followY > lagCap) {
        this.followY = goal - lagCap;
      }
      this.jumpNext = false;
      settling = this.followY !== goal;
      this.placedY = Math.round(this.followY * this.dpr) / this.dpr;
      this.sizeSpacer(sb.total, this.placedY);
      this.scroller.scrollTop = this.placedY;
      this.placedScrollTop = this.scroller.scrollTop;
    } else {
      this.insetSlack = 0;
      this.sizeSpacer(sb.total, 0);
      this.placedY = this.scroller.scrollTop;
      this.followY = this.placedY;
    }

    const maxOffset = Math.max(0, sb.total - sb.len);
    const offset = Math.max(0, Math.min(maxOffset, Math.floor(this.placedY / rowHeight)));
    if (offset !== sb.offset) {
      this.moveViewport(SCROLL_DELTA, offset - sb.offset);
      sb = this.readScrollbar();
      this.full = true;
    }
    this.paint(this.full);
    this.full = false;

    this.canvasY = this.padTop + sb.offset * rowHeight - this.placedY;
    this.canvas.style.transform = `translate3d(${this.padLeft}px, ${this.canvasY}px, 0)`;
    this.updateScrollbarUi();
    if (settling) {
      this.wake();
    }
  }

  private updateScrollbarUi(): void {
    const clientH = this.scroller.clientHeight;
    const scrollH = this.scroller.scrollHeight;
    const max = scrollH - clientH;
    const content = (this.cursorLine + 1) * this.metrics.height;
    if (max <= 0 || content <= this.viewHeight) {
      this.scrollTrack.style.opacity = "0";
    } else {
      this.scrollTrack.style.opacity = "1";
      const thumbFrac = Math.max(0.08, Math.min(1, clientH / Math.max(1, scrollH)));
      const topFrac = (this.placedY / max) * (1 - thumbFrac);
      this.scrollThumb.style.height = `${(thumbFrac * 100).toFixed(2)}%`;
      this.scrollThumb.style.top = `${(topFrac * 100).toFixed(2)}%`;
    }
    this.scrollTrack.dataset["live"] = String(this.following);

    let label = "";
    if (!this.following) {
      const away = this.awayLine ?? this.cursorLine;
      const fresh = this.cursorLine - away;
      const lastShown = Math.floor((this.placedY + clientH) / this.metrics.height) - 1;
      label =
        fresh > 0 && lastShown <= away
          ? `${fresh} new ${fresh === 1 ? "line" : "lines"} ↓`
          : "Jump to bottom ↓";
    }
    if (label !== this.pillText) {
      this.pillText = label;
      this.jumpLiveBtn.textContent = label;
      this.jumpLiveBtn.classList.toggle("hidden", label === "");
    }
  }

  /** Paints the rows the render state marks dirty, or every row. */
  private paint(forceFull: boolean): void {
    const api = this.api;
    api.ghostty_render_state_update(this.rs, this.term);
    api.ghostty_render_state_get(this.rs, RS_DATA_DIRTY, this.scratchPtr);
    const dirtyState = new DataView(api.memory.buffer).getInt32(this.scratchPtr, true);
    if (!forceFull && dirtyState === RS_DIRTY_FALSE) {
      return;
    }
    const repaintAll = forceFull || dirtyState === RS_DIRTY_FULL;

    const cursor = this.readCursorState();
    const cursorX = cursor.x;
    const prevCursorRow = this.lastCursorRow;
    const nextCursorRow = cursor.inViewport && cursor.visible ? cursor.y : -1;
    this.lastCursorRow = nextCursorRow;
    this.lastCursorCol = cursorX;
    const lift = this.colours;
    const plainBg = this.bgRgb;

    const ctx = this.ctx;
    const cellW = this.metrics.width;
    const cellH = this.metrics.height;
    const ascent = this.metrics.ascent;
    const rowWidthPx = Math.ceil(this.cols * cellW);

    if (repaintAll) {
      ctx.clearRect(0, 0, rowWidthPx + 4, Math.ceil(this.rows * cellH) + 4);
    }

    new DataView(api.memory.buffer).setUint32(this.handleBufPtr, this.rowIt, true);
    api.ghostty_render_state_get(this.rs, RS_DATA_ROW_ITERATOR, this.handleBufPtr);

    let rowIdx = 0;
    while (api.ghostty_render_state_row_iterator_next(this.rowIt) !== 0) {
      api.ghostty_render_state_row_get(this.rowIt, RS_ROW_VIEWPORT_Y, this.scratchPtr);
      const yRow = new DataView(api.memory.buffer).getInt32(this.scratchPtr, true);
      const drawRow = yRow >= 0 && yRow < this.rows ? yRow : rowIdx;
      rowIdx += 1;

      api.ghostty_render_state_row_get(this.rowIt, RS_ROW_DIRTY, this.scratchPtr);
      const rowDirty = new Uint8Array(api.memory.buffer)[this.scratchPtr] !== 0;
      const cursorTouched = drawRow === prevCursorRow || drawRow === nextCursorRow;

      if (!repaintAll && !rowDirty && !cursorTouched) {
        continue;
      }

      const rowY = drawRow * cellH;
      if (!repaintAll) {
        ctx.clearRect(0, rowY, rowWidthPx + 4, cellH);
      }

      new DataView(api.memory.buffer).setUint32(this.handleBufPtr, this.rowCells, true);
      api.ghostty_render_state_row_get(this.rowIt, RS_ROW_CELLS, this.handleBufPtr);

      let col = 0;
      let lastFont = "";

      while (api.ghostty_render_state_row_cells_next(this.rowCells) !== 0) {
        // Read wide-character bits directly from packed u64 GhosttyCell
        // (bits 42..43 => high u32 bits 10..11) to avoid BigInt & extra FFI calls.
        api.ghostty_render_state_row_cells_get(this.rowCells, RS_CELL_RAW, this.cellRawPtr);
        const hi32 = new DataView(api.memory.buffer).getUint32(this.cellRawPtr + 4, true);
        const wideKind = (hi32 >>> 10) & 0x3;
        if (wideKind === CELL_WIDE_SPACER_TAIL) {
          col += 1;
          continue;
        }
        const spanCols = wideKind === CELL_WIDE_WIDE ? 2 : 1;

        // Read style flags (offset 12 in 16-byte GhosttyStyle).
        api.ghostty_render_state_row_cells_get(this.rowCells, RS_CELL_STYLE, this.stylePtr);
        const flags = new DataView(api.memory.buffer).getUint16(this.stylePtr + 12, true);
        const bold = (flags & STYLE_FLAG_BOLD) !== 0;
        const italic = (flags & STYLE_FLAG_ITALIC) !== 0;
        const faint = (flags & STYLE_FLAG_FAINT) !== 0;
        const inverse = (flags & STYLE_FLAG_INVERSE) !== 0;
        const invisible = (flags & STYLE_FLAG_INVISIBLE) !== 0;
        const strike = (flags & STYLE_FLAG_STRIKETHROUGH) !== 0;
        const underline = (flags & STYLE_FLAG_UNDERLINE_MASK) !== 0;

        // Resolve fg/bg RGB.
        const hasFg =
          api.ghostty_render_state_row_cells_get(this.rowCells, RS_CELL_FG_COLOR, this.fgPtr) ===
          GHOSTTY_SUCCESS;
        const hasBg =
          api.ghostty_render_state_row_cells_get(this.rowCells, RS_CELL_BG_COLOR, this.bgPtr) ===
          GHOSTTY_SUCCESS;
        const memU8 = new Uint8Array(api.memory.buffer);
        let fr = hasFg ? (memU8[this.fgPtr] ?? this.fgRgb.r) : this.fgRgb.r;
        let fg = hasFg ? (memU8[this.fgPtr + 1] ?? this.fgRgb.g) : this.fgRgb.g;
        let fb = hasFg ? (memU8[this.fgPtr + 2] ?? this.fgRgb.b) : this.fgRgb.b;

        let drawBg = hasBg;
        let br = hasBg ? (memU8[this.bgPtr] ?? this.bgRgb.r) : this.bgRgb.r;
        let bg = hasBg ? (memU8[this.bgPtr + 1] ?? this.bgRgb.g) : this.bgRgb.g;
        let bb = hasBg ? (memU8[this.bgPtr + 2] ?? this.bgRgb.b) : this.bgRgb.b;

        if (inverse) {
          const tr = fr;
          const tg = fg;
          const tb = fb;
          fr = br;
          fg = bg;
          fb = bb;
          br = tr;
          bg = tg;
          bb = tb;
          drawBg = true;
        }

        const x = col * cellW;
        const w = spanCols * cellW;

        if (drawBg && !inverse && br === plainBg.r && bg === plainBg.g && bb === plainBg.b) {
          drawBg = false;
        }
        if (drawBg) {
          ctx.fillStyle = rgbCss(br, bg, bb);
          ctx.fillRect(x, rowY, Math.ceil(w), cellH);
        }

        // Decode UTF-8 grapheme cluster for this cell.
        const dvG = new DataView(api.memory.buffer);
        dvG.setUint32(this.gbufPtr, this.utf8Ptr, true);
        dvG.setUint32(this.gbufPtr + 4, 64, true);
        dvG.setUint32(this.gbufPtr + 8, 0, true);
        const grc = api.ghostty_render_state_row_cells_get(
          this.rowCells,
          RS_CELL_GRAPHEMES_UTF8,
          this.gbufPtr,
        );
        const glen = new DataView(api.memory.buffer).getUint32(this.gbufPtr + 8, true);

        if (!invisible && grc === GHOSTTY_SUCCESS && glen > 0) {
          const glyph = decoder.decode(new Uint8Array(api.memory.buffer, this.utf8Ptr, glen));
          if (glyph !== " ") {
            const fontSpec = `${italic ? "italic " : ""}${bold ? "600 " : "400 "}${this.cell.fontSize}px ${this.fontBase}`;
            if (fontSpec !== lastFont) {
              ctx.font = fontSpec;
              lastFont = fontSpec;
            }
            ctx.fillStyle = lift && !inverse ? lift.css(fr, fg, fb) : rgbCss(fr, fg, fb);
            ctx.globalAlpha = faint ? 0.55 : 1;
            ctx.fillText(glyph, x, rowY + ascent);
            ctx.globalAlpha = 1;
          }
        }

        if (underline) {
          ctx.fillStyle = rgbCss(fr, fg, fb);
          ctx.fillRect(x, rowY + ascent + 2, Math.ceil(w), 1);
        }
        if (strike) {
          ctx.fillStyle = rgbCss(fr, fg, fb);
          ctx.fillRect(x, rowY + Math.round(cellH * 0.52), Math.ceil(w), 1);
        }

        col += spanCols;
      }

      // Draw crisp amber cursor bar/block on the active cursor row.
      if (drawRow === nextCursorRow && cursorX < this.cols) {
        const cx = cursorX * cellW;
        ctx.fillStyle = `rgb(${this.cursorRgb.r} ${this.cursorRgb.g} ${this.cursorRgb.b} / 0.85)`;
        ctx.fillRect(cx, rowY + 2, Math.max(2, Math.round(cellW * 0.22)), cellH - 4);
      }
    }

    api.ghostty_render_state_clean(this.rs);
  }

  focus(): void {
    this.scroller.focus();
  }

  dispose(): void {
    this.cancelFrame?.();
    this.cancelFrame = null;
    for (const fn of this.cleanupFns) {
      fn();
    }
    this.cleanupFns.length = 0;

    const api = this.api;
    api.ghostty_render_state_row_cells_free(this.rowCells);
    api.ghostty_render_state_row_iterator_free(this.rowIt);
    api.ghostty_render_state_free(this.rs);
    api.ghostty_terminal_free(this.term);
    api.ghostty_wasm_free(this.scratchPtr, 64);
    api.ghostty_wasm_free(this.handleBufPtr, 8);
    api.ghostty_wasm_free(this.gbufPtr, 12);
    api.ghostty_wasm_free(this.utf8Ptr, 64);
    api.ghostty_wasm_free(this.scrollBufPtr, 24);
    api.ghostty_wasm_free(this.stylePtr, 16);
    api.ghostty_wasm_free(this.fgPtr, 4);
    api.ghostty_wasm_free(this.bgPtr, 4);
    api.ghostty_wasm_free(this.cellRawPtr, 16);
    this.host.replaceChildren();
  }
}
