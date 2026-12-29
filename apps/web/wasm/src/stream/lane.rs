//! Per-lane streaming state (`Fast` or `ZeroFlicker`): zero-allocation ring
//! latency sampling, incremental dirty-line ANSI emission, and committed-cell
//! flicker tracking.

use std::{fmt::Write as _, mem};

use nishiki::{
    AnsiOptions, AnsiRenderer, Document, Freshness, Language, SYNC_END, SYNC_START, Stability,
    Style, Theme, Until,
};

use crate::stream::{
    FlickerEventOut, LaneMetricsOut, LiveLaneOut, busy_wait_us, chunker::visual_rows, now_us,
};

const SAMPLE_CAP: usize = 256;

/// Fixed-capacity stack circular buffer for O(1) latency recording and
/// zero-allocation O(N) p99 calculation via Quickselect.
pub(crate) struct LatencyRing {
    buf: [f64; SAMPLE_CAP],
    len: usize,
    head: usize,
}

/// How much a lane lexes in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pace {
    /// As much as the time budget allows.
    Budgeted,
    /// Every stale line.
    Whole,
}

/// What a frame writes to the terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Emission {
    /// The whole document again.
    Full,
    /// The lines from the first changed one.
    Incremental,
}

/// Whether a step has new output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Frame {
    /// It has.
    Changed,
    /// The last output still stands.
    Same,
}

impl LatencyRing {
    pub(crate) const fn new() -> Self {
        Self {
            buf: [0.0; SAMPLE_CAP],
            len: 0,
            head: 0,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.len = 0;
        self.head = 0;
    }

    #[inline]
    pub(crate) fn push(&mut self, value: f64) {
        if let Some(slot) = self.buf.get_mut(self.head) {
            *slot = value;
        }
        self.head = (self.head + 1) % SAMPLE_CAP;
        if self.len < SAMPLE_CAP {
            self.len += 1;
        }
    }

    pub(crate) fn p99_rounded(&self) -> f64 {
        if self.len == 0 {
            return 0.0;
        }
        let mut scratch = [0.0_f64; SAMPLE_CAP];
        let (Some(slice), Some(src)) = (scratch.get_mut(..self.len), self.buf.get(..self.len))
        else {
            return 0.0;
        };
        slice.copy_from_slice(src);
        let idx = (self.len.saturating_sub(1) * 99) / 100;
        let (_, nth, _) = slice.select_nth_unstable_by(idx, f64::total_cmp);
        (*nth * 10.0).round() / 10.0
    }
}

/// Complete per-lane streaming state for either `Stability::Fast` or
/// `Stability::ZeroFlicker`.
pub(crate) struct LaneState {
    side: &'static str,
    stability: Stability,
    doc: Document<Language>,
    renderer: AnsiRenderer,
    prev_styles: Vec<Vec<Style>>,
    scratch_styles: Vec<Style>,
    ansi: String,
    emitted_vrows: Vec<usize>,
    dirty_start: usize,
    flickers: usize,
    ansi_bytes: usize,
    lex_us_total: f64,
    samples: LatencyRing,
}

impl LaneState {
    pub(crate) fn new(
        side: &'static str,
        stability: Stability,
        lang: Language,
        theme: Theme,
        opts: AnsiOptions,
    ) -> Self {
        let mut doc = Document::new(lang, theme);
        doc.set_stability(stability);
        Self {
            side,
            stability,
            doc,
            renderer: AnsiRenderer::new(opts),
            prev_styles: Vec::new(),
            scratch_styles: Vec::with_capacity(128),
            ansi: String::with_capacity(4096),
            emitted_vrows: Vec::new(),
            dirty_start: 0,
            flickers: 0,
            ansi_bytes: 0,
            lex_us_total: 0.0,
            samples: LatencyRing::new(),
        }
    }

    pub(crate) fn reset(&mut self, lang: Language, theme: Theme, opts: AnsiOptions) {
        self.doc = Document::new(lang, theme);
        self.doc.set_stability(self.stability);
        self.renderer = AnsiRenderer::new(opts);
        self.prev_styles.clear();
        self.ansi.clear();
        self.emitted_vrows.clear();
        self.dirty_start = 0;
        self.flickers = 0;
        self.ansi_bytes = 0;
        self.lex_us_total = 0.0;
        self.samples.clear();
    }

    #[inline]
    pub(crate) fn begin_frame(&mut self) {
        self.dirty_start = self.emitted_vrows.len().saturating_sub(1);
    }

    #[inline]
    pub(crate) fn has_emitted(&self) -> bool {
        !self.emitted_vrows.is_empty()
    }

    #[inline]
    pub(crate) fn line_count(&self) -> usize {
        self.doc.line_count()
    }

    #[inline]
    pub(crate) fn push_str(&mut self, slice: &str) {
        self.dirty_start = self
            .dirty_start
            .min(self.doc.line_count().saturating_sub(1));
        self.doc.push_str(slice);
    }

    #[inline]
    pub(crate) fn finish(&mut self) {
        self.doc.finish();
    }

    #[inline]
    pub(crate) fn mark_dirty_from(&mut self, line: usize) {
        self.dirty_start = self.dirty_start.min(line);
    }

    #[inline]
    pub(crate) fn push_sample(&mut self, us: f64) {
        self.samples.push(us);
    }

    #[inline]
    pub(crate) fn lex_full(&mut self) -> f64 {
        let t0 = now_us();
        self.doc.lex(Until::End);
        let dt = (now_us() - t0).max(0.0);
        self.lex_us_total += dt;
        dt
    }

    /// Progressively lexes stale lines under a per-frame time budget.
    /// Returns `(elapsed_us, lexed_any)`.
    ///
    /// Each call lexes at least one stale line, even when the simulated lag
    /// exceeds the budget. A call that finds no stale line skips the simulated
    /// lag and the final lex.
    pub(crate) fn lex_budgeted(
        &mut self,
        pace: Pace,
        budget_us: f64,
        sim_lag_us: f64,
    ) -> (f64, bool) {
        let start = now_us();
        if pace == Pace::Whole || budget_us <= 0.0 {
            let stale_before = self.stale_line_count();
            if sim_lag_us > 0.0 && stale_before > 0 {
                let count_f = f64::from(u32::try_from(stale_before).unwrap_or(1));
                busy_wait_us((sim_lag_us * count_f).min(40_000.0));
            }
            self.doc.lex(Until::End);
            let dt = (now_us() - start).max(0.0);
            self.lex_us_total += dt;
            return (dt, true);
        }

        let mut lexed_any = false;
        while let Some(next_line) = self.first_stale_line() {
            if lexed_any && (now_us() - start) >= budget_us {
                break;
            }
            if sim_lag_us > 0.0 {
                if lexed_any && (now_us() - start) + sim_lag_us > budget_us {
                    break;
                }
                busy_wait_us(sim_lag_us);
            }
            self.doc.lex(Until::Line(next_line));
            lexed_any = true;
            if (now_us() - start) >= budget_us {
                break;
            }
        }
        if lexed_any && self.first_stale_line().is_none() && (now_us() - start) < budget_us {
            if sim_lag_us > 0.0 && (now_us() - start) + sim_lag_us <= budget_us {
                busy_wait_us(sim_lag_us);
                self.doc.lex(Until::End);
                lexed_any = true;
            } else if sim_lag_us <= 0.0 {
                self.doc.lex(Until::End);
                lexed_any = true;
            }
        }
        let dt = (now_us() - start).max(0.0);
        self.lex_us_total += dt;
        (dt, lexed_any)
    }

    pub(crate) fn stale_line_count(&self) -> usize {
        let mut stale = 0_usize;
        let mut idx = self.doc.line_count();
        while idx > 0 {
            idx -= 1;
            if let Some(line) = self.doc.line(idx)
                && matches!(line.freshness(), Freshness::Stale)
            {
                stale += 1;
            } else {
                break;
            }
        }
        stale
    }

    pub(crate) fn first_stale_line(&self) -> Option<usize> {
        let stale = self.stale_line_count();
        if stale == 0 {
            None
        } else {
            Some(self.doc.line_count().saturating_sub(stale))
        }
    }

    /// Diffs committed cell styles across `doc.take_changes()`, appends new
    /// flicker events, and pulls `dirty_start` back to `changes.start`
    /// so incremental terminal output always repaints re-colored earlier lines.
    pub(crate) fn diff_flickers(&mut self, chunk_idx: usize, events: &mut Vec<FlickerEventOut>) {
        let Some(changes) = self.doc.take_changes() else {
            return;
        };
        let total = self.doc.line_count();
        let end = changes.new_end.min(total);
        if changes.start < end {
            self.dirty_start = self.dirty_start.min(changes.start);
        }
        if self.prev_styles.len() < total {
            self.prev_styles.resize_with(total, Vec::new);
        }

        for line_idx in changes.start..end {
            fill_committed_styles(&self.doc, line_idx, &mut self.scratch_styles);
            if let Some(old) = self.prev_styles.get(line_idx)
                && !old.is_empty()
            {
                let mut changed_cells = 0_usize;
                let mut first_byte = None;
                let mut last_byte = 0_usize;
                for (byte_idx, (old_style, new_style)) in
                    old.iter().zip(self.scratch_styles.iter()).enumerate()
                {
                    if old_style != new_style {
                        changed_cells = changed_cells.saturating_add(1);
                        if first_byte.is_none() {
                            first_byte = Some(byte_idx);
                        }
                        last_byte = byte_idx.saturating_add(1);
                    }
                }
                if changed_cells > 0 {
                    self.flickers = self.flickers.saturating_add(changed_cells);
                    if let Some(line) = self.doc.line(line_idx) {
                        let text = line.text();
                        let mut s = first_byte.unwrap_or(0).min(text.len());
                        while s > 0 && !text.is_char_boundary(s) {
                            s -= 1;
                        }
                        let mut e = last_byte.min(text.len());
                        while e < text.len() && !text.is_char_boundary(e) {
                            e += 1;
                        }
                        events.push(FlickerEventOut {
                            side: self.side,
                            chunk: chunk_idx,
                            line: line_idx + 1,
                            cells: changed_cells,
                            text: text.get(s..e).unwrap_or("").chars().take(28).collect(),
                            preview: text.chars().take(72).collect(),
                        });
                    }
                }
            }
            if let Some(slot) = self.prev_styles.get_mut(line_idx) {
                mem::swap(slot, &mut self.scratch_styles);
            }
        }
    }

    /// Attempts an incremental terminal delta from `self.dirty_start..total`.
    /// Returns `false` when `dirty_start` has scrolled above the active
    /// viewport and requires a full document rewrite.
    pub(crate) fn render_incremental(&mut self, rows: usize) -> bool {
        let total = self.doc.line_count();
        let prev_total = self.emitted_vrows.len();
        if prev_total == 0 {
            self.render_full();
            return true;
        }
        let last_prev = prev_total.saturating_sub(1);
        let from_line = self.dirty_start.min(last_prev);

        let mut rows_up = 0_usize;
        for (idx, &vr) in self
            .emitted_vrows
            .iter()
            .enumerate()
            .skip(from_line)
            .take(last_prev - from_line + 1)
        {
            if idx == last_prev {
                rows_up = rows_up.saturating_add(vr.saturating_sub(1));
            } else {
                rows_up = rows_up.saturating_add(vr);
            }
        }
        if rows_up >= rows.saturating_sub(1) {
            return false;
        }

        self.ansi.clear();
        self.ansi.push_str(SYNC_START);
        if rows_up > 0 {
            let _ = write!(self.ansi, "\x1b[{rows_up}A");
        }
        self.ansi.push_str("\r\x1b[J");
        for idx in from_line..total {
            render_single_line(&self.doc, &mut self.renderer, idx, &mut self.ansi);
            if idx + 1 < total {
                self.ansi.push_str("\r\n");
            }
        }
        self.ansi.push_str(SYNC_END);
        true
    }

    /// Renders every line from `0..total` to repopulate full scrollback
    /// cleanly.
    pub(crate) fn render_full(&mut self) {
        self.ansi.clear();
        self.ansi.push_str(SYNC_START);
        let total = self.doc.line_count();
        for idx in 0..total {
            render_single_line(&self.doc, &mut self.renderer, idx, &mut self.ansi);
            if idx + 1 < total {
                self.ansi.push_str("\r\n");
            }
        }
        self.ansi.push_str(SYNC_END);
    }

    /// Renders only the trailing viewport window (`rows` tall) for `.cast`
    /// batch replay frames.
    pub(crate) fn render_viewport(&mut self, cols: usize, rows: usize) {
        self.ansi.clear();
        self.ansi.push_str(SYNC_START);
        self.ansi.push_str("\x1b[H");

        let total = self.doc.line_count();
        let max_rows = rows.max(1);
        let mut used = 0_usize;
        let mut start = total;
        while start > 0 {
            let idx = start - 1;
            let needed = self
                .doc
                .line(idx)
                .map_or(1, |line| visual_rows(line.text(), cols));
            if used + needed > max_rows && start < total {
                break;
            }
            used += needed;
            start = idx;
            if used >= max_rows {
                break;
            }
        }

        for idx in start..total {
            render_single_line(&self.doc, &mut self.renderer, idx, &mut self.ansi);
            self.ansi.push_str("\x1b[K");
            if idx + 1 < total {
                self.ansi.push_str("\r\n");
            }
        }
        self.ansi.push_str("\x1b[J");
        self.ansi.push_str(SYNC_END);
        self.ansi_bytes = self.ansi_bytes.saturating_add(self.ansi.len());
    }

    /// Updates cached visual row counts incrementally from `dirty_start` (or
    /// from line 0 after a full rewrite) and accounts emitted ANSI bytes.
    pub(crate) fn commit_emission(&mut self, cols: usize, emission: Emission) {
        let total = self.doc.line_count();
        let start = if emission == Emission::Full {
            0
        } else {
            self.dirty_start.min(self.emitted_vrows.len())
        };
        self.emitted_vrows.truncate(start);
        self.emitted_vrows.reserve(total.saturating_sub(start));
        for idx in start..total {
            let vr = self
                .doc
                .line(idx)
                .map_or(1, |line| visual_rows(line.text(), cols));
            self.emitted_vrows.push(vr);
        }
        self.ansi_bytes = self.ansi_bytes.saturating_add(self.ansi.len());
    }

    #[inline]
    fn elapsed_s(&self, fallback_sim_s: f64) -> f64 {
        if self.lex_us_total > 1.0 {
            self.lex_us_total / 1_000_000.0
        } else {
            fallback_sim_s
        }
    }

    /// Borrows live lane metrics and ANSI output without cloning `self.ansi`.
    pub(crate) fn live_view(
        &self,
        frame: Frame,
        bytes_f: f64,
        chunks_f: f64,
        sim_s: f64,
        stale_lines: usize,
    ) -> LiveLaneOut<'_> {
        let secs = self.elapsed_s(sim_s);
        LiveLaneOut {
            mib_s: bytes_f / (1024.0 * 1024.0) / secs,
            chunks_s: chunks_f / secs,
            p99_us: self.samples.p99_rounded(),
            flickers: self.flickers,
            ansi_bytes: self.ansi_bytes,
            stale_lines,
            ansi: if frame == Frame::Changed { self.ansi.as_str() } else { "" },
        }
    }

    /// Produces owned replay metrics for batch `.cast` frame serialization.
    pub(crate) fn replay_metrics(&self, bytes_f: f64, chunks_f: f64, sim_s: f64) -> LaneMetricsOut {
        let secs = self.elapsed_s(sim_s);
        let Self {
            samples,
            flickers,
            ansi_bytes,
            ansi,
            side: _,
            stability: _,
            doc: _,
            renderer: _,
            prev_styles: _,
            scratch_styles: _,
            emitted_vrows: _,
            dirty_start: _,
            lex_us_total: _,
        } = self;
        LaneMetricsOut {
            mib_s: bytes_f / (1024.0 * 1024.0) / secs,
            chunks_s: chunks_f / secs,
            p99_us: samples.p99_rounded(),
            flickers: *flickers,
            ansi_bytes: *ansi_bytes,
            ansi: ansi.clone(),
        }
    }
}

fn fill_committed_styles(doc: &Document<Language>, line_idx: usize, out: &mut Vec<Style>) {
    out.clear();
    let Some(line) = doc.line(line_idx) else {
        return;
    };
    let text = line.text();
    let committed_end = match line.freshness() {
        Freshness::Exact => text.len(),
        Freshness::Provisional { stable } => stable.min(text.len()),
        Freshness::Stale | _ => 0,
    };
    if committed_end == 0 {
        return;
    }
    out.reserve(committed_end);
    let mut prev = 0_usize;
    for (end, style) in line.styled() {
        let clamped = end.min(committed_end);
        if clamped > prev {
            out.resize(out.len().saturating_add(clamped - prev), style);
            prev = clamped;
        }
        if prev >= committed_end {
            break;
        }
    }
}

fn push_plain_sanitized(text: &str, out: &mut String) {
    for ch in text.chars() {
        if ch == '\t' || (ch >= ' ' && ch != '\x7f') {
            out.push(ch);
        }
    }
}

fn render_single_line(
    doc: &Document<Language>,
    renderer: &mut AnsiRenderer,
    idx: usize,
    out: &mut String,
) {
    if let Some(line) = doc.line(idx) {
        if matches!(line.freshness(), Freshness::Stale) {
            push_plain_sanitized(line.text(), out);
        } else {
            renderer.render_line_with_freshness_into(
                line.text(),
                line.tokens(),
                line.freshness(),
                doc.highlighter(),
                doc.theme(),
                out,
            );
        }
    }
}
