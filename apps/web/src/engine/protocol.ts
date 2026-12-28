import type { Part } from "@/engine/rows";

export interface Metrics {
  readonly fontSize: number;
  readonly lineHeight: number;
  readonly padX: number;
  /** Space above the first row and under the writing row. */
  readonly padTop: number;
  readonly padBottom: number;
  /** Width of the line number column; 0 hides it. */
  readonly gutter: number;
  /** Height kept free above the first row for a heading that scrolls with the text. */
  readonly lead: number;
  /** Heights at the top and the bottom of the canvas that lie under other panes. */
  readonly insetTop: number;
  readonly insetBottom: number;
}
export interface ThemeEntry {
  readonly name: string;
  readonly scheme: "dark" | "light";
  readonly fg: string;
  readonly bg: string;
  readonly swatches: readonly [string, string, string, string];
}
export interface Scenario {
  readonly id: string;
  readonly label: string;
  readonly language: string;
}
export interface Catalog {
  readonly themes: ReadonlyArray<ThemeEntry>;
  readonly scenarios: ReadonlyArray<Scenario>;
  readonly languages: ReadonlyArray<{ readonly id: string }>;
}
/** One file of the document being streamed. */
export interface Chapter {
  readonly scenario: string;
  readonly file: string;
  /** Share of the stream where the file starts, from 0 to 1. */
  readonly from: number;
}
/** The document as threads: one per line, `[from, to, colour]` for each run, and no colour for plain text. */
export interface Cloth {
  readonly threads: ReadonlyArray<ReadonlyArray<readonly [number, number, string | null]>>;
  /** The colour of plain text. */
  readonly plain: string;
  /** Share of the document where each thread starts. */
  readonly starts: ReadonlyArray<number>;
}
/** The stream as the last frame painted it. */
export interface Reading {
  readonly ms: number;
  readonly totalMs: number;
  readonly bytes: number;
  readonly totalBytes: number;
  readonly playing: boolean;
  readonly done: boolean;
  readonly chapter: number;
  /** Lines written so far. */
  readonly line: number;
  readonly scrollTop: number;
  readonly contentHeight: number;
  readonly following: boolean;
  /**
   * How long nishiki took to lex and render the whole stream, chunk by chunk, in milliseconds.
   * Measured in this browser when the document opens.
   */
  readonly passMs: number;
  /** Frames painted over the last second. */
  readonly fps: number;
}
export interface Options {
  /** A scenario, or `all` for every one in turn. */
  readonly scenario: string;
  readonly theme: string;
  readonly tps: number;
  readonly loop: boolean;
  readonly sparks: boolean;
  /** The torch's colour, and whether it burns on a light ground. */
  readonly accent: string;
  readonly metrics: Metrics;
}
/** Where the canvas sits in the viewport, and the size of both. */
export interface Place {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
  readonly viewWidth: number;
  readonly viewHeight: number;
  readonly dpr: number;
}
/** The torch crossing a word on the page: from `x` to `x + width`, between two instants. */
export interface Strike {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly start: number;
  readonly end: number;
}
export type ToOpener =
  | { readonly kind: "start"; readonly base: string }
  | {
      readonly kind: "open";
      readonly id: number;
      readonly scenario: string;
      readonly theme: string;
      readonly tps: number;
    };
export type FromOpener =
  | { readonly kind: "ready"; readonly catalog: Catalog; readonly module: WebAssembly.Module }
  | {
      readonly kind: "document";
      readonly id: number;
      readonly theme: ThemeEntry;
      readonly parts: ReadonlyArray<Part>;
      readonly passMs: number;
      readonly chapters: ReadonlyArray<Chapter>;
      readonly cloth: Cloth;
    }
  | { readonly kind: "error"; readonly message: string };
