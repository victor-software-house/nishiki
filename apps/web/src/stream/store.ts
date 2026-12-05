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
  readonly paused: boolean;
  readonly computeMs: number;
  readonly error: string | null;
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
  paused: false,
  computeMs: 0,
  error: null,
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
};

type HudListener = (snap: HudSnapshot) => void;

const SPARK_CAP = 96;
const TIMELINE_CACHE_MAX = 4;
const TIMELINE_CACHE_MAX_BYTES = 8 * 1024 * 1024;

interface CachedTimeline {
  readonly frames: ReadonlyArray<CompareFrame>;
  readonly computeMs: number;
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
 * Pushes 60fps HUD, scrubber, and sparkline updates directly to DOM listeners
 * without triggering Effect UI view reconciliation.
 */
class LabRuntime {
  frames: ReadonlyArray<CompareFrame> = [];
  flickers: Array<FlickerEntry> = [];
  generation = 0;
  currentPass = 1;
  currentIdx = -1;
  totalDurationMs = 0;
  lastComputeMs = 0;
  lastError: string | null = null;
  paused = false;
  loopEnabled = true;
  tabVisible = true;
  needsWarmWrite = true;

  fastLatency: Array<number> = [];
  zeroLatency: Array<number> = [];

  fastTerm: GhosttyViewport | null = null;
  zeroTerm: GhosttyViewport | null = null;

  private readonly timelineCache = new Map<string, CachedTimeline>();
  private timelineCacheBytes = 0;
  private playbackTimer: ReturnType<typeof setTimeout> | null = null;
  private onEndedCb: (() => void) | null = null;
  private sparkDraw: (() => void) | null = null;
  private readonly hudListeners = new Set<HudListener>();

  registerSparkline(draw: (() => void) | null): void {
    this.sparkDraw = draw;
    draw?.();
  }

  subscribeHud(listener: HudListener): () => void {
    this.hudListeners.add(listener);
    listener(this.currentSnapshot());
    return () => {
      this.hudListeners.delete(listener);
    };
  }

  private emitHud(snap: HudSnapshot): void {
    for (const listener of this.hudListeners) {
      listener(snap);
    }
  }

  currentSnapshot(): HudSnapshot {
    if (this.currentIdx < 0 || this.frames.length === 0) {
      return { ...EMPTY_HUD, paused: this.paused, error: this.lastError };
    }
    return this.snapshotFor(this.currentIdx);
  }

  beginGeneration(): number {
    this.stopTimer();
    this.lastError = null;
    this.generation += 1;
    this.emitHud(this.currentSnapshot());
    return this.generation;
  }

  setError(message: string): void {
    this.stopTimer();
    this.lastError = message;
    this.emitHud(this.currentSnapshot());
  }

  getCachedTimeline(
    key: string,
  ): { readonly frames: ReadonlyArray<CompareFrame>; readonly computeMs: number } | undefined {
    const hit = this.timelineCache.get(key);
    if (hit) {
      this.timelineCache.delete(key);
      this.timelineCache.set(key, hit);
      return { frames: hit.frames, computeMs: hit.computeMs };
    }
    return undefined;
  }

  setCachedTimeline(key: string, frames: ReadonlyArray<CompareFrame>, computeMs: number): void {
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
    this.timelineCache.set(key, { frames, computeMs, bytes });
    this.timelineCacheBytes += bytes;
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
   * flicker events are known immediately and scrubbing spans [0..N-1].
   */
  loadTimeline(
    frames: ReadonlyArray<CompareFrame>,
    loop: boolean,
    computeMs: number,
  ): HudSnapshot | null {
    this.stopTimer();
    this.frames = frames;
    this.loopEnabled = loop;
    this.lastComputeMs = computeMs;
    this.lastError = null;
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
      this.emitHud(EMPTY_HUD);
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
    const snap = this.snapshotFor(clamped);
    this.emitHud(snap);
    return snap;
  }

  snapshotFor(idx: number): HudSnapshot {
    const f = this.frames[idx];
    if (!f) {
      return { ...EMPTY_HUD, paused: this.paused };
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
      paused: this.paused,
      computeMs: this.lastComputeMs,
      error: this.lastError,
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
    };
  }

  attachEndedCallback(onEnded: () => void): void {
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
        this.paintFrame(this.currentIdx, false);
      }
      this.scheduleNext();
    }
  }

  play(): void {
    this.stopTimer();
    if (this.frames.length === 0) {
      return;
    }
    this.paused = false;
    if (this.currentIdx >= this.frames.length - 1 || this.currentIdx < 0) {
      if (this.currentIdx >= this.frames.length - 1) {
        this.currentPass += 1;
      }
      this.paintFrame(0, true);
    } else {
      this.emitHud(this.currentSnapshot());
    }
    this.scheduleNext();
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
    this.emitHud(this.currentSnapshot());
  }

  step(delta: number): boolean {
    if (this.frames.length === 0) {
      return false;
    }
    this.stopTimer();
    this.paused = true;
    const base = this.currentIdx < 0 ? (delta > 0 ? 0 : this.frames.length - 1) : this.currentIdx;
    this.paintFrame(base + delta, false);
    return true;
  }

  /**
   * Free scrubbing at any time: jumps directly to `frameIdx` without growing
   * the timeline or triggering virtual-DOM diffs. If playing, playback
   * resumes smoothly from the scrubbed frame.
   */
  scrubTo(frameIdx: number): void {
    if (this.frames.length === 0) {
      return;
    }
    this.stopTimer();
    this.paintFrame(frameIdx, false);
    if (!this.paused && this.tabVisible) {
      this.scheduleNext();
    }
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
        this.paintFrame(curIdx + 1, false);
        this.scheduleNext();
      }, delay);
      return;
    }

    if (this.loopEnabled) {
      this.playbackTimer = setTimeout(() => {
        if (this.paused || !this.tabVisible) {
          return;
        }
        this.currentPass += 1;
        this.paintFrame(0, true);
        this.scheduleNext();
      }, 600);
    } else {
      this.paused = true;
      this.emitHud(this.currentSnapshot());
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
