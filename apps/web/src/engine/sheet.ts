import type { Metrics, ThemeEntry } from "@/engine/protocol";
import { columnsFor, layRows } from "@/engine/rows";
import type { Part, Row } from "@/engine/rows";
import type { Style } from "@/engine/wasm";

/** The signs Fira Code draws as one when they stand together, as in =>, www and 0xff. */
const JOINS = String.raw`=<>-!|/.:;#?~{}[]()%@&+*\$_^wx0123456789`;
const family = '"Fira Lines", "Fira Code", ui-monospace, Menlo, monospace';

/**
 * The rows near the window, painted once each and copied from then on, so a frame costs a few
 * copies whatever the text is. A row is painted again only while it is being written.
 */
export class Sheet {
  rows: Array<Row> = [];
  /** Width of a character, height of a row, and that height in device pixels. */
  cell = 8;
  line = 24;
  slot = 24;
  columns = 80;
  private readonly image = document.createElement("canvas");
  private readonly ink: CanvasRenderingContext2D;
  private slots: Array<{ row: number; shown: number }> = [];
  private width = 0;
  private dpr = 1;
  private metrics!: Metrics;
  private theme!: ThemeEntry;

  constructor() {
    const ink = this.image.getContext("2d");
    if (!ink) {
      throw new Error("2D canvas context unavailable");
    }
    this.ink = ink;
  }

  lay(
    parts: ReadonlyArray<Part>,
    theme: ThemeEntry,
    metrics: Metrics,
    width: number,
    height: number,
    dpr: number,
  ): void {
    this.metrics = metrics;
    this.theme = theme;
    this.width = width;
    this.dpr = dpr;
    this.ink.font = `400 ${metrics.fontSize}px ${family}`;
    this.cell = this.ink.measureText("M".repeat(40)).width / 40;
    this.slot = Math.round(metrics.lineHeight * dpr);
    this.line = this.slot / dpr;
    this.columns = columnsFor(width, this.cell, metrics);
    this.rows = layRows(parts, this.columns);
    const count = Math.ceil(height / this.line) + 3;
    this.image.width = Math.max(1, Math.round(width * dpr));
    this.image.height = count * this.slot;
    this.slots = Array.from({ length: count }, () => ({ row: -1, shown: -1 }));
  }

  /** The row being written once `bytes` are out, and how many of its characters show. */
  at(bytes: number): { readonly row: number; readonly shown: number } {
    let lo = 0;
    let hi = this.rows.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      const midRow = this.rows[mid];
      if (midRow && midRow.start <= bytes) {
        lo = mid;
      } else {
        hi = mid - 1;
      }
    }
    const row = this.rows[lo];
    if (!row) {
      return { row: lo, shown: 0 };
    }
    const { ends } = row;
    let from = 0;
    let to = ends.length;
    while (from < to) {
      const mid = (from + to) >> 1;
      const end = ends[mid];
      if (end !== undefined && end <= bytes) {
        from = mid + 1;
      } else {
        to = mid;
      }
    }
    return { row: lo, shown: from };
  }

  /** Copies rows `first` to `last` onto `ctx`, the first row of all standing at `origin`, in device pixels. */
  copy(
    ctx: CanvasRenderingContext2D,
    first: number,
    last: number,
    shown: number,
    writing: number,
    origin: number,
  ): void {
    for (let i = first; i <= last; i++) {
      this.paint(i, i === writing ? shown : (this.rows[i]?.ends.length ?? 0));
    }
    const { slot, slots, image } = this;
    for (let i = first; i <= last;) {
      const s = i % slots.length;
      const n = Math.min(last - i + 1, slots.length - s);
      ctx.drawImage(
        image,
        0,
        s * slot,
        image.width,
        n * slot,
        0,
        origin + i * slot,
        image.width,
        n * slot,
      );
      i += n;
    }
  }

  private font(style: Style | null): string {
    return `${style?.italic === true ? "italic " : ""}${style?.bold === true ? 650 : 400} ${this.metrics.fontSize}px ${family}`;
  }

  private paint(index: number, shown: number): void {
    const { ink, slots, line, cell, width, dpr, theme } = this;
    const slot = slots[index % slots.length];
    if (!slot || (slot.row === index && slot.shown === shown)) {
      return;
    }
    const row = this.rows[index];
    if (!row) {
      return;
    }
    let more = slot.row === index && shown > slot.shown ? slot.shown : 0;
    // A sign that joins the one before it, as in =>, is drawn again with it.
    const from = more;
    while (more > 0) {
      const curAt = row.at[more];
      const prevAt = row.at[more - 1];
      const curCh = curAt !== undefined ? (row.text[curAt] ?? "") : "";
      const prevCh = prevAt !== undefined ? row.text[prevAt] : undefined;
      if (prevCh === undefined || !JOINS.includes(curCh) || !JOINS.includes(prevCh)) {
        break;
      }
      more--;
    }
    slot.row = index;
    slot.shown = shown;
    const { padX, gutter, fontSize } = this.metrics;
    const mid = line / 2 + 0.5;
    const left = padX + gutter;
    ink.setTransform(dpr, 0, 0, dpr, 0, (index % slots.length) * this.slot);
    // Line-drawing characters are taller than a row, so that they meet from row to row. Each ends with its own row.
    ink.save();
    ink.beginPath();
    ink.rect(0, 0, width, line);
    ink.clip();
    if (!more) {
      ink.clearRect(0, 0, width, line);
    }
    ink.textBaseline = "middle";
    if (row.kind === "title") {
      ink.font = `500 ${fontSize - 2}px ${family}`;
      ink.fillStyle = theme.fg;
      ink.globalAlpha = 0.72;
      ink.fillText(row.text, left, mid);
      const from = left + ink.measureText(row.text).width + 16;
      ink.globalAlpha = 0.16;
      ink.fillRect(from, Math.round(mid * dpr) / dpr, Math.max(0, width - padX - from), 1 / dpr);
      ink.globalAlpha = 1;
      ink.restore();
      return;
    }
    if (more < from) {
      ink.clearRect(left + more * cell, 0, (from - more) * cell, line);
    }
    if (!more && gutter && row.number) {
      ink.font = `400 ${fontSize - 2}px ${family}`;
      ink.fillStyle = theme.fg;
      ink.globalAlpha = theme.scheme === "light" ? 0.66 : 0.56;
      ink.textAlign = "right";
      ink.fillText(String(row.number), left - 22, mid);
      ink.textAlign = "left";
      ink.globalAlpha = 1;
    }
    // While a row is written, only its new characters are drawn.
    for (const run of row.runs) {
      if (run.to <= more) {
        continue;
      }
      if (run.from >= shown) {
        break;
      }
      const from = Math.max(run.from, more);
      const to = Math.min(run.to, shown);
      const x = left + from * cell;
      ink.font = this.font(run.style);
      ink.fillStyle = run.style?.fg ?? theme.fg;
      ink.fillText(row.text.slice(row.at[from], row.at[to]), x, mid);
      if (run.style?.underline === true) {
        ink.fillRect(x, mid + fontSize * 0.52, (to - from) * cell, 1);
      }
      if (run.style?.strike === true) {
        ink.fillRect(x, mid, (to - from) * cell, 1);
      }
    }
    ink.restore();
  }
}
