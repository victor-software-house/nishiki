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

export interface HudSnapshot {
  readonly pass: number;
  readonly frameIdx: number;
  readonly frameCount: number;
  readonly chunks: number;
  readonly totalChunks: number;
  readonly bytes: number;
  readonly totalBytes: number;
  readonly elapsedMs: number;
  readonly totalDurationMs: number;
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
  totalDurationMs: 0,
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
const TIMELINE_CACHE_MAX = 4;
const TIMELINE_CACHE_MAX_BYTES = 8 * 1024 * 1024;

interface CachedTimeline {
  readonly frames: ReadonlyArray<CompareFrame>;
  readonly bytes: number;
}

function estimateTimelineBytes(frames: ReadonlyArray<CompareFrame>): number {
  let total = 0;
  for (const frame of frames) {
    total += (frame.fast.ansi.length + frame.zero.ansi.length) * 2;
  }
  return total;
}

/**
 * Imperative high-frequency frame store and Ghostty viewport bridge.
 * Stores a fixed upfront timeline with known duration and frame count.
 * Supports free scrubbing, looping back to frame 0, and a timeline cache.
 */
class LabRuntime {
  frames: ReadonlyArray<CompareFrame> = [];
  flickers: Array<FlickerEntry> = [];
  generation = 0;
  currentPass = 1;
  currentIdx = -1;
  totalDurationMs = 0;
  paused = false;
  loopEnabled = true;
  tabVisible = true;
  needsWarmWrite = true;

  fastLatency: Array<number> = [];
  zeroLatency: Array<number> = [];

  fastTerm: GhosttyViewport | null = null;
  zeroTerm: GhosttyViewport | null = null;
  ptyTerm: GhosttyViewport | null = null;
  ptyWs: WebSocket | null = null;

  private readonly timelineCache = new Map<string, CachedTimeline>();
  private timelineCacheBytes = 0;
  private playbackTimer: ReturnType<typeof setTimeout> | null = null;
  private onTickCb: ((snap: HudSnapshot) => void) | null = null;
  private onEndedCb: (() => void) | null = null;
  private sparkDraw: (() => void) | null = null;

  registerSparkline(draw: (() => void) | null): void {
    this.sparkDraw = draw;
    draw?.();
  }

  getCachedTimeline(key: string): ReadonlyArray<CompareFrame> | undefined {
    const hit = this.timelineCache.get(key);
    if (hit) {
      // Refresh LRU ordering.
      this.timelineCache.delete(key);
      this.timelineCache.set(key, hit);
    }
    return hit?.frames;
  }

  setCachedTimeline(key: string, frames: ReadonlyArray<CompareFrame>): void {
    const existing = this.timelineCache.get(key);
    if (existing) {
      this.timelineCacheBytes -= existing.bytes;
      this.timelineCache.delete(key);
    }
    const bytes = estimateTimelineBytes(frames);
    if (bytes > TIMELINE_CACHE_MAX_BYTES) {
      return;
    }
    while (
      this.timelineCache.size >= TIMELINE_CACHE_MAX ||
      this.timelineCacheBytes + bytes > TIMELINE_CACHE_MAX_BYTES
    ) {
      const oldestKey = this.timelineCache.keys().next().value;
      if (oldestKey === undefined) {
        break;
      }
      const oldest = this.timelineCache.get(oldestKey);
      if (oldest) {
        this.timelineCacheBytes -= oldest.bytes;
      }
      this.timelineCache.delete(oldestKey);
    }
    this.timelineCache.set(key, { frames, bytes });
    this.timelineCacheBytes += bytes;
  }

  resetRun(): void {
    this.stopTimer();
    this.frames = [];
    this.flickers = [];
    this.fastLatency = [];
    this.zeroLatency = [];
    this.currentPass = 1;
    this.currentIdx = -1;
    this.totalDurationMs = 0;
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

  /**
   * Loads the complete fixed timeline upfront so duration, frame count, and
   * flicker events are known immediately and scrubbing works across [0..N-1].
   */
  loadTimeline(frames: ReadonlyArray<CompareFrame>, loop: boolean): HudSnapshot | null {
    this.stopTimer();
    this.frames = frames;
    this.loopEnabled = loop;
    this.currentPass = 1;
    this.currentIdx = -1;
    this.paused = false;
    this.needsWarmWrite = true;
    this.totalDurationMs = frames.at(-1)?.t_ms ?? 0;

    const allFlickers: Array<FlickerEntry> = [];
    for (let idx = 0; idx < frames.length; idx += 1) {
      const frame = frames[idx];
      if (!frame) {
        continue;
      }
      for (const fl of frame.new_flickers) {
        allFlickers.push({ ...fl, frameIdx: idx });
      }
    }
    this.flickers = allFlickers;

    if (frames.length === 0) {
      this.fastLatency = [];
      this.zeroLatency = [];
      this.sparkDraw?.();
      return null;
    }
    return this.paintFrame(0, true);
  }

  private syncSparklineTo(idx: number): void {
    const start = Math.max(0, idx - SPARK_CAP + 1);
    const fast: Array<number> = [];
    const zero: Array<number> = [];
    for (let i = start; i <= idx; i += 1) {
      const f = this.frames[i];
      if (f) {
        fast.push(f.fast.p99_us);
        zero.push(f.zero.p99_us);
      }
    }
    this.fastLatency = fast;
    this.zeroLatency = zero;
    this.sparkDraw?.();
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
    this.syncSparklineTo(clamped);
    return this.snapshotFor(clamped);
  }

  snapshotFor(idx: number): HudSnapshot {
    const f = this.frames[idx];
    if (!f) {
      return EMPTY_HUD;
    }
    return {
      pass: this.currentPass,
      frameIdx: idx,
      frameCount: this.frames.length,
      chunks: f.chunks,
      totalChunks: f.total_chunks,
      bytes: f.bytes,
      totalBytes: f.total_bytes,
      elapsedMs: f.t_ms,
      totalDurationMs: this.totalDurationMs,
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

  attachPlaybackCallbacks(onTick: (snap: HudSnapshot) => void, onEnded: () => void): void {
    this.onTickCb = onTick;
    this.onEndedCb = onEnded;
  }

  setLoop(loop: boolean): void {
    this.loopEnabled = loop;
  }

  setTabVisible(visible: boolean): void {
    this.tabVisible = visible;
    if (!visible) {
      this.stopTimer();
    } else if (!this.paused && this.frames.length > 0) {
      if (this.currentIdx >= 0) {
        this.paintFrame(this.currentIdx, true);
      }
      this.scheduleNext();
    }
  }

  play(): HudSnapshot | null {
    this.stopTimer();
    if (this.frames.length === 0) {
      return null;
    }
    this.paused = false;
    // If sitting at the very end, restart cleanly from frame 0.
    let snap: HudSnapshot | null = null;
    if (this.currentIdx >= this.frames.length - 1 || this.currentIdx < 0) {
      if (this.currentIdx >= this.frames.length - 1) {
        this.currentPass += 1;
      }
      snap = this.paintFrame(0, true);
    }
    this.scheduleNext();
    return snap;
  }

  restart(): HudSnapshot | null {
    this.stopTimer();
    this.paused = false;
    this.currentPass = 1;
    if (this.frames.length === 0) {
      return null;
    }
    const snap = this.paintFrame(0, true);
    this.scheduleNext();
    return snap;
  }

  pause(): void {
    this.stopTimer();
    this.paused = true;
  }

  /**
   * Free scrubbing at any time: jumps directly to `frameIdx` without growing
   * the timeline or forcing a reset. If playing, playback continues smoothly
   * from the new position.
   */
  scrubTo(frameIdx: number): HudSnapshot | null {
    if (this.frames.length === 0) {
      return null;
    }
    this.stopTimer();
    const snap = this.paintFrame(frameIdx, false);
    if (!this.paused && this.tabVisible) {
      this.scheduleNext();
    }
    return snap;
  }

  private scheduleNext(): void {
    this.stopTimer();
    if (this.paused || !this.tabVisible || this.frames.length === 0) {
      return;
    }
    const curIdx = this.currentIdx < 0 ? 0 : this.currentIdx;
    const curFrame = this.frames[curIdx];
    const nextFrame = this.frames[curIdx + 1];

    if (nextFrame && curFrame) {
      const delay = Math.max(16, Math.min(220, Math.round(nextFrame.t_ms - curFrame.t_ms)));
      this.playbackTimer = setTimeout(() => {
        if (this.paused || !this.tabVisible) {
          return;
        }
        const snap = this.paintFrame(curIdx + 1, false);
        if (snap) {
          this.onTickCb?.(snap);
        }
        this.scheduleNext();
      }, delay);
      return;
    }

    // Reached the final frame of the timeline.
    if (this.loopEnabled) {
      this.playbackTimer = setTimeout(() => {
        if (this.paused || !this.tabVisible) {
          return;
        }
        this.currentPass += 1;
        const snap = this.paintFrame(0, true);
        if (snap) {
          this.onTickCb?.(snap);
        }
        this.scheduleNext();
      }, 650);
    } else {
      this.paused = true;
      this.onEndedCb?.();
    }
  }

  stopTimer(): void {
    if (this.playbackTimer !== null) {
      clearTimeout(this.playbackTimer);
      this.playbackTimer = null;
    }
  }
}

export const labRuntime = new LabRuntime();
