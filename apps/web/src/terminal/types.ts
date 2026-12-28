/** Turns a terminal cell colour into the CSS colour that reads on the glass. */
export interface ColourLift {
  css(r: number, g: number, b: number): string;
}
/** The caret as painted in the last frame, in CSS pixels from the terminal's top left. */
export interface CaretSample {
  readonly col: number;
  readonly row: number;
  readonly x: number;
  readonly y: number;
  readonly cellW: number;
  readonly cellH: number;
}
