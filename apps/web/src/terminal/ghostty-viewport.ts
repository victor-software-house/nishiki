import type {
  GhosttyTerminalScrollViewportTag as GhosttyScrollViewportTag,
  LibGhosttyVtExports,
  RgbColor,
} from "@victor-software-house/ghostty-wasm";
import {
  allocOpaqueHandle,
  extractGhosttyVtExports,
  GHOSTTY_STYLE_FLAG_BOLD,
  GHOSTTY_STYLE_FLAG_FAINT,
  GHOSTTY_STYLE_FLAG_INVERSE,
  GHOSTTY_STYLE_FLAG_INVISIBLE,
  GHOSTTY_STYLE_FLAG_ITALIC,
  GHOSTTY_STYLE_FLAG_STRIKETHROUGH,
  GHOSTTY_STYLE_UNDERLINE_MASK,
  GhosttyCellWide,
  GhosttyRenderStateData,
  GhosttyRenderStateDirty,
  GhosttyRenderStateRowCellsData,
  GhosttyRenderStateRowData,
  GhosttyResult,
  GhosttyRowData,
  GhosttyTerminalData,
  GhosttyTerminalOption,
  GhosttyTerminalScrollViewportTag,
  parseHexRgb,
} from "@victor-software-house/ghostty-wasm";
import ghosttyVtSmallWasmUrl from "@victor-software-house/ghostty-wasm/ghostty-vt-small.wasm?url";
import { requestFrame } from "@/stage/frame-clock";
import type { ColourLift } from "@/stage/look";
import type { CaretSample } from "@/stage/sparks";
import { followScrollTop } from "@/terminal/follow";

export interface ScrollbarInfo {
  readonly total: number;
  readonly offset: number;
  readonly len: number;
}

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

let cachedGhosttyPromise: Promise<LibGhosttyVtExports> | null = null;
let cachedGhosttyExports: LibGhosttyVtExports | null = null;

async function instantiateGhosttyWasm(): Promise<LibGhosttyVtExports> {
  const resp = await fetch(ghosttyVtSmallWasmUrl);
  if (!resp.ok) {
    throw new Error(`Failed to fetch ghostty-vt-small.wasm (HTTP ${resp.status})`);
  }
  const imports: WebAssembly.Imports = {
    env: {
      log: () => undefined,
    },
  };
  let result: WebAssembly.WebAssemblyInstantiatedSource;
  if (typeof WebAssembly.instantiateStreaming === "function") {
    try {
      result = await WebAssembly.instantiateStreaming(resp.clone(), imports);
    } catch {
      result = await WebAssembly.instantiate(await resp.arrayBuffer(), imports);
    }
  } else {
    result = await WebAssembly.instantiate(await resp.arrayBuffer(), imports);
  }
  const api = extractGhosttyVtExports(result.instance.exports);
  cachedGhosttyExports = api;
  return api;
}

export function ensureGhosttyReady(): Promise<void> {
  if (!cachedGhosttyPromise) {
    cachedGhosttyPromise = instantiateGhosttyWasm().catch((error_: unknown) => {
      cachedGhosttyPromise = null;
      throw error_;
    });
  }
  return cachedGhosttyPromise.then(() => undefined);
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

/** A boundary between two cells: a line of the scrollback and a column from 0 to the column count. */
/** A cell boundary on a scrollback line: `col` 0 is the left edge, `col` cols the right edge. */
interface GridEdge {
  readonly line: number;
  readonly col: number;
}

/** A pointer position: its nearest cell boundary, and the cell under it. */
interface GridPoint extends GridEdge {
  readonly cell: number;
}

/** The glyphs of one scrollback line, and whether it wraps onto the next. */
interface GlyphRow {
  readonly cells: ReadonlyArray<string>;
  readonly wrapped: boolean;
}

/** What a drag selects: cells, whole words or whole lines, as one, two or three clicks start it. */
type SelectUnit = "cell" | "word" | "line";

interface GridSelection {
  readonly anchor: GridPoint;
  readonly head: GridPoint;
  readonly unit: SelectUnit;
}

/** The selected span, from `start` up to `end`, both boundaries. */
interface GridSpan {
  readonly start: GridEdge;
  readonly end: GridEdge;
}

/** The characters that end a word for a double click, as Ghostty's `selection-word-chars` default. */
const WORD_BREAKS: ReadonlySet<string> = new Set([
  " ",
  "\t",
  "'",
  '"',
  "│",
  "`",
  "|",
  ":",
  ";",
  ",",
  "(",
  ")",
  "[",
  "]",
  "{",
  "}",
  "<",
  ">",
  "$",
]);
const SELECTION_FILL = "rgb(120 160 225 / 0.34)";
/** Presses this close in time and place count as one double or triple click; pointer events carry no click count. */
const MULTI_CLICK_MS = 400;
const MULTI_CLICK_PX = 4;

/** Whether the cell at `col` belongs to a word, for a double click; a wide glyph's spacer goes with its glyph. */
function wordCell(cells: ReadonlyArray<string>, col: number): boolean {
  const glyph = cells[col] ?? " ";
  return glyph === "" ? col > 0 && wordCell(cells, col - 1) : !WORD_BREAKS.has(glyph);
}

/** Whether a raw cell's high word marks a spacer: the second cell of a wide glyph, or the cell it skips at a line end. */
function spacer(hi32: number): boolean {
  const wide = (hi32 >>> 10) & 0x3;
  return wide === GhosttyCellWide.SPACER_TAIL || wide === GhosttyCellWide.SPACER_HEAD;
}

function pointIndex(point: GridEdge, cols: number): number {
  return point.line * (cols + 1) + point.col;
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
  private topInset = 0;
  private padBottom = 0;
  private padLeft = 0;
  private padRight = 0;
  private following = true;
  private jumpNext = true;
  private followY = 0;
  private placedY = 0;
  private placedScrollTop = -1;
  private spacerRows = -1;
  private cursorLine = 0;
  private cursorCol = 0;
  private rowWidth = 40;
  private rowWidthLine = -1;
  private rowWidthMax = 0;
  private awayLine: number | null = null;
  private pillText = "";
  private canvasY = 0;
  /** The scrollback line of the first row the canvas shows. */
  private shownOffset = 0;
  private lastCursorRow = -1;
  private lastCursorCol = 0;
  private lastFrame = 0;
  private full = true;
  private cancelFrame: (() => void) | null = null;
  private refitSoon: () => void = () => undefined;
  private selection: GridSelection | null = null;
  private span: GridSpan | null = null;
  private selecting = false;
  private dragX = 0;
  private dragY = 0;
  private dragEdge = 0;
  /** Set when the top band shrinks: the view then stays put until the stream reaches it. */
  private holdFollow = false;
  /** Set once the stream has written its last byte, until it runs again. */
  private ended = false;
  /**
   * The follow goal of the last frame of a hold, null before its first frame.
   *
   * A goal that falls while the view stays put ends the hold.
   * The shrink that starts a hold lowers the goal too, so the first frame only records it.
   */
  private heldGoal: number | null = null;
  private readonly wordRows = new Map<number, ReadonlyArray<string>>();

  cols = 0;
  rows = 0;

  constructor(host: HTMLElement, opts: GhosttyHostOptions) {
    const api = cachedGhosttyExports;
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
      api.ghostty_terminal_set(
        this.term,
        GhosttyTerminalOption.SCROLLBACK_MAX_LINES,
        this.scratchPtr,
      );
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

    let lastPress = { at: -Infinity, x: 0, y: 0, count: 0 };
    const onSelectDown = (ev: PointerEvent) => {
      if (ev.button !== 0 || ev.pointerType === "touch") {
        return;
      }
      ev.preventDefault();
      this.scroller.focus({ preventScroll: true });
      const point = this.pointAt(ev.clientX, ev.clientY);
      const near =
        ev.timeStamp - lastPress.at < MULTI_CLICK_MS &&
        Math.hypot(ev.clientX - lastPress.x, ev.clientY - lastPress.y) < MULTI_CLICK_PX;
      const presses = near ? (lastPress.count % 3) + 1 : 1;
      lastPress = { at: ev.timeStamp, x: ev.clientX, y: ev.clientY, count: presses };
      const unit: SelectUnit = presses === 3 ? "line" : presses === 2 ? "word" : "cell";
      this.selecting = true;
      this.dragX = ev.clientX;
      this.dragY = ev.clientY;
      this.scroller.setPointerCapture(ev.pointerId);
      this.wordRows.clear();
      this.select({ anchor: point, head: point, unit });
    };
    const onSelectMove = (ev: PointerEvent) => {
      if (!this.selecting || !this.selection) {
        return;
      }
      this.dragX = ev.clientX;
      this.dragY = ev.clientY;
      this.dragFrom();
    };
    const onSelectUp = (ev: PointerEvent) => {
      if (!this.selecting) {
        return;
      }
      this.selecting = false;
      this.dragEdge = 0;
      if (this.scroller.hasPointerCapture(ev.pointerId)) {
        this.scroller.releasePointerCapture(ev.pointerId);
      }
      const sel = this.selection;
      if (
        sel?.unit === "cell" &&
        pointIndex(sel.anchor, this.cols) === pointIndex(sel.head, this.cols)
      ) {
        this.select(null);
      }
    };
    const onCopyKey = (ev: KeyboardEvent) => {
      const copy = (ev.metaKey && ev.key === "c") || (ev.ctrlKey && ev.shiftKey && ev.key === "C");
      if (!copy || !this.span) {
        return;
      }
      ev.preventDefault();
      void navigator.clipboard.writeText(this.selectedText());
    };
    this.scroller.addEventListener("pointerdown", onSelectDown);
    this.scroller.addEventListener("pointermove", onSelectMove);
    this.scroller.addEventListener("pointerup", onSelectUp);
    this.scroller.addEventListener("pointercancel", onSelectUp);
    this.scroller.addEventListener("keydown", onCopyKey);
    this.cleanupFns.push(() => {
      this.scroller.removeEventListener("pointerdown", onSelectDown);
      this.scroller.removeEventListener("pointermove", onSelectMove);
      this.scroller.removeEventListener("pointerup", onSelectUp);
      this.scroller.removeEventListener("pointercancel", onSelectUp);
      this.scroller.removeEventListener("keydown", onCopyKey);
    });

    if (opts.onData) {
      const sendData = opts.onData;
      const onKeyDown = (ev: KeyboardEvent) => {
        if (ev.defaultPrevented) {
          return;
        }
        const seq = keyEventToVt(ev);
        if (seq !== null) {
          ev.preventDefault();
          this.select(null);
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
        this.wordRows.clear();
        this.holdFollow = false;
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

  /**
   * The rows the canvas draws.
   *
   * Without `glide`, the terminal has only the rows the view shows whole.
   * The canvas then has one more, for the row a scroll position between rows cuts at the bottom.
   */
  private paintRows(): number {
    return this.glide ? this.rows : this.rows + 1;
  }

  private sizeCanvas(): void {
    const cssW = Math.ceil(this.cols * this.metrics.width);
    const cssH = Math.ceil(this.paintRows() * this.metrics.height);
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
    this.api.ghostty_terminal_set(
      this.term,
      GhosttyTerminalOption.COLOR_FOREGROUND,
      this.scratchPtr,
    );

    u8[this.scratchPtr] = this.bgRgb.r;
    u8[this.scratchPtr + 1] = this.bgRgb.g;
    u8[this.scratchPtr + 2] = this.bgRgb.b;
    this.api.ghostty_terminal_set(
      this.term,
      GhosttyTerminalOption.COLOR_BACKGROUND,
      this.scratchPtr,
    );

    u8[this.scratchPtr] = this.cursorRgb.r;
    u8[this.scratchPtr + 1] = this.cursorRgb.g;
    u8[this.scratchPtr + 2] = this.cursorRgb.b;
    this.api.ghostty_terminal_set(this.term, GhosttyTerminalOption.COLOR_CURSOR, this.scratchPtr);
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
   * Marks the stream as ended or running again.
   *
   * An ended stream keeps no empty rows below its last row, so the view glides down to close them.
   */
  setEnded(ended: boolean): void {
    if (ended === this.ended) {
      return;
    }
    this.ended = ended;
    this.wake();
  }

  /** The writing row from which the view starts to scroll while it follows. */
  steadyLine(): number {
    return Math.max(0, Math.floor(this.viewHeight / this.metrics.height) - 1 - this.spareRows);
  }

  readScrollbar(): ScrollbarInfo {
    this.api.ghostty_terminal_get(this.term, GhosttyTerminalData.SCROLLBAR, this.scratchPtr);
    const dv = new DataView(this.api.memory.buffer);
    const total = Number(dv.getBigUint64(this.scratchPtr, true));
    const offset = Number(dv.getBigUint64(this.scratchPtr + 8, true));
    const len = Number(dv.getBigUint64(this.scratchPtr + 16, true));
    return { total, offset, len };
  }

  /**
   * Hides a band of this many pixels at the top of the view, as a clip over it does.
   *
   * The first row then starts under the band, and the rows move with its edge.
   *
   * - Growing, the band pushes the writing row down, and the next frames scroll it back.
   * - Shrinking, it leaves room below the writing row for the stream to fill.
   * - In a view scrolled back, a scroll the last frame missed is kept.
   */
  setTopInset(px: number): void {
    const inset = Math.round(Math.max(0, px) * this.dpr) / this.dpr;
    if (inset === this.topInset) {
      return;
    }
    if (inset < this.topInset) {
      this.holdFollow = true;
      this.heldGoal = null;
    }
    this.topInset = inset;
    if (this.spacerRows < 0) {
      return;
    }
    if (!this.following) {
      this.placedY = this.scroller.scrollTop;
      this.followY = this.placedY;
    }
    this.sizeSpacer();
    this.scroller.scrollTop = this.placedY;
    this.placedScrollTop = this.scroller.scrollTop;
    this.placeCanvas();
    this.wake();
  }

  /**
   * Moves the canvas to the scroll position and the top band.
   *
   * A band change places it at once, in the same frame as the band, so the rows never trail the band's edge.
   */
  private placeCanvas(): void {
    this.canvasY =
      this.padTop + this.topInset + this.shownOffset * this.metrics.height - this.placedY;
    this.canvas.style.transform = `translate3d(${this.padLeft}px, ${this.canvasY}px, 0)`;
  }

  /** Sizes the spacer to the scrollback, and never shorter than the scroll position the view holds. */
  private sizeSpacer(): void {
    const rows =
      this.spacerRows * this.metrics.height + this.padTop + this.topInset + this.padBottom;
    const held = this.placedY + this.scroller.clientHeight;
    this.spacer.style.height = `${Math.max(rows, held)}px`;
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
    this.wordRows.clear();
    this.wake();
  }

  private wake(): void {
    this.cancelFrame ??= requestFrame("scroll", this.onFrame);
  }

  private readonly onFrame = (now: number): void => {
    this.cancelFrame = null;
    this.frame(now);
  };

  private moveViewport(kind: GhosttyScrollViewportTag, delta: number): void {
    const dv = new DataView(this.api.memory.buffer);
    dv.setInt32(this.scrollBufPtr, kind, true);
    dv.setInt32(this.scrollBufPtr + 8, delta, true);
    this.api.ghostty_terminal_scroll_viewport(this.term, this.scrollBufPtr);
  }

  private readCursorState(): CursorState {
    const dv = new DataView(this.api.memory.buffer);
    dv.setUint32(this.scratchPtr, 20, true);
    this.api.ghostty_render_state_get(this.rs, GhosttyRenderStateData.CURSOR, this.scratchPtr);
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
      this.moveViewport(GhosttyTerminalScrollViewportTag.BOTTOM, 0);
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

  /** The scroll position the view follows, from {@link followScrollTop}. */
  private followGoal(): number {
    return followScrollTop({
      rowHeight: this.metrics.height,
      cursorLine: this.cursorLine,
      cursorCol: this.cursorCol,
      rowWidth: this.rowWidth,
      spareRows: this.spareRows,
      ended: this.ended,
      glide: this.glide,
      topInset: this.topInset,
      viewHeight: this.viewHeight,
      visibleRows: this.visibleRows,
    });
  }

  private frame(now: number): void {
    const dt = this.lastFrame > 0 ? Math.min(0.05, Math.max(0, (now - this.lastFrame) / 1000)) : 0;
    this.lastFrame = now;
    const rowHeight = this.metrics.height;
    let sb = this.locateCursor(true);

    const spacerRows = Math.max(sb.total, this.cursorLine + this.spareRows + 2);
    if (spacerRows !== this.spacerRows) {
      this.spacerRows = spacerRows;
      this.sizeSpacer();
    }

    let settling = false;
    if (this.following) {
      const goal = this.followGoal();
      if (!this.glide || this.jumpNext || goal < this.followY - this.viewHeight) {
        this.followY = goal;
      } else if (goal > this.followY || !this.holdFollow) {
        this.followY += (goal - this.followY) * (1 - Math.exp(-dt / FOLLOW_TAU_S));
        if (Math.abs(goal - this.followY) < 0.05) {
          this.followY = goal;
        }
      }
      if (goal >= this.followY - 0.05 || (this.heldGoal !== null && goal < this.heldGoal - 0.5)) {
        this.holdFollow = false;
      }
      this.heldGoal = goal;
      const lagCap = rowHeight * Math.max(0.5, this.spareRows - 0.5);
      if (goal - this.followY > lagCap) {
        this.followY = goal - lagCap;
      }
      this.jumpNext = false;
      settling = this.followY !== goal && !(this.holdFollow && goal < this.followY);
      this.placedY = Math.round(this.followY * this.dpr) / this.dpr;
      this.scroller.scrollTop = this.placedY;
      this.placedScrollTop = this.scroller.scrollTop;
    } else {
      this.placedY = this.scroller.scrollTop;
      this.followY = this.placedY;
    }

    const maxOffset = Math.max(0, sb.total - sb.len);
    const offset = Math.max(0, Math.min(maxOffset, Math.floor(this.placedY / rowHeight)));
    if (offset !== sb.offset) {
      this.moveViewport(GhosttyTerminalScrollViewportTag.DELTA, offset - sb.offset);
      sb = this.readScrollbar();
      this.full = true;
    }
    this.paint(this.full, sb.offset);
    this.full = false;
    const cut = this.placedY - offset * rowHeight > 0.5;
    if (!this.glide && cut && sb.offset < maxOffset) {
      this.paintRowBelow(sb.offset);
    }
    if (this.selecting && this.dragEdge !== 0) {
      this.scroller.scrollTop += this.dragEdge * rowHeight * 0.5;
      this.dragFrom();
      settling = true;
    }

    this.shownOffset = sb.offset;
    this.placeCanvas();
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

  /**
   * Paints the rows the render state marks dirty, or every row.
   *
   * `offset` is the scrollback line of the terminal's first viewport row, so the selection lands on its lines.
   */
  private paint(forceFull: boolean, offset: number): void {
    const api = this.api;
    api.ghostty_render_state_update(this.rs, this.term);
    api.ghostty_render_state_get(this.rs, GhosttyRenderStateData.DIRTY, this.scratchPtr);
    const dirtyState = new DataView(api.memory.buffer).getInt32(this.scratchPtr, true);
    if (!forceFull && dirtyState === GhosttyRenderStateDirty.FALSE) {
      return;
    }
    const repaintAll = forceFull || dirtyState === GhosttyRenderStateDirty.FULL;

    const cursor = this.readCursorState();
    const cursorX = cursor.x;
    const prevCursorRow = this.lastCursorRow;
    const nextCursorRow = cursor.inViewport && cursor.visible ? cursor.y : -1;
    this.lastCursorRow = nextCursorRow;
    this.lastCursorCol = cursorX;

    const ctx = this.ctx;
    const cellW = this.metrics.width;
    const cellH = this.metrics.height;
    const rowWidthPx = Math.ceil(this.cols * cellW);

    if (repaintAll) {
      ctx.clearRect(0, 0, rowWidthPx + 4, Math.ceil(this.paintRows() * cellH) + 4);
    }

    new DataView(api.memory.buffer).setUint32(this.handleBufPtr, this.rowIt, true);
    api.ghostty_render_state_get(this.rs, GhosttyRenderStateData.ROW_ITERATOR, this.handleBufPtr);

    let rowIdx = 0;
    while (api.ghostty_render_state_row_iterator_next(this.rowIt) !== 0) {
      api.ghostty_render_state_row_get(
        this.rowIt,
        GhosttyRenderStateRowData.VIEWPORT_Y,
        this.scratchPtr,
      );
      const yRow = new DataView(api.memory.buffer).getInt32(this.scratchPtr, true);
      const drawRow = yRow >= 0 && yRow < this.rows ? yRow : rowIdx;
      rowIdx += 1;

      api.ghostty_render_state_row_get(
        this.rowIt,
        GhosttyRenderStateRowData.DIRTY,
        this.scratchPtr,
      );
      const rowDirty = new Uint8Array(api.memory.buffer)[this.scratchPtr] !== 0;
      const cursorTouched = drawRow === prevCursorRow || drawRow === nextCursorRow;

      if (!repaintAll && !rowDirty && !cursorTouched) {
        continue;
      }

      const rowY = drawRow * cellH;
      if (!repaintAll) {
        ctx.clearRect(0, rowY, rowWidthPx + 4, cellH);
      }
      this.paintCells(rowY);
      this.paintSelection(offset + drawRow, rowY);

      if (drawRow === nextCursorRow && cursorX < this.cols) {
        const cx = cursorX * cellW;
        ctx.fillStyle = `rgb(${this.cursorRgb.r} ${this.cursorRgb.g} ${this.cursorRgb.b} / 0.85)`;
        ctx.fillRect(cx, rowY + 2, Math.max(2, Math.round(cellW * 0.22)), cellH - 4);
      }
    }

    api.ghostty_render_state_clean(this.rs);
  }

  /**
   * Paints the line under the terminal's last viewport row into the canvas row below it.
   *
   * The viewport moves down a line to read it, then back.
   * The next frame repaints every row, because the move marks them dirty.
   */
  private paintRowBelow(offset: number): void {
    const api = this.api;
    const cellH = this.metrics.height;
    const rowY = this.rows * cellH;
    this.moveViewport(GhosttyTerminalScrollViewportTag.DELTA, 1);
    api.ghostty_render_state_update(this.rs, this.term);
    new DataView(api.memory.buffer).setUint32(this.handleBufPtr, this.rowIt, true);
    api.ghostty_render_state_get(this.rs, GhosttyRenderStateData.ROW_ITERATOR, this.handleBufPtr);
    let rowIdx = 0;
    while (api.ghostty_render_state_row_iterator_next(this.rowIt) !== 0) {
      rowIdx += 1;
      if (rowIdx < this.rows) {
        continue;
      }
      this.ctx.clearRect(0, rowY, Math.ceil(this.cols * this.metrics.width) + 4, cellH);
      this.paintCells(rowY);
      this.paintSelection(offset + this.rows, rowY);
    }
    this.moveViewport(GhosttyTerminalScrollViewportTag.DELTA, -1);
    api.ghostty_render_state_update(this.rs, this.term);
    api.ghostty_render_state_clean(this.rs);
    this.full = true;
  }

  /**
   * Paints the cells of the row iterator's current row at `rowY`.
   *
   * The wide-character kind comes from the packed u64 cell: bits 42 and 43, bits 10 and 11 of its high u32.
   * Reading it there avoids a BigInt and an extra call into the module.
   * The style flags sit at offset 12 of the 16-byte style.
   */
  private paintCells(rowY: number): void {
    const api = this.api;
    const ctx = this.ctx;
    const cellW = this.metrics.width;
    const cellH = this.metrics.height;
    const ascent = this.metrics.ascent;
    const lift = this.colours;
    const plainBg = this.bgRgb;

    new DataView(api.memory.buffer).setUint32(this.handleBufPtr, this.rowCells, true);
    api.ghostty_render_state_row_get(
      this.rowIt,
      GhosttyRenderStateRowData.CELLS,
      this.handleBufPtr,
    );

    let col = 0;
    let lastFont = "";

    while (api.ghostty_render_state_row_cells_next(this.rowCells) !== 0) {
      api.ghostty_render_state_row_cells_get(
        this.rowCells,
        GhosttyRenderStateRowCellsData.RAW,
        this.cellRawPtr,
      );
      const hi32 = new DataView(api.memory.buffer).getUint32(this.cellRawPtr + 4, true);
      const wideKind = (hi32 >>> 10) & 0x3;
      if (wideKind === GhosttyCellWide.SPACER_TAIL) {
        col += 1;
        continue;
      }
      const spanCols = wideKind === GhosttyCellWide.WIDE ? 2 : 1;

      api.ghostty_render_state_row_cells_get(
        this.rowCells,
        GhosttyRenderStateRowCellsData.STYLE,
        this.stylePtr,
      );
      const flags = new DataView(api.memory.buffer).getUint16(this.stylePtr + 12, true);
      const bold = (flags & GHOSTTY_STYLE_FLAG_BOLD) !== 0;
      const italic = (flags & GHOSTTY_STYLE_FLAG_ITALIC) !== 0;
      const faint = (flags & GHOSTTY_STYLE_FLAG_FAINT) !== 0;
      const inverse = (flags & GHOSTTY_STYLE_FLAG_INVERSE) !== 0;
      const invisible = (flags & GHOSTTY_STYLE_FLAG_INVISIBLE) !== 0;
      const strike = (flags & GHOSTTY_STYLE_FLAG_STRIKETHROUGH) !== 0;
      const underline = (flags & GHOSTTY_STYLE_UNDERLINE_MASK) !== 0;

      const hasFg =
        api.ghostty_render_state_row_cells_get(
          this.rowCells,
          GhosttyRenderStateRowCellsData.FG_COLOR,
          this.fgPtr,
        ) === GhosttyResult.SUCCESS;
      const hasBg =
        api.ghostty_render_state_row_cells_get(
          this.rowCells,
          GhosttyRenderStateRowCellsData.BG_COLOR,
          this.bgPtr,
        ) === GhosttyResult.SUCCESS;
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

      const glyph = invisible ? null : this.cellGlyph();
      if (glyph !== null && glyph !== " ") {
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
  }

  /** The grapheme cluster of the cell iterator's current cell, or null when it has none. */
  private cellGlyph(): string | null {
    const api = this.api;
    const dv = new DataView(api.memory.buffer);
    dv.setUint32(this.gbufPtr, this.utf8Ptr, true);
    dv.setUint32(this.gbufPtr + 4, 64, true);
    dv.setUint32(this.gbufPtr + 8, 0, true);
    const rc = api.ghostty_render_state_row_cells_get(
      this.rowCells,
      GhosttyRenderStateRowCellsData.GRAPHEMES_UTF8,
      this.gbufPtr,
    );
    const len = new DataView(api.memory.buffer).getUint32(this.gbufPtr + 8, true);
    if (rc !== GhosttyResult.SUCCESS || len === 0) {
      return null;
    }
    return decoder.decode(new Uint8Array(api.memory.buffer, this.utf8Ptr, len));
  }

  /** Fills the selected columns of scrollback line `line`, drawn at `rowY`. */
  private paintSelection(line: number, rowY: number): void {
    const span = this.span;
    if (!span || line < span.start.line || line > span.end.line) {
      return;
    }
    const from = line === span.start.line ? span.start.col : 0;
    const to = line === span.end.line ? span.end.col : this.cols;
    if (to <= from) {
      return;
    }
    const cellW = this.metrics.width;
    this.ctx.fillStyle = SELECTION_FILL;
    this.ctx.fillRect(from * cellW, rowY, (to - from) * cellW, this.metrics.height);
  }

  /** The cell boundary and the cell under a point on the screen, in scrollback lines. */
  private pointAt(clientX: number, clientY: number): GridPoint {
    const rect = this.host.getBoundingClientRect();
    const rowHeight = this.metrics.height;
    const y = clientY - rect.top - this.padTop - this.topInset + this.scroller.scrollTop;
    const line = Math.max(0, Math.min(this.spacerRows - 1, Math.floor(y / rowHeight)));
    const x = (clientX - rect.left - this.padLeft) / this.metrics.width;
    return {
      line,
      col: Math.max(0, Math.min(this.cols, Math.round(x))),
      cell: Math.max(0, Math.min(this.cols - 1, Math.floor(x))),
    };
  }

  /** Moves the selection's free end to the pointer and scrolls when the pointer is past an edge. */
  private dragFrom(): void {
    const sel = this.selection;
    if (!sel) {
      return;
    }
    const rect = this.scroller.getBoundingClientRect();
    const top = rect.top + this.padTop + this.topInset;
    const bottom = rect.bottom - this.padBottom;
    this.dragEdge = this.dragY < top ? -1 : this.dragY > bottom ? 1 : 0;
    if (this.dragEdge !== 0) {
      this.wake();
    }
    const head = this.pointAt(this.dragX, this.dragY);
    if (head.line === sel.head.line && head.col === sel.head.col && head.cell === sel.head.cell) {
      return;
    }
    this.select({ ...sel, head });
  }

  private select(next: GridSelection | null): void {
    this.selection = next;
    this.span = next ? this.spanOf(next) : null;
    this.full = true;
    this.wake();
  }

  /** The span a selection covers, with words and lines grown to their edges. */
  private spanOf(sel: GridSelection): GridSpan {
    const anchorIndex = pointIndex(sel.anchor, this.cols);
    const headIndex = pointIndex(sel.head, this.cols);
    const forward =
      anchorIndex < headIndex || (anchorIndex === headIndex && sel.anchor.cell <= sel.head.cell);
    const first = forward ? sel.anchor : sel.head;
    const last = forward ? sel.head : sel.anchor;
    if (sel.unit === "line") {
      return { start: { line: first.line, col: 0 }, end: { line: last.line, col: this.cols } };
    }
    if (sel.unit === "cell") {
      return { start: first, end: last };
    }
    const firstCells = this.wordRow(first.line);
    const lastCells = last.line === first.line ? firstCells : this.wordRow(last.line);
    let startCol = first.cell;
    if (wordCell(firstCells, startCol)) {
      while (startCol > 0 && wordCell(firstCells, startCol - 1)) {
        startCol -= 1;
      }
    }
    let endCol = (last.line === first.line ? Math.max(last.cell, startCol) : last.cell) + 1;
    if (wordCell(lastCells, endCol - 1)) {
      while (endCol < this.cols && wordCell(lastCells, endCol)) {
        endCol += 1;
      }
    }
    return { start: { line: first.line, col: startCol }, end: { line: last.line, col: endCol } };
  }

  /**
   * The glyphs of one scrollback line, for growing a word selection.
   *
   * A drag reads each line once: the cache empties when the next selection starts.
   */
  private wordRow(line: number): ReadonlyArray<string> {
    const hit = this.wordRows.get(line);
    if (hit) {
      return hit;
    }
    const cells = this.readGlyphs(line, line)[0]?.cells ?? [];
    this.wordRows.set(line, cells);
    return cells;
  }

  /**
   * The glyph of every cell on scrollback lines `from` to `to`, and the wrap flag of each line.
   *
   * A wide character's second cell is an empty string.
   * The viewport moves to each block of lines to read it, then back.
   */
  private readGlyphs(from: number, to: number): Array<GlyphRow> {
    const api = this.api;
    const out: Array<GlyphRow> = [];
    const home = this.readScrollbar();
    const maxOffset = Math.max(0, home.total - home.len);
    let at = home.offset;
    for (let start = from; start <= to; start += Math.max(1, this.rows)) {
      const want = Math.max(0, Math.min(maxOffset, start));
      this.moveViewport(GhosttyTerminalScrollViewportTag.DELTA, want - at);
      at = want;
      api.ghostty_render_state_update(this.rs, this.term);
      new DataView(api.memory.buffer).setUint32(this.handleBufPtr, this.rowIt, true);
      api.ghostty_render_state_get(this.rs, GhosttyRenderStateData.ROW_ITERATOR, this.handleBufPtr);
      let rowIdx = 0;
      while (api.ghostty_render_state_row_iterator_next(this.rowIt) !== 0) {
        const line = at + rowIdx;
        rowIdx += 1;
        if (line < start || line > to || line - from !== out.length) {
          continue;
        }
        out.push(this.rowGlyphs());
      }
    }
    this.moveViewport(GhosttyTerminalScrollViewportTag.DELTA, home.offset - at);
    api.ghostty_render_state_update(this.rs, this.term);
    this.full = true;
    return out;
  }

  private rowGlyphs(): GlyphRow {
    const api = this.api;
    const cells: Array<string> = [];
    api.ghostty_render_state_row_get(this.rowIt, GhosttyRenderStateRowData.RAW, this.scratchPtr);
    const row = new DataView(api.memory.buffer).getBigUint64(this.scratchPtr, true);
    api.ghostty_row_get(row, GhosttyRowData.WRAP, this.scratchPtr);
    const wrapped = new DataView(api.memory.buffer).getUint8(this.scratchPtr) !== 0;
    new DataView(api.memory.buffer).setUint32(this.handleBufPtr, this.rowCells, true);
    api.ghostty_render_state_row_get(
      this.rowIt,
      GhosttyRenderStateRowData.CELLS,
      this.handleBufPtr,
    );
    while (api.ghostty_render_state_row_cells_next(this.rowCells) !== 0) {
      api.ghostty_render_state_row_cells_get(
        this.rowCells,
        GhosttyRenderStateRowCellsData.RAW,
        this.cellRawPtr,
      );
      const hi32 = new DataView(api.memory.buffer).getUint32(this.cellRawPtr + 4, true);
      cells.push(spacer(hi32) ? "" : (this.cellGlyph() ?? " "));
    }
    return { cells, wrapped };
  }

  /**
   * The selected text.
   *
   * Trailing blanks drop from each line that ends in a hard break.
   * A soft-wrapped line joins the next without a line break.
   */
  selectedText(): string {
    const span = this.span;
    if (!span) {
      return "";
    }
    const lines = this.readGlyphs(span.start.line, span.end.line);
    let text = "";
    for (const [i, { cells, wrapped }] of lines.entries()) {
      const line = span.start.line + i;
      const from = line === span.start.line ? span.start.col : 0;
      const to = line === span.end.line ? span.end.col : this.cols;
      const chunk = cells.slice(from, to).join("");
      if (line < span.end.line && wrapped) {
        text += chunk;
      } else {
        text += chunk.trimEnd();
      }
      if (line < span.end.line && !wrapped) {
        text += "\n";
      }
    }
    return text;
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
