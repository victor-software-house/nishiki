import type { LibGhosttyVtExports, RgbColor } from "@victor-software-house/ghostty-wasm/abi";
import {
  GHOSTTY_STYLE_FLAG_BOLD,
  GHOSTTY_STYLE_FLAG_FAINT,
  GHOSTTY_STYLE_FLAG_INVERSE,
  GHOSTTY_STYLE_FLAG_INVISIBLE,
  GHOSTTY_STYLE_FLAG_ITALIC,
  GHOSTTY_STYLE_FLAG_STRIKETHROUGH,
  GHOSTTY_STYLE_UNDERLINE_MASK,
  GhosttyCellWide,
  GhosttyRenderStateRowCellsData,
  GhosttyRenderStateRowData,
  GhosttyResult,
} from "@victor-software-house/ghostty-wasm/abi";
import { drawBoxDrawing } from "@/terminal/box-drawing";
import type { CellMetrics, CellStyle } from "@/terminal/palettes";
import { rgbCss } from "@/terminal/palettes";
import type { GridSpan } from "@/terminal/selection";
import { SELECTION_FILL } from "@/terminal/selection";
import type { ColourLift } from "@/terminal/types";

const decoder = new TextDecoder();

export interface WasmPaintBuffers {
  readonly rowIt: number;
  readonly rowCells: number;
  readonly handleBufPtr: number;
  readonly cellRawPtr: number;
  readonly stylePtr: number;
  readonly fgPtr: number;
  readonly bgPtr: number;
  readonly gbufPtr: number;
  readonly utf8Ptr: number;
}

export interface RowPaintContext {
  readonly api: LibGhosttyVtExports;
  readonly buffers: WasmPaintBuffers;
  readonly ctx: CanvasRenderingContext2D;
  readonly metrics: CellMetrics;
  readonly cell: CellStyle;
  readonly fontBase: string;
  readonly fgRgb: RgbColor;
  readonly bgRgb: RgbColor;
  readonly colours: ColourLift | null;
}

/** Reads the grapheme cluster of the row-cell iterator's current cell, or null when empty. */
export function readCellGlyph(api: LibGhosttyVtExports, buffers: WasmPaintBuffers): string | null {
  let buf = api.memory.buffer;
  let dv = new DataView(buf);
  dv.setUint32(buffers.gbufPtr, buffers.utf8Ptr, true);
  dv.setUint32(buffers.gbufPtr + 4, 64, true);
  dv.setUint32(buffers.gbufPtr + 8, 0, true);
  const rc = api.ghostty_render_state_row_cells_get(
    buffers.rowCells,
    GhosttyRenderStateRowCellsData.GRAPHEMES_UTF8,
    buffers.gbufPtr,
  );
  if (api.memory.buffer !== buf) {
    buf = api.memory.buffer;
    dv = new DataView(buf);
  }
  const len = dv.getUint32(buffers.gbufPtr + 8, true);
  if (rc !== GhosttyResult.SUCCESS || len === 0) {
    return null;
  }
  const u8 = new Uint8Array(buf);
  if (len === 1) {
    const code = u8[buffers.utf8Ptr] ?? 0;
    if (code < 0x80) {
      return String.fromCharCode(code);
    }
  }
  return decoder.decode(u8.subarray(buffers.utf8Ptr, buffers.utf8Ptr + len));
}

/**
 * Paints the cells of the row iterator's current row at `rowY`.
 *
 * The wide-character kind sits at bits 42..43 of the packed u64 cell (bits 10..11 of its high u32),
 * and style flags sit at offset 12 of the 16-byte style struct.
 */
export function paintRowCells(paint: RowPaintContext, rowY: number): void {
  const { api, buffers, ctx, metrics, cell, fontBase, fgRgb, bgRgb, colours } = paint;
  const cellW = metrics.width;
  const cellH = metrics.height;
  const ascent = metrics.ascent;
  const fontNormal = `400 ${cell.fontSize}px ${fontBase}`;
  const fontBold = `600 ${cell.fontSize}px ${fontBase}`;
  const fontItalic = `italic 400 ${cell.fontSize}px ${fontBase}`;
  const fontBoldItalic = `italic 600 ${cell.fontSize}px ${fontBase}`;

  let buf = api.memory.buffer;
  let dv = new DataView(buf);
  let u8 = new Uint8Array(buf);
  const syncMem = () => {
    if (api.memory.buffer !== buf) {
      buf = api.memory.buffer;
      dv = new DataView(buf);
      u8 = new Uint8Array(buf);
    }
  };

  dv.setUint32(buffers.handleBufPtr, buffers.rowCells, true);
  api.ghostty_render_state_row_get(
    buffers.rowIt,
    GhosttyRenderStateRowData.CELLS,
    buffers.handleBufPtr,
  );

  let col = 0;
  let lastFont = "";
  let lastFill = "";
  let lastFgKey = -1;
  let lastFgCss = "";
  let lastAlpha = 1;

  const setFill = (css: string) => {
    if (css !== lastFill) {
      ctx.fillStyle = css;
      lastFill = css;
    }
  };

  while (api.ghostty_render_state_row_cells_next(buffers.rowCells) !== 0) {
    api.ghostty_render_state_row_cells_get(
      buffers.rowCells,
      GhosttyRenderStateRowCellsData.RAW,
      buffers.cellRawPtr,
    );
    syncMem();
    const lo32 = dv.getUint32(buffers.cellRawPtr, true);
    const hi32 = dv.getUint32(buffers.cellRawPtr + 4, true);
    if (lo32 === 0 && hi32 === 0) {
      col += 1;
      continue;
    }
    const wideKind = (hi32 >>> 10) & 0x3;
    if (wideKind === GhosttyCellWide.SPACER_TAIL) {
      col += 1;
      continue;
    }
    const spanCols = wideKind === GhosttyCellWide.WIDE ? 2 : 1;
    const contentTag = lo32 & 0x3;
    const rawCodepoint = (lo32 >>> 2) & 0x1f_ff_ff;

    api.ghostty_render_state_row_cells_get(
      buffers.rowCells,
      GhosttyRenderStateRowCellsData.STYLE,
      buffers.stylePtr,
    );
    syncMem();
    const flags = dv.getUint16(buffers.stylePtr + 12, true);
    const bold = (flags & GHOSTTY_STYLE_FLAG_BOLD) !== 0;
    const italic = (flags & GHOSTTY_STYLE_FLAG_ITALIC) !== 0;
    const faint = (flags & GHOSTTY_STYLE_FLAG_FAINT) !== 0;
    const inverse = (flags & GHOSTTY_STYLE_FLAG_INVERSE) !== 0;
    const invisible = (flags & GHOSTTY_STYLE_FLAG_INVISIBLE) !== 0;
    const strike = (flags & GHOSTTY_STYLE_FLAG_STRIKETHROUGH) !== 0;
    const underline = (flags & GHOSTTY_STYLE_UNDERLINE_MASK) !== 0;

    const hasFg =
      api.ghostty_render_state_row_cells_get(
        buffers.rowCells,
        GhosttyRenderStateRowCellsData.FG_COLOR,
        buffers.fgPtr,
      ) === GhosttyResult.SUCCESS;
    const hasBg =
      api.ghostty_render_state_row_cells_get(
        buffers.rowCells,
        GhosttyRenderStateRowCellsData.BG_COLOR,
        buffers.bgPtr,
      ) === GhosttyResult.SUCCESS;
    syncMem();
    let fr = hasFg ? (u8[buffers.fgPtr] ?? fgRgb.r) : fgRgb.r;
    let fg = hasFg ? (u8[buffers.fgPtr + 1] ?? fgRgb.g) : fgRgb.g;
    let fb = hasFg ? (u8[buffers.fgPtr + 2] ?? fgRgb.b) : fgRgb.b;

    let drawBg = hasBg;
    let br = hasBg ? (u8[buffers.bgPtr] ?? bgRgb.r) : bgRgb.r;
    let bg = hasBg ? (u8[buffers.bgPtr + 1] ?? bgRgb.g) : bgRgb.g;
    let bb = hasBg ? (u8[buffers.bgPtr + 2] ?? bgRgb.b) : bgRgb.b;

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

    if (drawBg && !inverse && br === bgRgb.r && bg === bgRgb.g && bb === bgRgb.b) {
      drawBg = false;
    }
    if (drawBg) {
      if (lastAlpha !== 1) {
        ctx.globalAlpha = 1;
        lastAlpha = 1;
      }
      setFill(rgbCss(br, bg, bb));
      ctx.fillRect(x, rowY, Math.ceil(w), cellH);
    }

    let glyph: string | null = null;
    if (!invisible) {
      if (contentTag === 0) {
        if (rawCodepoint > 0x20) {
          glyph =
            rawCodepoint < 0x80
              ? String.fromCharCode(rawCodepoint)
              : String.fromCodePoint(rawCodepoint);
        }
      } else if (contentTag === 1) {
        dv.setUint32(buffers.gbufPtr, buffers.utf8Ptr, true);
        dv.setUint32(buffers.gbufPtr + 4, 64, true);
        dv.setUint32(buffers.gbufPtr + 8, 0, true);
        const rc = api.ghostty_render_state_row_cells_get(
          buffers.rowCells,
          GhosttyRenderStateRowCellsData.GRAPHEMES_UTF8,
          buffers.gbufPtr,
        );
        syncMem();
        const len = dv.getUint32(buffers.gbufPtr + 8, true);
        if (rc === GhosttyResult.SUCCESS && len > 0) {
          glyph = decoder.decode(u8.subarray(buffers.utf8Ptr, buffers.utf8Ptr + len));
        }
      }
    }

    if (glyph !== null && glyph !== " ") {
      const fontSpec = italic ? (bold ? fontBoldItalic : fontItalic) : bold ? fontBold : fontNormal;
      if (fontSpec !== lastFont) {
        ctx.font = fontSpec;
        lastFont = fontSpec;
      }
      const useLift = colours !== null && !inverse && !drawBg;
      const fgKey = (fr << 17) | (fg << 9) | (fb << 1) | (useLift ? 1 : 0);
      if (fgKey !== lastFgKey) {
        lastFgKey = fgKey;
        lastFgCss = useLift ? colours.css(fr, fg, fb) : rgbCss(fr, fg, fb);
      }
      setFill(lastFgCss);
      const alpha = faint ? 0.55 : 1;
      if (alpha !== lastAlpha) {
        ctx.globalAlpha = alpha;
        lastAlpha = alpha;
      }
      if (glyph.length !== 1 || !drawBoxDrawing(ctx, glyph.charCodeAt(0), x, rowY, w, cellH)) {
        ctx.fillText(glyph, x, rowY + ascent);
      }
    }

    if (underline || strike) {
      if (lastAlpha !== 1) {
        ctx.globalAlpha = 1;
        lastAlpha = 1;
      }
      setFill(rgbCss(fr, fg, fb));
      if (underline) {
        ctx.fillRect(x, rowY + ascent + 2, Math.ceil(w), 1);
      }
      if (strike) {
        ctx.fillRect(x, rowY + Math.round(cellH * 0.52), Math.ceil(w), 1);
      }
    }

    col += spanCols;
  }

  if (lastAlpha !== 1) {
    ctx.globalAlpha = 1;
  }
}

/** Paints the highlighted selection rectangle on scrollback line `line` at `rowY`. */
export function paintRowSelection(
  ctx: CanvasRenderingContext2D,
  span: GridSpan | null,
  cols: number,
  metrics: CellMetrics,
  line: number,
  rowY: number,
): void {
  if (!span || line < span.start.line || line > span.end.line) {
    return;
  }
  const from = line === span.start.line ? span.start.col : 0;
  const to = line === span.end.line ? span.end.col : cols;
  if (to <= from) {
    return;
  }
  ctx.fillStyle = SELECTION_FILL;
  ctx.fillRect(from * metrics.width, rowY, (to - from) * metrics.width, metrics.height);
}
