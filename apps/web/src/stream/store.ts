import type { DeadlineMode, FrameCap } from "@/app/model";
import { requestFrame } from "@/stage/frame-clock";
import type { GhosttyViewport, ThemePalette } from "@/terminal/ghostty-viewport";
import type { NishikiWasm, StreamOpenParams, StreamStepResult } from "@/wasm/nishiki-wasm";
import { getNishikiWasmSync, loadNishikiWasm } from "@/wasm/nishiki-wasm";

export interface FlickerEntry {
  readonly side: string;
  readonly chunk: number;
  readonly line: number;
  readonly cells: number;
  readonly text: string;
  readonly preview: string;
  readonly targetMs: number;
}

export interface HudSnapshot {
  readonly pass: number;
  readonly fps: number;
  readonly elapsedMs: number;
  readonly totalDurationMs: number;
  readonly chunks: number;
  readonly totalChunks: number;
  readonly bytes: number;
  readonly totalBytes: number;
  readonly paused: boolean;
  readonly frameLexUs: number;
  readonly error: string | null;
  readonly fastMibS: number;
  readonly fastChunksS: number;
  readonly fastP99Us: number;
  readonly fastFlickers: number;
  readonly fastAnsiBytes: number;
  readonly fastStaleLines: number;
  readonly zeroMibS: number;
  readonly zeroChunksS: number;
  readonly zeroP99Us: number;
  readonly zeroFlickers: number;
  readonly zeroAnsiBytes: number;
  readonly zeroStaleLines: number;
}

export const EMPTY_HUD: HudSnapshot = {
  pass: 1,
  fps: 0,
  elapsedMs: 0,
  totalDurationMs: 0,
  chunks: 0,
  totalChunks: 0,
  bytes: 0,
  totalBytes: 0,
  paused: false,
  frameLexUs: 0,
  error: null,
  fastMibS: 0,
  fastChunksS: 0,
  fastP99Us: 0,
  fastFlickers: 0,
  fastAnsiBytes: 0,
  fastStaleLines: 0,
  zeroMibS: 0,
  zeroChunksS: 0,
  zeroP99Us: 0,
  zeroFlickers: 0,
  zeroAnsiBytes: 0,
  zeroStaleLines: 0,
};

export interface PacingConfig {
  readonly loop: boolean;
  readonly frameCap: FrameCap;
  readonly deadlineMode: DeadlineMode;
  readonly budgetUs: number;
  readonly simLagUs: number;
}

type HudListener = (snap: HudSnapshot) => void;

const SPARK_CAP = 96;
const FPS_WINDOW_MS = 500;
/** How long the finished stream stays on screen before it fades out. */
const LOOP_HOLD_MS = 1250;
/** How long the fade takes before the loop starts over, matching `stage.css`. */
const LOOP_FADE_MS = 550;
/** Steps of the search for the steady start; the window then opens within 1/16384 of the stream. */
const START_SEARCH_STEPS = 14;

function setLoopFade(on: boolean): void {
  document.documentElement.dataset["loopFade"] = String(on);
}

/**
 * Live display-synced (rAF) or uncapped streaming engine backed by stateful
 * `nishiki.wasm` sessions (`nk_stream_open` / `nk_stream_step`).
 * Advances at constant speed along `[0..totalDurationMs]`, renders as many
 * frames per second as configured, and pushes HUD and scrubber updates directly
 * to DOM refs with zero Effect UI view churn.
 */
class LabRuntime {
  flickers: Array<FlickerEntry> = [];
  generation = 0;
  currentPass = 1;
  playheadMs = 0;
  totalDurationMs = 0;
  totalChunks = 0;
  totalBytes = 0;
  paused = false;
  tabVisible = true;
  lastError: string | null = null;
  ready = false;

  pacing: PacingConfig = {
    loop: true,
    frameCap: "raf",
    deadlineMode: "wait",
    budgetUs: 0,
    simLagUs: 0,
  };

  fastLatency: Array<number> = [];
  zeroLatency: Array<number> = [];

  fastTerm: GhosttyViewport | null = null;
  zeroTerm: GhosttyViewport | null = null;

  private wasm: NishikiWasm | null = null;
  private cancelTick: (() => void) | null = null;
  private uncappedChannel: MessageChannel | null = null;
  private uncappedScheduled = false;
  private loopResetTimer: ReturnType<typeof setTimeout> | null = null;
  private lastTickPerfMs = 0;
  private lastStep: StreamStepResult | null = null;
  private scrubbing = false;
  private pendingScrubMs: number | null = null;
  private cancelScrub: (() => void) | null = null;
  private readonly frameTimestamps: Array<number> = [];
  private measuredFps = 0;
  private onEndedCb: (() => void) | null = null;
  private steadyStartMs: number | null = null;
  private measuredFinalKey: string | null = null;
  private measuredFastTerm: GhosttyViewport | null = null;
  private measuredZeroTerm: GhosttyViewport | null = null;
  private cancelRepaint: (() => void) | null = null;
  private sparkDraw: (() => void) | null = null;
  private readonly hudListeners = new Set<HudListener>();
  private seeks = 0;

  /** True while the playhead advances. */
  writing(): boolean {
    return (
      this.ready &&
      !this.paused &&
      !this.scrubbing &&
      this.tabVisible &&
      this.playheadMs < this.totalDurationMs
    );
  }

  /** How many times the playhead went back: on a restart, a loop or a seek. */
  seekCount(): number {
    return this.seeks;
  }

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

  private emitHud(): void {
    const snap = this.currentSnapshot();
    for (const listener of this.hudListeners) {
      listener(snap);
    }
  }

  currentSnapshot(): HudSnapshot {
    const s = this.lastStep;
    if (!s) {
      return {
        ...EMPTY_HUD,
        pass: this.currentPass,
        fps: this.measuredFps,
        elapsedMs: this.playheadMs,
        totalDurationMs: this.totalDurationMs,
        totalChunks: this.totalChunks,
        totalBytes: this.totalBytes,
        paused: this.paused,
        error: this.lastError,
      };
    }
    return {
      pass: this.currentPass,
      fps: this.measuredFps,
      elapsedMs: s.tMs,
      totalDurationMs: s.totalDurationMs,
      chunks: s.chunks,
      totalChunks: s.totalChunks,
      bytes: s.bytes,
      totalBytes: s.totalBytes,
      paused: this.paused,
      frameLexUs: s.frameLexUs,
      error: this.lastError,
      fastMibS: s.fast.mibS,
      fastChunksS: s.fast.chunksS,
      fastP99Us: s.fast.p99Us,
      fastFlickers: s.fast.flickers,
      fastAnsiBytes: s.fast.ansiBytes,
      fastStaleLines: s.fast.staleLines,
      zeroMibS: s.zero.mibS,
      zeroChunksS: s.zero.chunksS,
      zeroP99Us: s.zero.p99Us,
      zeroFlickers: s.zero.flickers,
      zeroAnsiBytes: s.zero.ansiBytes,
      zeroStaleLines: s.zero.staleLines,
    };
  }

  beginGeneration(): number {
    this.stopLoop();
    this.lastError = null;
    this.generation += 1;
    this.emitHud();
    return this.generation;
  }

  setError(message: string): void {
    this.stopLoop();
    this.lastError = message;
    this.emitHud();
  }

  applyPalette(pal: ThemePalette): void {
    document.documentElement.style.setProperty("--term-bg", pal.bg);
    document.documentElement.style.setProperty("--term-fg", pal.fg);
    this.fastTerm?.setPalette(pal);
    this.zeroTerm?.setPalette(pal);
  }

  attachEndedCallback(onEnded: () => void): void {
    this.onEndedCb = onEnded;
  }

  updatePacing(patch: Partial<PacingConfig>): void {
    const prevCap = this.pacing.frameCap;
    this.pacing = { ...this.pacing, ...patch };
    if (prevCap !== this.pacing.frameCap && !this.paused && this.tabVisible && this.ready) {
      this.stopLoop();
      this.lastTickPerfMs = performance.now();
      this.scheduleNextTick();
    }
  }

  async openSession(
    gen: number,
    params: StreamOpenParams,
    pacing: PacingConfig,
    visible: boolean,
  ): Promise<void> {
    this.pacing = pacing;
    this.tabVisible = visible;
    const wasm = getNishikiWasmSync() ?? (await loadNishikiWasm());
    if (this.generation !== gen) {
      return;
    }
    this.wasm = wasm;
    const opened = wasm.streamOpen(params);
    this.totalChunks = opened.totalChunks;
    this.totalBytes = opened.totalBytes;
    this.totalDurationMs = opened.totalDurationMs;
    this.currentPass = 1;
    this.playheadMs = 0;
    this.paused = false;
    this.ready = true;
    this.lastError = null;
    this.flickers = [];
    this.fastLatency = [];
    this.zeroLatency = [];
    this.frameTimestamps.length = 0;
    this.measuredFps = 0;
    this.lastStep = null;
    this.seeks += 1;
    this.steadyStartMs = null;
    this.measuredFinalKey = null;
    this.measuredFastTerm = null;
    this.measuredZeroTerm = null;
    this.fastTerm?.setFinalLine(null);
    this.zeroTerm?.setFinalLine(null);

    this.executeStep(0, true);
    this.settleStart();
    if (this.tabVisible) {
      this.lastTickPerfMs = performance.now();
      this.scheduleNextTick();
    }
  }

  /** Coalesces viewport resize repaints into one animation frame across all lanes. */
  scheduleRepaint(): void {
    if (this.cancelRepaint !== null) {
      return;
    }
    this.cancelRepaint = requestFrame("stream-repaint", () => {
      this.cancelRepaint = null;
      this.repaintCurrent();
    });
  }

  repaintCurrent(): void {
    if (!this.ready || !this.wasm) {
      return;
    }
    if (this.steadyStartMs === null) {
      this.settleStart();
      return;
    }
    this.measureFinalLine();
    this.executeStep(this.playheadMs, true);
  }

  /**
   * Measures each mounted terminal's final row without mutating telemetry.
   * Following then keeps one spare row mid-stream and stops cleanly at the last row.
   */
  private measureFinalLine(): void {
    if (this.totalDurationMs <= 0 || !this.wasm) {
      this.measuredFinalKey = null;
      this.measuredFastTerm = null;
      this.measuredZeroTerm = null;
      this.fastTerm?.setFinalLine(null);
      this.zeroTerm?.setFinalLine(null);
      return;
    }
    const key = `${this.generation}:${this.fastTerm?.cols ?? 0}:${this.zeroTerm?.cols ?? 0}`;
    if (
      key === this.measuredFinalKey &&
      this.measuredFastTerm === this.fastTerm &&
      this.measuredZeroTerm === this.zeroTerm
    ) {
      return;
    }
    let res: StreamStepResult;
    try {
      res = this.wasm.streamStep({
        targetMs: this.totalDurationMs,
        deadlineMode: this.pacing.deadlineMode,
        budgetUs: this.pacing.budgetUs,
        simLagUs: this.pacing.simLagUs,
        forceRender: true,
      });
    } catch {
      return;
    }
    if (res.resetTerminal) {
      if (res.fast.ansi.length > 0) {
        this.fastTerm?.resetAndWrite(res.fast.ansi);
      }
      if (res.zero.ansi.length > 0) {
        this.zeroTerm?.resetAndWrite(res.zero.ansi);
      }
    } else {
      if (res.fast.ansi.length > 0) {
        this.fastTerm?.writeRaw(res.fast.ansi);
      }
      if (res.zero.ansi.length > 0) {
        this.zeroTerm?.writeRaw(res.zero.ansi);
      }
    }
    this.fastTerm?.setFinalLine(this.fastTerm.writtenLine());
    this.zeroTerm?.setFinalLine(this.zeroTerm.writtenLine());
    this.measuredFinalKey = key;
    this.measuredFastTerm = this.fastTerm;
    this.measuredZeroTerm = this.zeroTerm;
  }

  private startMs(): number {
    return this.steadyStartMs ?? 0;
  }

  /** Moves the playhead back to the start and clears the last pass's flickers and latencies. */
  private rewind(): void {
    this.playheadMs = this.startMs();
    this.flickers = [];
    this.fastLatency = [];
    this.zeroLatency = [];
    this.executeStep(this.playheadMs, true);
  }

  /**
   * Moves the playhead to where the writing row first reaches the row where the view starts to scroll.
   *
   * The window then opens full of code.
   * The writing row never walks down an empty window.
   * A stream too short to fill the window starts at 0.
   */
  private settleStart(): void {
    const term = this.zeroTerm ?? this.fastTerm;
    if (!term || this.totalDurationMs <= 0) {
      return;
    }
    this.measureFinalLine();
    const steadyLine = term.steadyLine();
    let lo = 0;
    let hi = this.totalDurationMs;
    for (let i = 0; i < START_SEARCH_STEPS; i++) {
      const mid = (lo + hi) / 2;
      this.executeStep(mid, true);
      if (term.writtenLine() >= steadyLine) {
        hi = mid;
      } else {
        lo = mid;
      }
    }
    this.steadyStartMs = hi < this.totalDurationMs * 0.9 ? hi : 0;
    this.flickers = [];
    this.fastLatency = [];
    this.zeroLatency = [];
    this.playheadMs = this.steadyStartMs;
    this.executeStep(this.steadyStartMs, true);
    this.lastTickPerfMs = performance.now();
  }

  setTabVisible(visible: boolean): void {
    this.tabVisible = visible;
    if (!visible) {
      this.stopLoop();
    } else if (this.ready) {
      this.executeStep(this.playheadMs, true);
      if (!this.paused) {
        this.lastTickPerfMs = performance.now();
        this.scheduleNextTick();
      }
    }
  }

  play(): void {
    if (!this.ready) {
      return;
    }
    this.stopLoop();
    this.paused = false;
    if (this.playheadMs >= this.totalDurationMs && this.totalDurationMs > 0) {
      this.currentPass += 1;
      this.rewind();
    } else {
      this.emitHud();
    }
    this.lastTickPerfMs = performance.now();
    this.scheduleNextTick();
  }

  restart(): void {
    if (!this.ready) {
      return;
    }
    this.stopLoop();
    this.paused = false;
    this.currentPass = 1;
    this.frameTimestamps.length = 0;
    this.rewind();
    this.lastTickPerfMs = performance.now();
    this.scheduleNextTick();
  }

  pause(): void {
    this.stopLoop();
    this.paused = true;
    this.measuredFps = 0;
    this.emitHud();
  }

  stepMs(deltaMs: number): boolean {
    if (!this.ready || this.totalDurationMs <= 0) {
      return false;
    }
    this.stopLoop();
    this.paused = true;
    this.measuredFps = 0;
    const next = Math.max(0, Math.min(this.totalDurationMs, this.playheadMs + deltaMs));
    this.playheadMs = next;
    this.executeStep(next, true);
    return true;
  }

  beginScrub(targetMs: number): void {
    if (!this.ready || this.totalDurationMs <= 0) {
      return;
    }
    this.scrubbing = true;
    this.stopLoop();
    this.seekMs(targetMs);
  }

  scrubDrag(targetMs: number): void {
    if (!this.ready || this.totalDurationMs <= 0) {
      return;
    }
    this.pendingScrubMs = Math.max(0, Math.min(this.totalDurationMs, targetMs));
    if (this.cancelScrub === null) {
      this.cancelScrub = requestFrame("stream", () => {
        this.cancelScrub = null;
        if (this.pendingScrubMs !== null) {
          const ms = this.pendingScrubMs;
          this.pendingScrubMs = null;
          this.playheadMs = ms;
          this.executeStep(ms, true);
        }
      });
    }
  }

  endScrub(): void {
    if (this.cancelScrub !== null) {
      this.cancelScrub();
      this.cancelScrub = null;
    }
    if (this.pendingScrubMs !== null) {
      const ms = this.pendingScrubMs;
      this.pendingScrubMs = null;
      this.playheadMs = ms;
      this.executeStep(ms, true);
    }
    this.scrubbing = false;
    if (!this.paused && this.tabVisible && this.ready) {
      this.lastTickPerfMs = performance.now();
      this.scheduleNextTick();
    }
  }

  /**
   * Instant millisecond seek along the fixed `[0..totalDurationMs]` timeline.
   */
  seekMs(targetMs: number): void {
    if (!this.ready || this.totalDurationMs <= 0) {
      return;
    }
    const clamped = Math.max(0, Math.min(this.totalDurationMs, targetMs));
    this.playheadMs = clamped;
    if (this.loopResetTimer !== null) {
      clearTimeout(this.loopResetTimer);
      this.loopResetTimer = null;
      setLoopFade(false);
    }
    this.executeStep(clamped, true);
    if (!this.scrubbing && !this.paused && this.tabVisible) {
      this.lastTickPerfMs = performance.now();
      if (this.cancelTick === null && !this.uncappedScheduled) {
        this.scheduleNextTick();
      }
    }
  }

  private recordFps(now: number): void {
    this.frameTimestamps.push(now);
    const cutoff = now - FPS_WINDOW_MS;
    while (this.frameTimestamps.length > 0 && (this.frameTimestamps[0] ?? 0) < cutoff) {
      this.frameTimestamps.shift();
    }
    if (this.frameTimestamps.length >= 2) {
      const span = now - (this.frameTimestamps[0] ?? now);
      if (span > 0) {
        this.measuredFps = Math.round(((this.frameTimestamps.length - 1) * 1000) / span);
      }
    }
  }

  private executeStep(targetMs: number, forceRender: boolean): StreamStepResult | null {
    if (!this.wasm) {
      return null;
    }
    let res: StreamStepResult;
    try {
      res = this.wasm.streamStep({
        targetMs,
        deadlineMode: this.pacing.deadlineMode,
        budgetUs: this.pacing.budgetUs,
        simLagUs: this.pacing.simLagUs,
        forceRender,
      });
    } catch (error_) {
      this.setError(error_ instanceof Error ? error_.message : String(error_));
      return null;
    }
    if (this.lastStep !== null && res.tMs < this.lastStep.tMs) {
      this.seeks += 1;
    }
    this.lastStep = res;
    this.fastTerm?.setEnded(res.done);
    this.zeroTerm?.setEnded(res.done);

    if (res.resetFlickers && res.tMs <= 0.01) {
      // Only clear recorded flicker history on a true restart or loop to 0;
      // backward seeks from the Flicker Inspector keep the event list intact.
      this.flickers = [];
      this.fastLatency = [];
      this.zeroLatency = [];
    }
    for (const fl of res.newFlickers) {
      const exists = this.flickers.some(
        (e) => e.side === fl.side && e.chunk === fl.chunk && e.line === fl.line,
      );
      if (!exists) {
        this.flickers.push({ ...fl, targetMs: res.tMs });
      }
    }

    if (res.dirty) {
      if (res.resetTerminal) {
        if (res.fast.ansi.length > 0) {
          this.fastTerm?.resetAndWrite(res.fast.ansi);
        }
        if (res.zero.ansi.length > 0) {
          this.zeroTerm?.resetAndWrite(res.zero.ansi);
        }
      } else {
        if (res.fast.ansi.length > 0) {
          this.fastTerm?.writeRaw(res.fast.ansi);
        }
        if (res.zero.ansi.length > 0) {
          this.zeroTerm?.writeRaw(res.zero.ansi);
        }
      }

      this.fastLatency.push(res.fast.p99Us);
      this.zeroLatency.push(res.zero.p99Us);
      if (this.fastLatency.length > SPARK_CAP) {
        this.fastLatency.shift();
      }
      if (this.zeroLatency.length > SPARK_CAP) {
        this.zeroLatency.shift();
      }
      this.sparkDraw?.();
    }

    this.emitHud();
    return res;
  }

  private onTick(now: number): void {
    if (this.scrubbing || this.paused || !this.tabVisible || !this.ready) {
      return;
    }
    const rawDt = now - this.lastTickPerfMs;
    this.lastTickPerfMs = now;
    const dt = Math.max(0, Math.min(100, rawDt));
    this.playheadMs = Math.min(this.totalDurationMs, this.playheadMs + dt);

    this.recordFps(performance.now());
    const res = this.executeStep(this.playheadMs, false);
    if (!res) {
      return;
    }

    if (res.done) {
      if (this.pacing.loop) {
        this.loopResetTimer = setTimeout(() => {
          setLoopFade(true);
          this.loopResetTimer = setTimeout(() => {
            this.loopResetTimer = null;
            if (this.scrubbing || this.paused || !this.tabVisible || !this.ready) {
              setLoopFade(false);
              return;
            }
            this.currentPass += 1;
            this.rewind();
            requestAnimationFrame(() => setLoopFade(false));
            this.lastTickPerfMs = performance.now();
            this.scheduleNextTick();
          }, LOOP_FADE_MS);
        }, LOOP_HOLD_MS);
      } else {
        this.paused = true;
        this.measuredFps = 0;
        this.emitHud();
        this.onEndedCb?.();
      }
      return;
    }

    this.scheduleNextTick();
  }

  private scheduleNextTick(): void {
    if (this.paused || !this.tabVisible || !this.ready || this.lastError !== null) {
      return;
    }
    if (this.pacing.frameCap === "uncapped") {
      if (!this.uncappedChannel) {
        this.uncappedChannel = new MessageChannel();
        this.uncappedChannel.port1.onmessage = () => {
          this.uncappedScheduled = false;
          this.onTick(performance.now());
        };
      }
      if (!this.uncappedScheduled) {
        this.uncappedScheduled = true;
        this.uncappedChannel.port2.postMessage(null);
      }
      return;
    }

    if (this.cancelTick === null) {
      this.cancelTick = requestFrame("stream", (ts) => {
        this.cancelTick = null;
        this.onTick(ts);
      });
    }
  }

  stopLoop(): void {
    if (this.cancelTick !== null) {
      this.cancelTick();
      this.cancelTick = null;
    }
    if (this.cancelRepaint !== null) {
      this.cancelRepaint();
      this.cancelRepaint = null;
    }
    if (this.uncappedChannel) {
      this.uncappedChannel.port1.onmessage = null;
      this.uncappedChannel.port1.close();
      this.uncappedChannel.port2.close();
      this.uncappedChannel = null;
      this.uncappedScheduled = false;
    }
    if (this.loopResetTimer !== null) {
      clearTimeout(this.loopResetTimer);
      this.loopResetTimer = null;
      setLoopFade(false);
    }
  }
}

export const labRuntime = new LabRuntime();
