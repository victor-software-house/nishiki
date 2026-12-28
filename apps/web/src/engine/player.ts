import type { Part } from "@/engine/rows";
import type { Nishiki } from "@/engine/wasm";

/**
 * Plays a document at a token rate. nishiki lexes each chunk as its time comes, one session per
 * file, and says how many bytes are out.
 */
export class Player {
  parts: ReadonlyArray<Part> = [];
  ms = 0;
  bytes = 0;
  totalMs = 1;
  totalBytes = 1;
  playing = false;
  done = false;
  private theme = "";
  private tps = 150;
  private spans: ReadonlyArray<{ readonly ms: number; readonly bytes: number }> = [];
  private session = -1;
  /** How far the stream has come up to speed, from 0 to 1. */
  private warm = 0;
  private readonly nishiki: Nishiki;

  constructor(nishiki: Nishiki) {
    this.nishiki = nishiki;
  }

  get running(): boolean {
    return this.playing && !this.done;
  }

  load(parts: ReadonlyArray<Part>, theme: string, tps: number): void {
    this.parts = parts;
    this.theme = theme;
    this.pace(tps);
  }

  /** Learns every file's length at this speed. The place in the stream stays where it was. */
  pace(tps: number): void {
    this.tps = tps;
    if (!this.parts.length) {
      return;
    }
    const share = this.ms / this.totalMs;
    this.spans = this.parts.map((part) => {
      const { totalDurationMs, totalBytes } = this.begin(part);
      return { ms: totalDurationMs, bytes: totalBytes };
    });
    this.session = this.parts.length - 1;
    this.totalMs = this.spans.reduce((sum, s) => sum + s.ms, 0);
    this.totalBytes = this.spans.reduce((sum, s) => sum + s.bytes, 0);
    this.ms = share * this.totalMs;
    this.advance();
  }

  private begin(part: Part) {
    return this.nishiki.open({ scenario: part.scenario.id, theme: this.theme, tps: this.tps });
  }

  seek(ms: number): void {
    this.ms = Math.max(0, Math.min(this.totalMs, ms));
    this.done = false;
    this.warm = 0;
  }

  /** One frame later. The first moments speed up and the last ones slow down. */
  tick(dt: number): void {
    if (this.running) {
      const rise = Math.min(500, this.totalMs * 0.06);
      const fall = Math.min(260, this.totalMs * 0.06);
      this.warm = Math.min(1, this.warm + (dt * 1000) / rise);
      const speed = Math.max(
        0.12,
        Math.min(1 - 0.85 * (1 - this.warm) ** 2, (this.totalMs - this.ms) / fall),
      );
      this.ms = Math.min(this.totalMs, this.ms + dt * 1000 * speed);
    }
    this.advance();
    if (this.ms >= this.totalMs) {
      this.done = true;
    }
  }

  private steppedTo = -1;
  private advance(): void {
    let from = 0;
    let before = 0;
    let index = 0;
    while (index < this.spans.length - 1) {
      const span = this.spans[index];
      if (!span || this.ms < from + span.ms) {
        break;
      }
      from += span.ms;
      before += span.bytes;
      index++;
    }
    if (index !== this.session) {
      const part = this.parts[index];
      if (part) {
        this.begin(part);
      }
      this.session = index;
      this.steppedTo = -1;
    }
    if (this.ms === this.steppedTo) {
      return;
    }
    this.steppedTo = this.ms;
    this.bytes =
      this.ms >= this.totalMs ? this.totalBytes : before + this.nishiki.step(this.ms - from).bytes;
  }
}
