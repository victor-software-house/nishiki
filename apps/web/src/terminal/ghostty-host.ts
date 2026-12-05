import type { CanvasRenderer, init, Terminal } from "ghostty-web";
import {
  clearGhosttySelection,
  disableGhosttyAutoCopy,
  patchGhosttyFontMetrics,
  readGhosttyFlag,
  readGhosttyMetrics,
  readGhosttySelection,
  updateGhosttyRendererTheme,
} from "@/terminal/ghostty-patch";

interface GhosttyModule {
  readonly CanvasRenderer: typeof CanvasRenderer;
  readonly Terminal: typeof Terminal;
  readonly init: typeof init;
}

export interface ThemePalette {
  readonly bg: string;
  readonly fg: string;
}

export interface CellMetrics {
  readonly width: number;
  readonly height: number;
}

export interface GridSize {
  readonly cols: number;
  readonly rows: number;
}

export interface PtyMode {
  readonly altScreen: boolean;
  readonly mouseTracking: boolean;
}

export const THEME_PALETTES = {
  "github-dark": { bg: "#0d1117", fg: "#c9d1d9" },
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
  return entry ? entry[1] : THEME_PALETTES["github-dark"];
}

const FONT_SIZE = 14;

let initPromise: Promise<GhosttyModule> | null = null;
let loadedMod: GhosttyModule | null = null;

function getTermFont(): string {
  const raw = getComputedStyle(document.documentElement).getPropertyValue("--term-font").trim();
  return raw || '"Fira Code", ui-monospace, Menlo, monospace';
}

export function ensureGhosttyReady(): Promise<void> {
  if (!initPromise) {
    initPromise = import("ghostty-web").then(async (mod) => {
      patchGhosttyFontMetrics(mod.CanvasRenderer, getTermFont(), FONT_SIZE);
      await mod.init();
      loadedMod = mod;
      return mod;
    });
  }
  return initPromise.then(() => undefined);
}

export function measureCell(fontSize = FONT_SIZE): CellMetrics {
  const dpr = window.devicePixelRatio || 1;
  const ctx = document.createElement("canvas").getContext("2d");
  if (!ctx) {
    return { width: 7.2, height: 15 };
  }
  ctx.font = `1000px ${getTermFont()}`;
  const m = ctx.measureText("M");
  const scale = fontSize / 1000;
  return {
    width: Math.round(m.width * scale * dpr) / dpr,
    height: Math.round((m.fontBoundingBoxAscent + m.fontBoundingBoxDescent) * scale * dpr) / dpr,
  };
}

export function fitGrid(host: HTMLElement): GridSize {
  const rect = host.getBoundingClientRect();
  const cell = measureCell();
  const usableW = Math.max(0, rect.width - 16);
  const usableH = Math.max(0, rect.height - 16);
  const cols = Math.max(40, Math.min(220, Math.floor(usableW / Math.max(1, cell.width))));
  const rows = Math.max(10, Math.min(90, Math.floor(usableH / Math.max(1, cell.height))));
  return { cols, rows };
}

function modBits(ev: MouseEvent): number {
  return (ev.shiftKey ? 4 : 0) + (ev.altKey ? 8 : 0) + (ev.ctrlKey ? 16 : 0);
}

function isShiftEvent(ev: Event): ev is MouseEvent {
  return "shiftKey" in ev && Boolean(ev.shiftKey);
}

export interface GhosttyHostOptions {
  readonly scrollback: number;
  readonly palette: ThemePalette;
  readonly sendPty?: (seq: string) => void;
  readonly onStreamWheel?: (deltaY: number) => void;
  readonly onData?: (data: string) => void;
  readonly onResize?: (cols: number, rows: number) => void;
}

export class GhosttyViewport {
  readonly term: Terminal;
  private readonly host: HTMLElement;
  private readonly cleanupFns: Array<() => void> = [];
  cols: number;
  rows: number;

  constructor(host: HTMLElement, opts: GhosttyHostOptions) {
    if (!loadedMod) {
      throw new Error("ensureGhosttyReady() must resolve before constructing GhosttyViewport");
    }
    this.host = host;
    const dims = fitGrid(host);
    this.cols = dims.cols;
    this.rows = dims.rows;

    this.term = new loadedMod.Terminal({
      cols: this.cols,
      rows: this.rows,
      fontFamily: getTermFont(),
      fontSize: FONT_SIZE,
      theme: {
        background: opts.palette.bg,
        foreground: opts.palette.fg,
        cursor: "#f5b82e",
      },
      scrollback: opts.scrollback,
    });
    this.term.open(host);

    if (opts.onData) {
      const disp = this.term.onData(opts.onData);
      this.cleanupFns.push(() => disp.dispose());
    }

    this.patchQuirks(opts.sendPty, opts.onStreamWheel);

    let resizeTimer: ReturnType<typeof setTimeout> | undefined;
    const ro = new ResizeObserver(() => {
      clearTimeout(resizeTimer);
      resizeTimer = setTimeout(() => {
        const rect = this.host.getBoundingClientRect();
        if (rect.width < 32 || rect.height < 32) {
          return;
        }
        const next = fitGrid(this.host);
        if (next.cols === this.cols && next.rows === this.rows) {
          return;
        }
        this.cols = next.cols;
        this.rows = next.rows;
        this.term.resize(next.cols, next.rows);
        opts.onResize?.(next.cols, next.rows);
      }, 50);
    });
    ro.observe(host);
    this.cleanupFns.push(() => {
      clearTimeout(resizeTimer);
      ro.disconnect();
    });
  }

  private patchQuirks(
    sendPty?: (seq: string) => void,
    onStreamWheel?: (deltaY: number) => void,
  ): void {
    disableGhosttyAutoCopy(this.term);
    const canvas = this.host.querySelector("canvas");
    if (!canvas) {
      return;
    }

    const isAltScreen = () => readGhosttyFlag(this.term, "isAlternateScreen");
    const hasMouse = () => readGhosttyFlag(this.term, "hasMouseTracking");
    const lockSelection = () => isAltScreen() || hasMouse();

    const toCell = (ev: MouseEvent) => {
      const rect = canvas.getBoundingClientRect();
      const metrics = readGhosttyMetrics(this.term);
      const col = Math.max(
        1,
        Math.min(this.cols, Math.floor((ev.clientX - rect.left) / metrics.width) + 1),
      );
      const row = Math.max(
        1,
        Math.min(this.rows, Math.floor((ev.clientY - rect.top) / metrics.height) + 1),
      );
      return { col, row };
    };

    let activeBtn: number | null = null;

    const blockAndSend = (ev: MouseEvent, code: number, press: boolean) => {
      ev.preventDefault();
      ev.stopPropagation();
      ev.stopImmediatePropagation();
      clearGhosttySelection(this.term);
      if (!sendPty || !hasMouse()) {
        return;
      }
      const { col, row } = toCell(ev);
      sendPty(`\u001b[<${code + modBits(ev)};${col};${row}${press ? "M" : "m"}`);
    };

    const onDown = (ev: MouseEvent) => {
      if (!lockSelection() || ev.shiftKey) {
        return;
      }
      this.term.focus();
      const btn = ev.button === 1 ? 1 : ev.button === 2 ? 2 : 0;
      activeBtn = btn;
      blockAndSend(ev, btn, true);
    };

    const onMove = (ev: MouseEvent) => {
      if (!lockSelection() || ev.shiftKey) {
        return;
      }
      if (activeBtn !== null) {
        blockAndSend(ev, activeBtn + 32, true);
      } else if (sendPty && hasMouse()) {
        const { col, row } = toCell(ev);
        sendPty(`\u001b[<${35 + modBits(ev)};${col};${row}M`);
      }
    };

    const onUp = (ev: MouseEvent) => {
      if (activeBtn === null) {
        return;
      }
      const btn = activeBtn;
      activeBtn = null;
      if (lockSelection()) {
        blockAndSend(ev, btn, false);
      }
    };

    const onSuppress = (ev: Event) => {
      if (!lockSelection() || isShiftEvent(ev)) {
        return;
      }
      ev.preventDefault();
      ev.stopPropagation();
      ev.stopImmediatePropagation();
      clearGhosttySelection(this.term);
    };

    const onWheel = (ev: WheelEvent) => {
      if (hasMouse() && sendPty) {
        ev.preventDefault();
        ev.stopPropagation();
        ev.stopImmediatePropagation();
        const { col, row } = toCell(ev);
        const code = (ev.deltaY < 0 ? 64 : 65) + modBits(ev);
        const steps = Math.max(1, Math.min(5, Math.round(Math.abs(ev.deltaY) / 40)));
        for (let i = 0; i < steps; i++) {
          sendPty(`\u001b[<${code};${col};${row}M`);
        }
        return;
      }
      if (onStreamWheel) {
        ev.preventDefault();
        ev.stopPropagation();
        ev.stopImmediatePropagation();
        onStreamWheel(ev.deltaY);
      }
    };

    const onKeyDown = (ev: KeyboardEvent) => {
      const isCopy =
        (ev.metaKey && ev.key.toLowerCase() === "c") ||
        (ev.ctrlKey && ev.shiftKey && ev.key.toLowerCase() === "c");
      if (!isCopy || lockSelection()) {
        return;
      }
      const sel = readGhosttySelection(this.term);
      if (sel) {
        ev.preventDefault();
        void navigator.clipboard?.writeText(sel).catch(() => {});
      }
    };

    canvas.addEventListener("mousedown", onDown, true);
    canvas.addEventListener("mousemove", onMove, true);
    window.addEventListener("mouseup", onUp, true);
    canvas.addEventListener("dblclick", onSuppress, true);
    canvas.addEventListener("contextmenu", onSuppress, true);
    canvas.addEventListener("wheel", onWheel, { passive: false, capture: true });
    this.host.addEventListener("keydown", onKeyDown, true);

    this.cleanupFns.push(() => {
      canvas.removeEventListener("mousedown", onDown, true);
      canvas.removeEventListener("mousemove", onMove, true);
      window.removeEventListener("mouseup", onUp, true);
      canvas.removeEventListener("dblclick", onSuppress, true);
      canvas.removeEventListener("contextmenu", onSuppress, true);
      canvas.removeEventListener("wheel", onWheel, true);
      this.host.removeEventListener("keydown", onKeyDown, true);
    });
  }

  setPalette(pal: ThemePalette): void {
    this.term.options.theme = {
      background: pal.bg,
      foreground: pal.fg,
      cursor: "#f5b82e",
    };
    updateGhosttyRendererTheme(this.term, pal.bg, pal.fg);
  }

  /**
   * Writes a full ANSI viewport frame without calling `term.reset()`, avoiding
   * ghostty-web 0.4.0's fresh-WASM first-write style-table corruption.
   */
  writeExactFrame(ansi: string, warmPass: boolean): void {
    if (warmPass) {
      const clearPayload = `\u001b[0m\u001b[2J\u001b[H${ansi}`;
      this.term.write(clearPayload);
      this.term.write(clearPayload);
      return;
    }
    this.term.write(`\u001b[0m\u001b[H${ansi}`);
  }

  writeRaw(chunk: Uint8Array | string): void {
    this.term.write(chunk);
  }

  ptyMode(): PtyMode {
    return {
      altScreen: readGhosttyFlag(this.term, "isAlternateScreen"),
      mouseTracking: readGhosttyFlag(this.term, "hasMouseTracking"),
    };
  }

  focus(): void {
    this.term.focus();
  }

  dispose(): void {
    for (const fn of this.cleanupFns) {
      fn();
    }
    this.cleanupFns.length = 0;
    this.term.dispose();
  }
}
