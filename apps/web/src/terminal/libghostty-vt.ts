/**
 * Typed WebAssembly bridge to official `libghostty-vt` 1.0.2 (`ghostty-vt.wasm`).
 * Drives terminal emulation, 5,000-line scrollback, native runtime colors,
 * and incremental dirty-row `GhosttyRenderState` snapshots with zero wrappers.
 */

export interface RgbColor {
  readonly r: number;
  readonly g: number;
  readonly b: number;
}

export interface ScrollbarInfo {
  readonly total: number;
  readonly offset: number;
  readonly len: number;
}

export interface CursorState {
  readonly x: number;
  readonly y: number;
  readonly visible: boolean;
  readonly inViewport: boolean;
  readonly style: number;
}

// ABI constants verified from `ghostty_type_json()` on libghostty-vt 1.0.2.
export const GHOSTTY_SUCCESS = 0;
export const TERM_OPT_COLOR_FG = 12;
export const TERM_OPT_COLOR_BG = 13;
export const TERM_OPT_COLOR_CURSOR = 14;
export const TERM_OPT_SCROLLBACK_MAX_LINES = 29;
export const TERM_DATA_SCROLLBAR = 9;

export const SCROLL_TOP = 0;
export const SCROLL_BOTTOM = 1;
export const SCROLL_DELTA = 2;

export const RS_DIRTY_FALSE = 0;
export const RS_DIRTY_PARTIAL = 1;
export const RS_DIRTY_FULL = 2;

export const RS_DATA_COLS = 1;
export const RS_DATA_ROWS = 2;
export const RS_DATA_DIRTY = 3;
export const RS_DATA_ROW_ITERATOR = 4;
export const RS_DATA_CURSOR = 18;
export const RS_DATA_COLORS = 19;

export const RS_ROW_DIRTY = 1;
export const RS_ROW_RAW = 2;
export const RS_ROW_CELLS = 3;
export const RS_ROW_VIEWPORT_Y = 6;

export const ROW_DATA_WRAP = 1;

export const RS_CELL_RAW = 1;
export const RS_CELL_STYLE = 2;
export const RS_CELL_BG_COLOR = 5;
export const RS_CELL_FG_COLOR = 6;
export const RS_CELL_HAS_STYLING = 8;
export const RS_CELL_GRAPHEMES_UTF8 = 9;

export const CELL_DATA_WIDE = 3;
export const CELL_WIDE_WIDE = 1;
export const CELL_WIDE_SPACER_TAIL = 2;
export const CELL_WIDE_SPACER_HEAD = 3;

export const STYLE_FLAG_BOLD = 1 << 0;
export const STYLE_FLAG_ITALIC = 1 << 1;
export const STYLE_FLAG_FAINT = 1 << 2;
export const STYLE_FLAG_INVERSE = 1 << 4;
export const STYLE_FLAG_INVISIBLE = 1 << 5;
export const STYLE_FLAG_STRIKETHROUGH = 1 << 6;
export const STYLE_FLAG_UNDERLINE_MASK = 0x7 << 8;

export interface LibGhosttyVtExports {
  readonly memory: WebAssembly.Memory;
  readonly ghostty_wasm_alloc: (len: number) => number;
  readonly ghostty_wasm_free: (ptr: number, len: number) => void;
  readonly ghostty_wasm_alloc_opaque: () => number;
  readonly ghostty_wasm_free_opaque: (ptr: number) => void;
  readonly ghostty_wasm_take_opaque: (ptr: number) => number;
  readonly ghostty_terminal_new: (alloc: number, out: number, cols: number, rows: number) => number;
  readonly ghostty_terminal_free: (term: number) => void;
  readonly ghostty_terminal_reset: (term: number) => void;
  readonly ghostty_terminal_resize: (
    term: number,
    cols: number,
    rows: number,
    cellW: number,
    cellH: number,
  ) => number;
  readonly ghostty_terminal_vt_write: (term: number, ptr: number, len: number) => void;
  readonly ghostty_terminal_set: (term: number, opt: number, valPtr: number) => number;
  readonly ghostty_terminal_get: (term: number, data: number, outPtr: number) => number;
  readonly ghostty_terminal_scroll_viewport: (term: number, scrollPtr: number) => void;
  readonly ghostty_render_state_new: (alloc: number, out: number) => number;
  readonly ghostty_render_state_free: (rs: number) => void;
  readonly ghostty_render_state_update: (rs: number, term: number) => number;
  readonly ghostty_render_state_clean: (rs: number) => void;
  readonly ghostty_render_state_get: (rs: number, data: number, outPtr: number) => number;
  readonly ghostty_render_state_row_iterator_new: (alloc: number, out: number) => number;
  readonly ghostty_render_state_row_iterator_free: (it: number) => void;
  readonly ghostty_render_state_row_iterator_next: (it: number) => number;
  readonly ghostty_render_state_row_iterator_next_dirty: (it: number, outDirty: number) => number;
  readonly ghostty_render_state_row_get: (it: number, data: number, outPtr: number) => number;
  readonly ghostty_render_state_row_cells_new: (alloc: number, out: number) => number;
  readonly ghostty_render_state_row_cells_free: (cells: number) => void;
  readonly ghostty_render_state_row_cells_next: (cells: number) => number;
  readonly ghostty_render_state_row_cells_get: (
    cells: number,
    data: number,
    outPtr: number,
  ) => number;
  readonly ghostty_cell_get: (cell: number, data: number, outPtr: number) => number;
  readonly ghostty_row_get: (row: bigint, data: number, outPtr: number) => number;
}

function isWasmMemory(v: unknown): v is WebAssembly.Memory {
  return (
    typeof v === "object" &&
    v !== null &&
    "buffer" in v &&
    Object.prototype.toString.call(v.buffer) === "[object ArrayBuffer]"
  );
}

/** A wasm export: i32 and f64 arguments pass as numbers, i64 arguments as bigints. */
function isFn(v: unknown): v is (...args: ReadonlyArray<number | bigint>) => number {
  return typeof v === "function";
}

function extractExports(raw: WebAssembly.Exports): LibGhosttyVtExports {
  const memory = raw["memory"];
  if (!isWasmMemory(memory)) {
    throw new Error("ghostty-vt.wasm missing memory export");
  }
  const req = (name: string): ((...args: ReadonlyArray<number | bigint>) => number) => {
    const fn = raw[name];
    if (!isFn(fn)) {
      throw new Error(`ghostty-vt.wasm missing export ${name}`);
    }
    return fn;
  };
  return {
    memory,
    ghostty_wasm_alloc: req("ghostty_wasm_alloc"),
    ghostty_wasm_free: req("ghostty_wasm_free"),
    ghostty_wasm_alloc_opaque: req("ghostty_wasm_alloc_opaque"),
    ghostty_wasm_free_opaque: req("ghostty_wasm_free_opaque"),
    ghostty_wasm_take_opaque: req("ghostty_wasm_take_opaque"),
    ghostty_terminal_new: req("ghostty_terminal_new"),
    ghostty_terminal_free: req("ghostty_terminal_free"),
    ghostty_terminal_reset: req("ghostty_terminal_reset"),
    ghostty_terminal_resize: req("ghostty_terminal_resize"),
    ghostty_terminal_vt_write: req("ghostty_terminal_vt_write"),
    ghostty_terminal_set: req("ghostty_terminal_set"),
    ghostty_terminal_get: req("ghostty_terminal_get"),
    ghostty_terminal_scroll_viewport: req("ghostty_terminal_scroll_viewport"),
    ghostty_render_state_new: req("ghostty_render_state_new"),
    ghostty_render_state_free: req("ghostty_render_state_free"),
    ghostty_render_state_update: req("ghostty_render_state_update"),
    ghostty_render_state_clean: req("ghostty_render_state_clean"),
    ghostty_render_state_get: req("ghostty_render_state_get"),
    ghostty_render_state_row_iterator_new: req("ghostty_render_state_row_iterator_new"),
    ghostty_render_state_row_iterator_free: req("ghostty_render_state_row_iterator_free"),
    ghostty_render_state_row_iterator_next: req("ghostty_render_state_row_iterator_next"),
    ghostty_render_state_row_iterator_next_dirty: req(
      "ghostty_render_state_row_iterator_next_dirty",
    ),
    ghostty_render_state_row_get: req("ghostty_render_state_row_get"),
    ghostty_render_state_row_cells_new: req("ghostty_render_state_row_cells_new"),
    ghostty_render_state_row_cells_free: req("ghostty_render_state_row_cells_free"),
    ghostty_render_state_row_cells_next: req("ghostty_render_state_row_cells_next"),
    ghostty_render_state_row_cells_get: req("ghostty_render_state_row_cells_get"),
    ghostty_cell_get: req("ghostty_cell_get"),
    ghostty_row_get: req("ghostty_row_get"),
  };
}

let cachedPromise: Promise<LibGhosttyVtExports> | null = null;
let cachedExports: LibGhosttyVtExports | null = null;

async function loadModule(): Promise<LibGhosttyVtExports> {
  const url = new URL("../../vendor/ghostty-vt.wasm", import.meta.url);
  const resp = await fetch(url);
  if (!resp.ok) {
    throw new Error(`Failed to fetch ${url.href} (HTTP ${resp.status})`);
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
  const api = extractExports(result.instance.exports);
  cachedExports = api;
  return api;
}

export function ensureLibGhosttyReady(): Promise<LibGhosttyVtExports> {
  if (!cachedPromise) {
    cachedPromise = loadModule().catch((error_: unknown) => {
      cachedPromise = null;
      throw error_;
    });
  }
  return cachedPromise;
}

export function getLibGhosttySync(): LibGhosttyVtExports | null {
  return cachedExports;
}

export function parseHexRgb(hex: string): RgbColor {
  const clean = hex.trim().replace(/^#/, "");
  if (clean.length === 6) {
    const num = Number.parseInt(clean, 16);
    if (Number.isFinite(num)) {
      return { r: (num >> 16) & 0xff, g: (num >> 8) & 0xff, b: num & 0xff };
    }
  }
  return { r: 13, g: 17, b: 23 };
}

export function allocOpaqueHandle(
  api: LibGhosttyVtExports,
  init: (slotPtr: number) => number,
): number {
  const slot = api.ghostty_wasm_alloc_opaque();
  const rc = init(slot);
  const handle = api.ghostty_wasm_take_opaque(slot);
  api.ghostty_wasm_free_opaque(slot);
  if (rc !== GHOSTTY_SUCCESS || handle === 0) {
    throw new Error(`libghostty-vt handle allocation failed (rc=${rc})`);
  }
  return handle;
}
