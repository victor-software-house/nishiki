import type { Chapter, Cloth, Metrics, Scenario } from "@/engine/protocol";
import type { Highlighted, Style } from "@/engine/wasm";

/** What the page draws of a highlighted text. */
export interface Painted extends Pick<Highlighted, "themeFg" | "styles"> {
  readonly lines: ReadonlyArray<Pick<Highlighted["lines"][number], "text" | "runs">>;
}
/** One highlighted file of the stream. */
export interface Part {
  readonly scenario: Scenario;
  readonly file: string;
  readonly doc: Painted;
  readonly bytes: number;
}
export interface Row {
  readonly kind: "code" | "title";
  /** Byte offset of the row in the stream; `ends[i]` is the byte after character i. */
  readonly start: number;
  readonly ends: Uint32Array;
  readonly text: string;
  /** Character offsets into `text`, as character i may take two units. */
  readonly at: Uint32Array;
  readonly runs: ReadonlyArray<{
    readonly from: number;
    readonly to: number;
    readonly style: Style | null;
  }>;
  /** Line number, or 0 on a wrapped row. */
  readonly number: number;
  readonly part: number;
}

const byteLength = (cp: number) => (cp < 0x80 ? 1 : cp < 0x8_00 ? 2 : cp < 0x1_00_00 ? 3 : 4);
const blank = (part: number, start: number, kind: Row["kind"] = "code", text = ""): Row => ({
  kind,
  start,
  ends: new Uint32Array(),
  text,
  at: new Uint32Array(),
  runs: [],
  number: 0,
  part,
});

/** Wraps every part to `cols` columns, with a titled gap between files. */
export function layRows(parts: ReadonlyArray<Part>, cols: number): Array<Row> {
  const rows: Array<Row> = [];
  let at = 0;
  parts.forEach((part, p) => {
    if (p > 0) {
      rows.push(blank(p, at), blank(p, at, "title", part.file), blank(p, at));
    }
    const styles = new Map(part.doc.styles.map((s) => [s.id, s]));
    part.doc.lines.forEach((line, n) => {
      const chars: Array<string> = [];
      const ids: Array<number> = [];
      const ends: Array<number> = [];
      const begin = at;
      let unit = 0;
      let run = 0;
      for (const char of line.text.replace(/\n$/, "")) {
        while (run < line.runs.length - 1) {
          const current = line.runs[run];
          if (!current || unit < current.endUtf16) {
            break;
          }
          run++;
        }
        const r = line.runs[run];
        chars.push(char);
        ids.push(r && unit >= r.startUtf16 && unit < r.endUtf16 ? r.styleId : -1);
        const cp = char.codePointAt(0);
        if (cp !== undefined) {
          at += byteLength(cp);
        }
        ends.push(at);
        unit += char.length;
      }
      // Wrapped rows hang under the line's own indent, and code a step further in than prose.
      const code = !part.file.endsWith(".md") && /[({=;]/.test(line.text);
      const indent = Math.min(
        cols >> 2,
        Math.max(
          0,
          chars.findIndex((c) => c !== " "),
        ) + (code ? (cols < 60 ? 2 : 4) : 0),
      );
      for (let i = 0; i === 0 || i < chars.length;) {
        const hang = i ? " ".repeat(Math.max(0, indent)) : "";
        const room = cols - hang.length;
        let to = Math.min(chars.length, i + room);
        if (to < chars.length) {
          const space = chars.lastIndexOf(" ", to);
          if (space > i + room * 0.4) {
            to = space + 1;
          }
        }
        const runs: Array<{ from: number; to: number; style: Style | null }> = [];
        for (let c = i; c < to;) {
          let e = c + 1;
          while (e < to && ids[e] === ids[c]) {
            e++;
          }
          const styleId = ids[c];
          runs.push({
            from: hang.length + c - i,
            to: hang.length + e - i,
            style: styleId !== undefined ? (styles.get(styleId) ?? null) : null,
          });
          c = e;
        }
        const shown = [...Array<string>(hang.length).fill(" "), ...chars.slice(i, to)];
        const offsets = new Uint32Array(shown.length + 1);
        shown.forEach((c, k) => {
          offsets[k + 1] = (offsets[k] ?? 0) + c.length;
        });
        const start = i ? (ends[i - 1] ?? begin) : begin;
        rows.push({
          kind: "code",
          start,
          text: shown.join(""),
          at: offsets,
          runs,
          part: p,
          number: i ? 0 : n + 1,
          ends: Uint32Array.from([...Array<number>(hang.length).fill(start), ...ends.slice(i, to)]),
        });
        if (to === i) {
          break;
        }
        i = to;
      }
      at += 1;
    });
    at = parts.slice(0, p + 1).reduce((sum, q) => sum + q.bytes, 0);
  });
  return rows;
}

export function chaptersOf(parts: ReadonlyArray<Part>): Array<Chapter> {
  const total = parts.reduce((sum, p) => sum + p.bytes, 0);
  let at = 0;
  return parts.map((p) => {
    const from = at / total;
    at += p.bytes;
    return { scenario: p.scenario.id, file: p.file, from };
  });
}

/** The document as cloth: one thread per line, its coloured runs from the first column to the last. */
export function weave(
  docs: ReadonlyArray<{ readonly doc: Painted; readonly bytes: number }>,
  columns = 76,
): Cloth {
  const threads: Array<Array<[number, number, string | null]>> = [];
  const starts: Array<number> = [];
  const encoder = new TextEncoder();
  const total = docs.reduce((sum, d) => sum + d.bytes, 0) || 1;
  let base = 0;
  for (const { doc, bytes } of docs) {
    const colour = new Map(doc.styles.map((s) => [s.id, s.fg]));
    let at = base;
    for (const line of doc.lines) {
      starts.push(at / total);
      const thread: Array<[number, number, string | null]> = [];
      for (const run of line.runs) {
        const text = line.text.slice(run.startUtf16, run.endUtf16);
        if (!text.trim()) {
          continue;
        }
        const from = run.startUtf16 + (text.length - text.trimStart().length);
        const to = run.endUtf16 - (text.length - text.trimEnd().length);
        const fg = colour.get(run.styleId)?.toLowerCase();
        if (from < columns) {
          thread.push([
            from / columns,
            Math.min(1, to / columns),
            fg === undefined || fg === "" || fg === doc.themeFg.toLowerCase() ? null : fg,
          ]);
        }
      }
      threads.push(thread);
      at += encoder.encode(line.text.replace(/\n$/, "")).length + 1;
    }
    base += bytes;
  }
  return { threads, starts, plain: docs[0]?.doc.themeFg ?? "#ffffff" };
}

export const columnsFor = (width: number, cell: number, m: Metrics) =>
  Math.max(16, Math.floor((width - m.padX * 2 - m.gutter) / cell));
