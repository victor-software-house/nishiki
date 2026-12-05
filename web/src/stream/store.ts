import { Schema } from "effect";
import type { GhosttyViewport, ThemePalette } from "@/terminal/ghostty-host";

const LaneMetricsSchema = Schema.Struct({
  mib_s: Schema.Number,
  chunks_s: Schema.Number,
  p99_us: Schema.Number,
  flickers: Schema.Number,
  ansi_bytes: Schema.Number,
  ansi: Schema.String,
});

const RawFlickerSchema = Schema.Struct({
  side: Schema.String,
  chunk: Schema.Number,
  line: Schema.Number,
  cells: Schema.Number,
  text: Schema.String,
  preview: Schema.String,
});

export const CompareFrameSchema = Schema.Struct({
  seq: Schema.Number,
  pass: Schema.Number,
  t_ms: Schema.Number,
  chunks: Schema.Number,
  total_chunks: Schema.Number,
  bytes: Schema.Number,
  total_bytes: Schema.Number,
  total_lines: Schema.Number,
  done: Schema.Boolean,
  fast: LaneMetricsSchema,
  zero: LaneMetricsSchema,
  new_flickers: Schema.Array(RawFlickerSchema),
});

export type LaneMetrics = typeof LaneMetricsSchema.Type;

export interface FlickerEntry {
  readonly side: string;
  readonly chunk: number;
  readonly line: number;
  readonly cells: number;
  readonly text: string;
  readonly preview: string;
  readonly frameIdx: number;
}

export type CompareFrame = typeof CompareFrameSchema.Type;

export function decodeCompareFrame(rawJson: string): CompareFrame {
  const parsed: unknown = JSON.parse(rawJson);
  return Schema.decodeUnknownSync(CompareFrameSchema)(parsed);
}

export interface HudSnapshot {
  readonly pass: number;
  readonly frameIdx: number;
  readonly frameCount: number;
  readonly chunks: number;
  readonly totalChunks: number;
  readonly bytes: number;
  readonly totalBytes: number;
  readonly elapsedMs: number;
  readonly fastMibS: number;
  readonly fastChunksS: number;
  readonly fastP99Us: number;
  readonly fastFlickers: number;
  readonly fastAnsiBytes: number;
  readonly zeroMibS: number;
  readonly zeroChunksS: number;
  readonly zeroP99Us: number;
  readonly zeroFlickers: number;
  readonly zeroAnsiBytes: number;
  readonly flickerEvents: ReadonlyArray<FlickerEntry>;
}

export const EMPTY_HUD: HudSnapshot = {
  pass: 1,
  frameIdx: 0,
  frameCount: 0,
  chunks: 0,
  totalChunks: 0,
  bytes: 0,
  totalBytes: 0,
  elapsedMs: 0,
  fastMibS: 0,
  fastChunksS: 0,
  fastP99Us: 0,
  fastFlickers: 0,
  fastAnsiBytes: 0,
  zeroMibS: 0,
  zeroChunksS: 0,
  zeroP99Us: 0,
  zeroFlickers: 0,
  zeroAnsiBytes: 0,
  flickerEvents: [],
};

const SPARK_CAP = 96;

/**
 * Imperative high-frequency frame store and Ghostty viewport bridge.
 * Keeps large ANSI strings and 60fps ring buffers out of Effect Schema churn
 * while driving both terminals in exact lockstep.
 */
class LabRuntime {
  frames: Array<CompareFrame> = [];
  flickers: Array<FlickerEntry> = [];
  currentPass = 1;
  currentIdx = -1;
  paused = false;
  needsWarmWrite = true;

  fastLatency: Array<number> = [];
  zeroLatency: Array<number> = [];

  fastTerm: GhosttyViewport | null = null;
  zeroTerm: GhosttyViewport | null = null;
  ptyTerm: GhosttyViewport | null = null;

  streamWs: WebSocket | null = null;
  ptyWs: WebSocket | null = null;

  private replayTimer: ReturnType<typeof setTimeout> | null = null;
  private sparkDraw: (() => void) | null = null;

  registerSparkline(draw: (() => void) | null): void {
    this.sparkDraw = draw;
    draw?.();
  }

  resetRun(): void {
    this.stopReplay();
    this.frames = [];
    this.flickers = [];
    this.fastLatency = [];
    this.zeroLatency = [];
    this.currentPass = 1;
    this.currentIdx = -1;
    this.paused = false;
    this.needsWarmWrite = true;
    this.sparkDraw?.();
  }

  applyPalette(pal: ThemePalette): void {
    document.documentElement.style.setProperty("--term-bg", pal.bg);
    document.documentElement.style.setProperty("--term-fg", pal.fg);
    this.fastTerm?.setPalette(pal);
    this.zeroTerm?.setPalette(pal);
    this.needsWarmWrite = true;
  }

  ingestFrame(f: CompareFrame): HudSnapshot | null {
    if (f.pass !== this.currentPass) {
      if (this.paused) {
        return null;
      }
      this.currentPass = f.pass;
      this.frames = [];
      this.flickers = [];
      this.currentIdx = -1;
      this.needsWarmWrite = true;
    }

    const idx = this.frames.length;
    this.frames.push(f);
    for (const fl of f.new_flickers) {
      this.flickers.push({ ...fl, frameIdx: idx });
    }

    this.fastLatency.push(f.fast.p99_us);
    this.zeroLatency.push(f.zero.p99_us);
    if (this.fastLatency.length > SPARK_CAP) {
      this.fastLatency.shift();
    }
    if (this.zeroLatency.length > SPARK_CAP) {
      this.zeroLatency.shift();
    }
    this.sparkDraw?.();

    if (!this.paused && this.replayTimer === null) {
      return this.paintFrame(idx, this.needsWarmWrite);
    }
    return this.snapshotFor(this.currentIdx >= 0 ? this.currentIdx : idx);
  }

  paintFrame(idx: number, warmPass: boolean): HudSnapshot | null {
    if (this.frames.length === 0) {
      return null;
    }
    const clamped = Math.max(0, Math.min(this.frames.length - 1, idx));
    const f = this.frames[clamped];
    if (!f) {
      return null;
    }
    this.currentIdx = clamped;
    this.fastTerm?.writeExactFrame(f.fast.ansi, warmPass);
    this.zeroTerm?.writeExactFrame(f.zero.ansi, warmPass);
    if (warmPass) {
      this.needsWarmWrite = false;
    }
    return this.snapshotFor(clamped);
  }

  snapshotFor(idx: number): HudSnapshot {
    const f = this.frames[idx];
    if (!f) {
      return EMPTY_HUD;
    }
    return {
      pass: f.pass,
      frameIdx: idx,
      frameCount: this.frames.length,
      chunks: f.chunks,
      totalChunks: f.total_chunks,
      bytes: f.bytes,
      totalBytes: f.total_bytes,
      elapsedMs: f.t_ms,
      fastMibS: f.fast.mib_s,
      fastChunksS: f.fast.chunks_s,
      fastP99Us: f.fast.p99_us,
      fastFlickers: f.fast.flickers,
      fastAnsiBytes: f.fast.ansi_bytes,
      zeroMibS: f.zero.mib_s,
      zeroChunksS: f.zero.chunks_s,
      zeroP99Us: f.zero.p99_us,
      zeroFlickers: f.zero.flickers,
      zeroAnsiBytes: f.zero.ansi_bytes,
      flickerEvents: this.flickers,
    };
  }

  sendControl(cmd: "pause" | "resume"): void {
    if (this.streamWs?.readyState === WebSocket.OPEN) {
      this.streamWs.send(cmd);
    }
  }

  pause(): void {
    this.stopReplay();
    this.paused = true;
    this.sendControl("pause");
  }

  resume(onTick: (snap: HudSnapshot) => void): void {
    this.stopReplay();
    this.paused = false;
    if (this.currentIdx >= 0 && this.currentIdx < this.frames.length - 1) {
      const step = () => {
        if (this.paused) {
          return;
        }
        if (this.currentIdx < this.frames.length - 1) {
          const snap = this.paintFrame(this.currentIdx + 1, false);
          if (snap) {
            onTick(snap);
          }
          this.replayTimer = setTimeout(step, 22);
        } else {
          this.replayTimer = null;
          this.sendControl("resume");
        }
      };
      step();
    } else {
      this.sendControl("resume");
    }
  }

  stopReplay(): void {
    if (this.replayTimer !== null) {
      clearTimeout(this.replayTimer);
      this.replayTimer = null;
    }
  }
}

export const labRuntime = new LabRuntime();
