//! Streaming lane state (`StreamLane`) and allocation-light NDJSON
//! serialization helpers for `stream-sim`.

use std::{fmt::Write as _, time::Instant};

use nishiki::{
    AnsiBackground, AnsiOptions, AnsiRenderer, ColorDepth, Document, Language, Stability, Theme,
    Until,
};

use crate::{
    sim_flicker::{
        FlickerEvent, SgrState, committed_cell_count, diff_flickers, line_preview, styled_cells,
    },
    sim_schedule::render_viewport_frame,
};

/// Returns the canonical CLI label for a [`Stability`] mode.
#[must_use]
pub const fn stability_name(stability: Stability) -> &'static str {
    match stability {
        Stability::Fast => "fast",
        Stability::Balanced => "balanced",
        Stability::ZeroFlicker => "zero-flicker",
        _ => "other",
    }
}

/// Appends `input` as a JSON string literal (including quotes) into `out`.
pub fn push_json_escaped(input: &str, out: &mut String) {
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str(r#"\""#),
            '\\' => out.push_str(r"\\"),
            '\n' => out.push_str(r"\n"),
            '\r' => out.push_str(r"\r"),
            '\t' => out.push_str(r"\t"),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Live streaming state for one [`Stability`] lane.
#[derive(Debug)]
pub struct StreamLane {
    side: &'static str,
    doc: Document<Language>,
    renderer: AnsiRenderer,
    line_buf: String,
    frame_buf: String,
    prev_cells: Vec<Vec<(char, SgrState)>>,
    delta_us: Vec<u64>,
    flickers: usize,
}

/// Whether a chunk ends the stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chunk {
    /// The document ends after it.
    Last,
    /// Another one follows.
    More,
}

impl StreamLane {
    /// Creates a fresh streaming lane for `language`, `theme`, and `stability`.
    #[must_use]
    pub fn new(
        language: Language,
        theme: &Theme,
        stability: Stability,
        depth: ColorDepth,
        cols: usize,
        rows: usize,
        chunk_cap: usize,
    ) -> Self {
        let ansi_opts = AnsiOptions::builder()
            .color_depth(depth)
            .background(AnsiBackground::None)
            .build();
        let mut doc = Document::new(language, theme.clone());
        doc.set_stability(stability);
        Self {
            side: stability_name(stability),
            doc,
            renderer: AnsiRenderer::new(ansi_opts),
            line_buf: String::with_capacity(256),
            frame_buf: String::with_capacity(rows.saturating_mul(cols).saturating_mul(2)),
            prev_cells: Vec::new(),
            delta_us: Vec::with_capacity(chunk_cap),
            flickers: 0,
        }
    }

    /// Pushes one chunk, lexes incrementally, and records any committed-cell
    /// recolor flickers into `events`.
    pub fn push_chunk(
        &mut self,
        slice: &str,
        chunk_num: usize,
        chunk: Chunk,
        events: &mut Vec<FlickerEvent>,
    ) {
        let step_start = Instant::now();
        self.doc.push_str(slice);
        self.doc.lex(Until::End);
        let added = self.inspect_flickers(chunk_num, events);
        self.flickers += added;
        if chunk == Chunk::Last {
            self.doc.finish();
            self.doc.lex(Until::End);
            let final_added = self.inspect_flickers(chunk_num, events);
            self.flickers += final_added;
        }
        let us = u64::try_from(step_start.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.delta_us.push(us);
    }

    fn inspect_flickers(&mut self, chunk_num: usize, events: &mut Vec<FlickerEvent>) -> usize {
        let Some(changes) = self.doc.take_changes() else {
            return 0;
        };
        if self.prev_cells.len() < self.doc.line_count() {
            self.prev_cells.resize_with(self.doc.line_count(), Vec::new);
        }
        let mut added = 0usize;
        for line_idx in changes.start..changes.new_end {
            if let Some(line) = self.doc.line(line_idx) {
                self.line_buf.clear();
                self.renderer.render_line_with_freshness_into(
                    line.text(),
                    line.tokens(),
                    line.freshness(),
                    self.doc.highlighter(),
                    self.doc.theme(),
                    &mut self.line_buf,
                );
                let mut next = styled_cells(&self.line_buf);
                next.truncate(committed_cell_count(line.text(), line.freshness()));
                if let Some(prev) = self.prev_cells.get_mut(line_idx) {
                    let (count, sample) = diff_flickers(prev, &next);
                    if count > 0 {
                        added += count;
                        events.push(FlickerEvent {
                            side: self.side,
                            chunk: chunk_num,
                            line: line_idx + 1,
                            cells: count,
                            text: sample,
                            preview: line_preview(line.text(), 72),
                        });
                    }
                    *prev = next;
                }
            }
        }
        added
    }

    /// Computes the 99th-percentile incremental delta latency in microseconds.
    #[must_use]
    pub fn p99_us(&self) -> u64 {
        if self.delta_us.is_empty() {
            return 0;
        }
        let mut sorted = self.delta_us.clone();
        sorted.sort_unstable();
        let idx = (sorted.len().saturating_sub(1) * 99) / 100;
        sorted.get(idx).copied().unwrap_or(0)
    }

    /// Renders the trailing wrap-safe ANSI viewport into this lane's buffer.
    pub fn render(&mut self, cols: usize, rows: usize) {
        render_viewport_frame(
            &self.doc,
            &mut self.renderer,
            cols,
            rows,
            &mut self.frame_buf,
        );
    }

    /// Total committed recolor flicker cells observed on this lane so far.
    #[must_use]
    pub const fn flickers(&self) -> usize {
        self.flickers
    }

    /// Current line count in the underlying [`Document`].
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.doc.line_count()
    }

    /// Latest rendered ANSI viewport payload.
    #[must_use]
    pub fn frame_buf(&self) -> &str {
        &self.frame_buf
    }
}

/// Metadata shared by one emitted stream or compare frame.
#[derive(Clone, Copy, Debug)]
pub struct FrameMeta {
    /// 1-based emitted frame sequence number.
    pub seq: usize,
    /// 1-based loop pass index.
    pub pass: usize,
    /// Chunks delivered so far in this pass.
    pub done_chunks: usize,
    /// Total chunks scheduled for one full pass.
    pub total_chunks: usize,
    /// Bytes delivered so far in this pass.
    pub bytes_pushed: usize,
    /// Total source bytes in the scenario.
    pub total_bytes: usize,
    /// Elapsed wall seconds since the start of the pass.
    pub elapsed_s: f64,
    /// Whether this frame completes the pass.
    pub is_last: bool,
}

/// Formats one single-lane NDJSON frame into `out`.
pub fn format_stream_json(meta: FrameMeta, lane: &StreamLane, out: &mut String) {
    out.clear();
    let bytes_f = u32::try_from(meta.bytes_pushed).map_or(0.0, f64::from);
    let chunks_f = u32::try_from(meta.done_chunks).map_or(0.0, f64::from);
    let mib_s = (bytes_f / (1024.0 * 1024.0)) / meta.elapsed_s;
    let chunks_s = chunks_f / meta.elapsed_s;
    let t_ms = meta.elapsed_s * 1000.0;
    let _ = write!(
        out,
        r#"{{"seq":{},"t_ms":{t_ms:.1},"chunks":{},"total_chunks":{},"#,
        meta.seq, meta.done_chunks, meta.total_chunks,
    );
    let _ = write!(
        out,
        r#""bytes":{},"total_bytes":{},"mib_s":{mib_s:.4},"#,
        meta.bytes_pushed, meta.total_bytes,
    );
    let _ = write!(
        out,
        r#""chunks_s":{chunks_s:.0},"p99_us":{},"flickers":{},"#,
        lane.p99_us(),
        lane.flickers(),
    );
    let _ = write!(
        out,
        r#""ansi_bytes":{},"done":{},"ansi":"#,
        lane.frame_buf().len(),
        meta.is_last,
    );
    push_json_escaped(lane.frame_buf(), out);
    out.push('}');
}

/// Formats one lockstep paired `fast` + `zero` compare NDJSON frame into `out`.
pub fn format_compare_json(
    meta: FrameMeta,
    fast: &StreamLane,
    zero: &StreamLane,
    events: &[FlickerEvent],
    out: &mut String,
) {
    let t_ms = meta.elapsed_s * 1000.0;
    out.clear();
    let _ = write!(
        out,
        r#"{{"seq":{},"pass":{},"t_ms":{t_ms:.1},"chunks":{},"total_chunks":{},"#,
        meta.seq, meta.pass, meta.done_chunks, meta.total_chunks,
    );
    let _ = write!(
        out,
        r#""bytes":{},"total_bytes":{},"total_lines":{},"done":{},"fast":"#,
        meta.bytes_pushed,
        meta.total_bytes,
        zero.line_count(),
        meta.is_last,
    );
    append_lane_json(
        fast,
        meta.bytes_pushed,
        meta.done_chunks,
        meta.elapsed_s,
        out,
    );
    out.push_str(r#","zero":"#);
    append_lane_json(
        zero,
        meta.bytes_pushed,
        meta.done_chunks,
        meta.elapsed_s,
        out,
    );
    out.push_str(r#","new_flickers":"#);
    append_flicker_events_json(events, out);
    out.push('}');
}

/// Appends one serialized lane telemetry + ANSI frame JSON object into `out`.
pub fn append_lane_json(
    lane: &StreamLane,
    bytes_pushed: usize,
    done_chunks: usize,
    elapsed_s: f64,
    out: &mut String,
) {
    let bytes_f = u32::try_from(bytes_pushed).map_or(0.0, f64::from);
    let chunks_f = u32::try_from(done_chunks).map_or(0.0, f64::from);
    let mib_s = (bytes_f / (1024.0 * 1024.0)) / elapsed_s;
    let chunks_s = chunks_f / elapsed_s;
    let _ = write!(
        out,
        r#"{{"mib_s":{mib_s:.4},"chunks_s":{chunks_s:.0},"p99_us":{},"#,
        lane.p99_us(),
    );
    let _ = write!(
        out,
        r#""flickers":{},"ansi_bytes":{},"ansi":"#,
        lane.flickers(),
        lane.frame_buf().len(),
    );
    push_json_escaped(lane.frame_buf(), out);
    out.push('}');
}

/// Appends `events` as a JSON array into `out`.
pub fn append_flicker_events_json(events: &[FlickerEvent], out: &mut String) {
    out.push('[');
    for (idx, ev) in events.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            r#"{{"side":"{}","chunk":{},"line":{},"cells":{},"text":"#,
            ev.side, ev.chunk, ev.line, ev.cells,
        );
        push_json_escaped(&ev.text, out);
        out.push_str(r#","preview":"#);
        push_json_escaped(&ev.preview, out);
        out.push('}');
    }
    out.push(']');
}
