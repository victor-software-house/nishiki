import type {
  GhosttyTerminalScrollViewportTag as GhosttyScrollViewportTag,
  LibGhosttyVtExports,
  RgbColor,
} from "@victor-software-house/ghostty-wasm/abi";
import {
  allocOpaqueHandle,
  GhosttyRenderStateData,
  GhosttyRenderStateDirty,
  GhosttyRenderStateRowCellsData,
  GhosttyRenderStateRowData,
  GhosttyRowData,
  GhosttyTerminalData,
  GhosttyTerminalOption,
  GhosttyTerminalScrollViewportTag,
  parseHexRgb,
} from "@victor-software-house/ghostty-wasm/abi";
import { requestFrame } from "@/stage/frame-clock";
import type { ColourLift } from "@/stage/look";
import type { CaretSample } from "@/stage/sparks";
import type { WasmPaintBuffers } from "@/terminal/canvas-painter";
import { paintRowCells, paintRowSelection, readCellGlyph } from "@/terminal/canvas-painter";
import { followScrollTop } from "@/terminal/follow";
import { ensureGhosttyReady, getGhosttyExportsSync } from "@/terminal/ghostty-loader";
import type { CellMetrics, CellStyle, GridSize, ThemePalette } from "@/terminal/palettes";
import {
  buildAnsi256Palette,
  CURSOR_HEX,
  DEFAULT_CELL,
  getTermFont,
  measureCell,
  registerThemePalettes,
  resolvePalette,
  THEME_PALETTES,
} from "@/terminal/palettes";
import type {
  GlyphRow,
  GridPoint,
  GridSelection,
  GridSpan,
  SelectUnit,
} from "@/terminal/selection";
import {
  computeSelectionSpan,
  formatSelectedText,
  MULTI_CLICK_MS,
  MULTI_CLICK_PX,
  pointIndex,
  spacer,
} from "@/terminal/selection";
import { keyEventToVt } from "@/terminal/vt-keys";

export type { CellMetrics, CellStyle, GridSize, ThemePalette };
export { ensureGhosttyReady, measureCell, registerThemePalettes, resolvePalette, THEME_PALETTES };

export interface ScrollbarInfo {
  readonly total: number;
  readonly offset: number;
  readonly len: number;
}

const defaultCell = (): CellStyle => DEFAULT_CELL;

const encoder = new TextEncoder();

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
  private readonly blitCanvas: HTMLCanvasElement;
  private readonly blitCtx: CanvasRenderingContext2D | null;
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
  private readonly palettePtr: number;
  private readonly paintBuffers: WasmPaintBuffers;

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
  private maxOffset = 0;
  private contentDirty = true;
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
  /** Final scrollback row of the stream when known, capping spare rows at the document end. */
  private finalLine: number | null = null;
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
    const api = getGhosttyExportsSync();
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
    this.palettePtr = api.ghostty_wasm_alloc(256 * 3);
    this.paintBuffers = {
      rowIt: this.rowIt,
      rowCells: this.rowCells,
      handleBufPtr: this.handleBufPtr,
      cellRawPtr: this.cellRawPtr,
      stylePtr: this.stylePtr,
      fgPtr: this.fgPtr,
      bgPtr: this.bgPtr,
      gbufPtr: this.gbufPtr,
      utf8Ptr: this.utf8Ptr,
    };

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
    this.blitCanvas = document.createElement("canvas");
    this.blitCtx = this.blitCanvas.getContext("2d");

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
      if (!this.following && !this.selecting && !this.contentDirty && !this.full && this.glide) {
        const rowHeight = this.metrics.height;
        const offset = Math.max(0, Math.min(this.maxOffset, Math.floor(top / rowHeight)));
        if (offset === this.shownOffset) {
          this.placedY = top;
          this.followY = top;
          this.placeCanvas();
          this.updateScrollbarUi();
          return;
        }
      }
      this.wake();
    };
    this.scroller.addEventListener("scroll", onScroll, { passive: true });
    const onWheel = (ev: WheelEvent) => {
      if (ev.ctrlKey || Math.abs(ev.deltaX) > Math.abs(ev.deltaY) || ev.deltaY === 0) {
        return;
      }
      const max = this.scroller.scrollHeight - this.scroller.clientHeight;
      if (max <= 0) {
        return;
      }
      const cur = this.scroller.scrollTop;
      const canUp = ev.deltaY < 0 && cur > 0;
      const canDown = ev.deltaY > 0 && !this.following && cur < max - 1;
      if (!canUp && !canDown) {
        return;
      }
      ev.preventDefault();
      ev.stopPropagation();
      const rowHeight = this.metrics.height;
      // Ghostty / VS Code / a-tui scroll feel: 3 rows per discrete wheel notch,
      // 2.5x pixel multiplier on trackpad scrolling.
      const stepPx =
        ev.deltaMode === 1
          ? ev.deltaY * rowHeight * 3
          : ev.deltaMode === 2
            ? ev.deltaY * this.scroller.clientHeight
            : ev.deltaY * 2.5;
      const next = Math.max(0, Math.min(max, cur + stepPx));
      if (this.following && next < cur) {
        this.following = false;
        this.awayLine = this.cursorLine;
      } else if (!this.following && next >= max - 1) {
        this.following = true;
        this.awayLine = null;
      }
      this.scroller.scrollTop = next;
      const settled = this.scroller.scrollTop;
      this.placedScrollTop = settled;
      if (!this.following && !this.selecting && !this.contentDirty && !this.full && this.glide) {
        const offset = Math.max(0, Math.min(this.maxOffset, Math.floor(settled / rowHeight)));
        if (offset === this.shownOffset) {
          this.placedY = settled;
          this.followY = settled;
          this.placeCanvas();
          this.updateScrollbarUi();
          return;
        }
      }
      this.wake();
    };
    this.scroller.addEventListener("wheel", onWheel, { passive: false });
    this.cleanupFns.push(() => {
      this.scroller.removeEventListener("scroll", onScroll);
      this.scroller.removeEventListener("wheel", onWheel);
    });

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
        const before = {
          cols: this.cols,
          rows: this.rows,
          cellWidth: this.metrics.width,
          rowHeight: this.metrics.height,
        };
        this.cell = this.cellStyle();
        this.metrics = measureCell(this.cell);
        this.dpr = window.devicePixelRatio || 1;
        this.measureGrid();
        if (
          before.cols === this.cols &&
          before.rows === this.rows &&
          before.cellWidth === this.metrics.width &&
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
        this.contentDirty = true;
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
    let fontsCancelled = false;
    void document.fonts?.ready.then(() => {
      if (!fontsCancelled) {
        onResize();
      }
    });
    this.cleanupFns.push(() => {
      fontsCancelled = true;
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
    this.blitCanvas.width = this.canvas.width;
    this.blitCanvas.height = this.canvas.height;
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

    const ansi256 = buildAnsi256Palette(this.palette);
    new Uint8Array(this.api.memory.buffer, this.palettePtr, ansi256.length).set(ansi256);
    this.api.ghostty_terminal_set(this.term, GhosttyTerminalOption.COLOR_PALETTE, this.palettePtr);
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

  /** Sets the final scrollback row of the stream so following stops cleanly at the last row. */
  setFinalLine(line: number | null): void {
    if (line === this.finalLine) {
      return;
    }
    this.finalLine = line;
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
    this.contentDirty = true;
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
    this.contentDirty = true;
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
      finalLine: this.finalLine ?? undefined,
    });
  }

  private frame(now: number): void {
    const dt = this.lastFrame > 0 ? Math.min(0.05, Math.max(0, (now - this.lastFrame) / 1000)) : 0;
    this.lastFrame = now;
    const rowHeight = this.metrics.height;
    const wasContentDirty = this.contentDirty;
    let sb: ScrollbarInfo;
    if (wasContentDirty) {
      sb = this.locateCursor(true);
      this.contentDirty = false;
    } else {
      sb = this.readScrollbar();
    }

    const extra = this.ended ? 0 : this.spareRows;
    const targetLine =
      this.finalLine !== null
        ? Math.min(this.cursorLine + extra, this.finalLine)
        : this.cursorLine + extra;
    const spacerRows = Math.max(sb.total, targetLine + 1);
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
    this.maxOffset = maxOffset;
    const offset = Math.max(0, Math.min(maxOffset, Math.floor(this.placedY / rowHeight)));
    let scrollBlit: { readonly delta: number; readonly from: number; readonly to: number } | null =
      null;
    if (offset !== sb.offset) {
      const delta = offset - sb.offset;
      this.moveViewport(GhosttyTerminalScrollViewportTag.DELTA, delta);
      sb = this.readScrollbar();
      const rowPx = rowHeight * this.dpr;
      const canBlit =
        !this.full &&
        this.glide &&
        !wasContentDirty &&
        this.blitCtx !== null &&
        this.shownOffset === offset - delta &&
        Math.abs(delta) < this.rows &&
        Math.abs(rowPx - Math.round(rowPx)) < 1e-3;
      if (canBlit) {
        scrollBlit = this.shiftCanvasRows(delta);
      } else {
        this.full = true;
      }
    }
    if (this.full || wasContentDirty || scrollBlit !== null) {
      this.paint(this.full, sb.offset, scrollBlit);
      this.full = false;
    }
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

  /**
   * Shifts surviving rows inside the canvas when the viewport scrolls by fewer than `this.rows`.
   * Returns the exposed row slice `[from, to)` that still needs painting.
   */
  private shiftCanvasRows(delta: number): {
    readonly delta: number;
    readonly from: number;
    readonly to: number;
  } {
    const shift = Math.abs(delta);
    const keep = this.rows - shift;
    const rowPx = Math.round(this.metrics.height * this.dpr);
    const keepPx = keep * rowPx;
    const shiftPx = shift * rowPx;
    const cw = this.canvas.width;
    const srcY = delta > 0 ? shiftPx : 0;
    const dstY = delta > 0 ? 0 : shiftPx;
    const blitCtx = this.blitCtx;
    if (blitCtx) {
      blitCtx.globalCompositeOperation = "copy";
      blitCtx.drawImage(this.canvas, 0, srcY, cw, keepPx, 0, 0, cw, keepPx);
      const ctx = this.ctx;
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.globalCompositeOperation = "copy";
      ctx.drawImage(this.blitCanvas, 0, 0, cw, keepPx, 0, dstY, cw, keepPx);
      ctx.restore();
    }
    return delta > 0 ? { delta, from: keep, to: this.rows } : { delta, from: 0, to: shift };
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
  private paint(
    forceFull: boolean,
    offset: number,
    scrollBlit: { readonly delta: number; readonly from: number; readonly to: number } | null,
  ): void {
    const api = this.api;
    api.ghostty_render_state_update(this.rs, this.term);
    api.ghostty_render_state_get(this.rs, GhosttyRenderStateData.DIRTY, this.scratchPtr);
    const dirtyState = new DataView(api.memory.buffer).getInt32(this.scratchPtr, true);
    if (!forceFull && scrollBlit === null && dirtyState === GhosttyRenderStateDirty.FALSE) {
      return;
    }
    const repaintAll =
      scrollBlit === null && (forceFull || dirtyState === GhosttyRenderStateDirty.FULL);

    const cursor = this.readCursorState();
    const cursorX = cursor.x;
    const prevCursorRow = this.lastCursorRow;
    const nextCursorRow = cursor.inViewport && cursor.visible ? cursor.y : -1;
    this.lastCursorRow = nextCursorRow;
    this.lastCursorCol = cursorX;
    const shiftedPrevCursor =
      scrollBlit !== null && prevCursorRow >= 0 ? prevCursorRow - scrollBlit.delta : prevCursorRow;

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

      const cursorTouched = drawRow === shiftedPrevCursor || drawRow === nextCursorRow;
      let alreadyCleared = repaintAll;
      if (scrollBlit !== null) {
        const inExposed = drawRow >= scrollBlit.from && drawRow < scrollBlit.to;
        if (!inExposed && !cursorTouched) {
          continue;
        }
        alreadyCleared = inExposed;
      } else if (!repaintAll) {
        api.ghostty_render_state_row_get(
          this.rowIt,
          GhosttyRenderStateRowData.DIRTY,
          this.scratchPtr,
        );
        const rowDirty = new Uint8Array(api.memory.buffer)[this.scratchPtr] !== 0;
        if (!rowDirty && !cursorTouched) {
          continue;
        }
      }

      const rowY = drawRow * cellH;
      if (!alreadyCleared) {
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

  private paintCells(rowY: number): void {
    paintRowCells(
      {
        api: this.api,
        buffers: this.paintBuffers,
        ctx: this.ctx,
        metrics: this.metrics,
        cell: this.cell,
        fontBase: this.fontBase,
        fgRgb: this.fgRgb,
        bgRgb: this.bgRgb,
        colours: this.colours,
      },
      rowY,
    );
  }

  private cellGlyph(): string | null {
    return readCellGlyph(this.api, this.paintBuffers);
  }

  /** Fills the selected columns of scrollback line `line`, drawn at `rowY`. */
  private paintSelection(line: number, rowY: number): void {
    paintRowSelection(this.ctx, this.span, this.cols, this.metrics, line, rowY);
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
    return computeSelectionSpan(sel, this.cols, (line) => this.wordRow(line));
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
    return formatSelectedText(span, this.cols, lines);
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
    api.ghostty_wasm_free(this.palettePtr, 256 * 3);
    this.host.replaceChildren();
  }
}
