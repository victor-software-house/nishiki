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
  SCROLL_TOP,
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
const CURSOR_HEX = "#e3b341";

/** How long the view takes to glide one scrolled line into place, as an exponential time constant. */
const GLIDE_TAU_MS = 47;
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

export function fitGrid(host: HTMLElement, cell: CellMetrics, spareRows = 0): GridSize {
  const rect = host.getBoundingClientRect();
  const usableW = Math.max(0, rect.width - 28);
  const usableH = Math.max(0, rect.height - 20);
  const cols = Math.max(40, Math.min(220, Math.floor(usableW / Math.max(1, cell.width))));
  const fit = Math.floor(usableH / Math.max(1, cell.height)) - spareRows;
  const rows = Math.max(6, Math.min(90, fit));
  return { cols, rows };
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
  readonly cell?: CellStyle;
  /** Empty rows kept below the writing row, so the caret never sits on the window's bottom edge. */
  readonly spareRows?: number;
  /** Glides auto-followed scrolling over a few frames instead of jumping a line at a time. */
  readonly glide?: boolean;
  readonly colours?: ColourLift;
}

/**
 * Native `libghostty-vt` 1.0.2 terminal viewport with synchronous HiDPI
 * dirty-row Canvas2D painting, frosted glass translucency, native scrollback
 * wheel + scrollbar, and zero monkey-patches.
 */
export class GhosttyViewport {
  private readonly api: LibGhosttyVtExports;
  private readonly host: HTMLElement;
  private readonly canvas: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D;
  private readonly scrollTrack: HTMLDivElement;
  private readonly scrollThumb: HTMLDivElement;
  private readonly jumpLiveBtn: HTMLButtonElement;
  private readonly cleanupFns: Array<() => void> = [];

  private readonly term: number;
  private readonly rs: number;
  private readonly rowIt: number;
  private readonly rowCells: number;

  // Reusable WASM scratch buffers (freed in dispose()).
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
  private readonly cellStyle: CellStyle;
  private readonly spareRows: number;
  private readonly glide: boolean;
  private colours: ColourLift | null;
  private autoFollow = true;
  private wheelAccumPx = 0;
  private lastCursorRow = -1;
  private lastCursorCol = 0;
  private resets = 0;
  private lastOffset = -1;
  private glidePx = 0;
  private glideRaf: number | null = null;
  private glideLast = 0;

  cols: number;
  rows: number;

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
    this.cellStyle = opts.cell ?? DEFAULT_CELL;
    this.spareRows = opts.spareRows ?? 0;
    this.glide = opts.glide ?? false;
    this.colours = opts.colours ?? null;
    this.metrics = measureCell(this.cellStyle);
    this.dpr = window.devicePixelRatio || 1;

    const dims = fitGrid(host, this.metrics, this.spareRows);
    this.cols = dims.cols;
    this.rows = dims.rows;

    // Allocate libghostty-vt handles & reusable scratch space once.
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

    // Configure scrollback capacity & initial colors natively.
    if (opts.scrollback > 0) {
      new DataView(api.memory.buffer).setUint32(this.scratchPtr, opts.scrollback, true);
      api.ghostty_terminal_set(this.term, TERM_OPT_SCROLLBACK_MAX_LINES, this.scratchPtr);
    }
    this.applyColorsToWasm();

    // Build crisp DOM shell: Canvas + slim native-feel scrollbar + Jump-to-Live pill.
    host.style.position = "relative";
    this.canvas = document.createElement("canvas");
    this.canvas.className = "block outline-none";
    this.canvas.tabIndex = opts.interactive ? 0 : -1;
    const ctx = this.canvas.getContext("2d");
    if (!ctx) {
      throw new Error("2D canvas context unavailable");
    }
    this.ctx = ctx;

    this.scrollTrack = document.createElement("div");
    this.scrollTrack.className = "nk-vt-scrollbar";
    this.scrollThumb = document.createElement("div");
    this.scrollThumb.className = "nk-vt-scrollbar-thumb";
    this.scrollTrack.append(this.scrollThumb);

    this.jumpLiveBtn = document.createElement("button");
    this.jumpLiveBtn.type = "button";
    this.jumpLiveBtn.className = "nk-vt-jump-live hidden";
    this.jumpLiveBtn.textContent = "↓ Live";
    this.jumpLiveBtn.addEventListener("click", () => {
      this.scrollToBottom();
    });

    host.replaceChildren(this.canvas, this.scrollTrack, this.jumpLiveBtn);
    this.sizeCanvas();
    this.render(true);

    // Smooth native trackpad/mouse wheel scrollback.
    const onWheel = (ev: WheelEvent) => {
      ev.preventDefault();
      ev.stopPropagation();
      const pxDelta =
        ev.deltaMode === 1
          ? ev.deltaY * this.metrics.height
          : ev.deltaMode === 2
            ? ev.deltaY * this.rows * this.metrics.height
            : ev.deltaY;
      this.wheelAccumPx += pxDelta;
      const lines = Math.trunc(this.wheelAccumPx / this.metrics.height);
      if (lines === 0) {
        return;
      }
      this.wheelAccumPx -= lines * this.metrics.height;
      this.scrollDelta(lines);
    };
    host.addEventListener("wheel", onWheel, { passive: false });
    this.cleanupFns.push(() => host.removeEventListener("wheel", onWheel));

    // Draggable vertical scrollbar thumb.
    let draggingBar = false;
    const scrollFromBarY = (clientY: number) => {
      const rect = this.scrollTrack.getBoundingClientRect();
      const sb = this.readScrollbar();
      const maxOffset = Math.max(0, sb.total - sb.len);
      if (rect.height <= 0 || maxOffset <= 0) {
        return;
      }
      const ratio = Math.max(0, Math.min(1, (clientY - rect.top) / rect.height));
      const targetOffset = Math.round(ratio * maxOffset);
      const delta = targetOffset - sb.offset;
      if (delta !== 0) {
        this.scrollDelta(delta);
      }
    };
    const onBarDown = (ev: PointerEvent) => {
      draggingBar = true;
      this.scrollTrack.setPointerCapture(ev.pointerId);
      scrollFromBarY(ev.clientY);
    };
    const onBarMove = (ev: PointerEvent) => {
      if (draggingBar) {
        scrollFromBarY(ev.clientY);
      }
    };
    const onBarUp = (ev: PointerEvent) => {
      draggingBar = false;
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

    // Interactive PTY keyboard forwarding (Linux Sandbox).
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
      const onClickFocus = () => this.canvas.focus();
      this.canvas.addEventListener("keydown", onKeyDown);
      this.canvas.addEventListener("paste", onPaste);
      this.canvas.addEventListener("mousedown", onClickFocus);
      this.cleanupFns.push(() => {
        this.canvas.removeEventListener("keydown", onKeyDown);
        this.canvas.removeEventListener("paste", onPaste);
        this.canvas.removeEventListener("mousedown", onClickFocus);
      });
    }

    // ResizeObserver guarded against hidden (`display: none`) tabs.
    let resizeTimer: ReturnType<typeof setTimeout> | undefined;
    const ro = new ResizeObserver(() => {
      clearTimeout(resizeTimer);
      resizeTimer = setTimeout(() => {
        const rect = this.host.getBoundingClientRect();
        if (rect.width < 32 || rect.height < 32) {
          return;
        }
        this.metrics = measureCell(this.cellStyle);
        this.dpr = window.devicePixelRatio || 1;
        const next = fitGrid(this.host, this.metrics, this.spareRows);
        if (next.cols === this.cols && next.rows === this.rows) {
          return;
        }
        this.cols = next.cols;
        this.rows = next.rows;
        this.api.ghostty_terminal_resize(
          this.term,
          this.cols,
          this.rows,
          Math.round(this.metrics.width),
          Math.round(this.metrics.height),
        );
        this.sizeCanvas();
        this.render(true);
        opts.onResize?.(this.cols, this.rows);
      }, 45);
    });
    ro.observe(host);
    this.cleanupFns.push(() => {
      clearTimeout(resizeTimer);
      ro.disconnect();
    });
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
    this.render(true);
  }

  setCursorColour(hex: string): void {
    this.cursorRgb = parseHexRgb(hex);
    this.applyColorsToWasm();
    this.render(true);
  }

  /** Repaints every row after the colour lift changed. */
  repaint(): void {
    this.render(true);
  }

  /** The writing position, in CSS pixels from the top left of the host. */
  caret(): CaretSample | null {
    if (this.lastCursorRow < 0) {
      return null;
    }
    return {
      col: this.lastCursorCol,
      row: this.lastCursorRow,
      x: this.canvas.offsetLeft + this.lastCursorCol * this.metrics.width,
      y: this.canvas.offsetTop + this.lastCursorRow * this.metrics.height + this.glidePx,
      cellW: this.metrics.width,
      cellH: this.metrics.height,
      resets: this.resets,
    };
  }

  /** The cursor's row in the viewport, or -1 when it is hidden or scrolled away. */
  cursorRow(): number {
    return this.lastCursorRow;
  }

  private startGlide(lines: number): void {
    const cap = (this.spareRows + 0.5) * this.metrics.height;
    this.glidePx = Math.min(cap, this.glidePx + lines * this.metrics.height);
    if (this.glideRaf !== null) {
      return;
    }
    this.glideLast = performance.now();
    const tick = (now: number) => {
      const dt = now - this.glideLast;
      this.glideLast = now;
      this.glidePx *= Math.exp(-dt / GLIDE_TAU_MS);
      if (this.glidePx < 0.05) {
        this.glidePx = 0;
      }
      const step = 1 / this.dpr;
      this.canvas.style.transform =
        this.glidePx === 0 ? "" : `translate3d(0, ${Math.round(this.glidePx / step) * step}px, 0)`;
      this.glideRaf = this.glidePx === 0 ? null : requestAnimationFrame(tick);
    };
    this.glideRaf = requestAnimationFrame(tick);
  }

  private stopGlide(): void {
    if (this.glideRaf !== null) {
      cancelAnimationFrame(this.glideRaf);
    }
    this.glideRaf = null;
    this.glidePx = 0;
    this.canvas.style.transform = "";
  }

  readScrollbar(): ScrollbarInfo {
    this.api.ghostty_terminal_get(this.term, TERM_DATA_SCROLLBAR, this.scratchPtr);
    const dv = new DataView(this.api.memory.buffer);
    const total = Number(dv.getBigUint64(this.scratchPtr, true));
    const offset = Number(dv.getBigUint64(this.scratchPtr + 8, true));
    const len = Number(dv.getBigUint64(this.scratchPtr + 16, true));
    return { total, offset, len };
  }

  private updateScrollbarUi(): void {
    const sb = this.readScrollbar();
    const maxOffset = Math.max(0, sb.total - sb.len);
    if (maxOffset <= 0) {
      this.scrollTrack.style.opacity = "0";
      this.jumpLiveBtn.classList.add("hidden");
      this.autoFollow = true;
      return;
    }
    this.scrollTrack.style.opacity = "1";
    const thumbFrac = Math.max(0.08, Math.min(1, sb.len / Math.max(1, sb.total)));
    const topFrac = (sb.offset / maxOffset) * (1 - thumbFrac);
    this.scrollThumb.style.height = `${(thumbFrac * 100).toFixed(2)}%`;
    this.scrollThumb.style.top = `${(topFrac * 100).toFixed(2)}%`;

    const atBottom = sb.offset >= maxOffset;
    if (
      this.glide &&
      atBottom &&
      this.lastOffset >= 0 &&
      sb.offset > this.lastOffset &&
      sb.offset - this.lastOffset < this.rows
    ) {
      this.startGlide(sb.offset - this.lastOffset);
    }
    this.lastOffset = atBottom ? sb.offset : -1;
    this.autoFollow = atBottom;
    this.jumpLiveBtn.classList.toggle("hidden", atBottom);
  }

  scrollDelta(deltaLines: number): void {
    const dv = new DataView(this.api.memory.buffer);
    dv.setInt32(this.scrollBufPtr, SCROLL_DELTA, true);
    dv.setInt32(this.scrollBufPtr + 8, deltaLines, true);
    this.api.ghostty_terminal_scroll_viewport(this.term, this.scrollBufPtr);
    this.render(true);
    this.updateScrollbarUi();
  }

  scrollToBottom(): void {
    const dv = new DataView(this.api.memory.buffer);
    dv.setInt32(this.scrollBufPtr, SCROLL_BOTTOM, true);
    this.api.ghostty_terminal_scroll_viewport(this.term, this.scrollBufPtr);
    this.autoFollow = true;
    this.render(true);
    this.updateScrollbarUi();
  }

  scrollToTop(): void {
    const dv = new DataView(this.api.memory.buffer);
    dv.setInt32(this.scrollBufPtr, SCROLL_TOP, true);
    this.api.ghostty_terminal_scroll_viewport(this.term, this.scrollBufPtr);
    this.autoFollow = false;
    this.render(true);
    this.updateScrollbarUi();
  }

  /**
   * Resets the terminal screen + scrollback and writes a complete snapshot,
   * keeping the viewport cleanly pinned to the bottom (or preserving scroll).
   */
  resetAndWrite(ansi: string): void {
    this.resets += 1;
    this.lastOffset = -1;
    this.stopGlide();
    this.api.ghostty_terminal_reset(this.term);
    this.applyColorsToWasm();
    this.autoFollow = true;
    this.writeRaw(ansi);
  }

  /**
   * Writes incremental ANSI bytes into `libghostty-vt` and paints only dirty
   * rows synchronously on the same frame.
   */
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
    if (this.autoFollow) {
      const dv = new DataView(this.api.memory.buffer);
      dv.setInt32(this.scrollBufPtr, SCROLL_BOTTOM, true);
      this.api.ghostty_terminal_scroll_viewport(this.term, this.scrollBufPtr);
    }
    this.render(false);
    this.updateScrollbarUi();
  }

  /**
   * Synchronously pulls `GhosttyRenderState` and repaints ONLY dirty rows
   * (or all rows on full-frame invalidation / resize / theme change).
   */
  render(forceFull: boolean): void {
    const api = this.api;
    api.ghostty_render_state_update(this.rs, this.term);
    api.ghostty_render_state_get(this.rs, RS_DATA_DIRTY, this.scratchPtr);
    const dv0 = new DataView(api.memory.buffer);
    const dirtyState = dv0.getInt32(this.scratchPtr, true);

    if (!forceFull && dirtyState === RS_DIRTY_FALSE) {
      return;
    }
    const repaintAll = forceFull || dirtyState === RS_DIRTY_FULL;

    // Read cursor state (struct size = 20).
    dv0.setUint32(this.scratchPtr, 20, true);
    api.ghostty_render_state_get(this.rs, RS_DATA_CURSOR, this.scratchPtr);
    const dvCur = new DataView(api.memory.buffer);
    const cursorInVp = dvCur.getUint8(this.scratchPtr + 4) !== 0;
    const cursorX = dvCur.getUint16(this.scratchPtr + 6, true);
    const cursorY = dvCur.getUint16(this.scratchPtr + 8, true);
    const cursorVisible = dvCur.getUint8(this.scratchPtr + 11) !== 0;

    const prevCursorRow = this.lastCursorRow;
    const nextCursorRow = cursorInVp && cursorVisible ? cursorY : -1;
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

    // Bind row iterator from render state.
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
            const fontSpec = `${italic ? "italic " : ""}${bold ? "600 " : "400 "}${this.cellStyle.fontSize}px ${this.fontBase}`;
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
    this.canvas.focus();
  }

  dispose(): void {
    this.stopGlide();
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
