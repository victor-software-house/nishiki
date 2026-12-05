//! Pure client-side Fast vs ZeroFlicker ANSI streaming engine for
//! `nishiki-wasm`.
//!
//! Provides both:
//! - a stateful live streaming session (`LiveStreamSession`, driven at native
//!   display refresh rate or uncapped via `nk_stream_open` / `nk_stream_step`)
//!   supporting real `Until::Line` highlight deadline budgeting (`Raw delta
//!   first` vs `Wait for highlight`), constant-speed byte pacing, and instant
//!   seeking;
//! - a full batch replay generator (`stream_replay`) used for `.cast` export.

use std::collections::HashMap;
use std::ops::Range;

use nishiki::{
    AnsiBackground, AnsiOptions, AnsiRenderer, ColorDepth, Document, Freshness, Language, SYNC_END,
    SYNC_START, Stability, Style, Theme, Until,
};
use serde::{Deserialize, Serialize};

use crate::catalog::find_scenario;
use crate::highlight::resolve_theme;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    /// Host-provided monotonic clock in microseconds (`performance.now() *
    /// 1000`).
    fn nk_now_us() -> f64;
}

#[inline]
fn now_us() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        // SAFETY: Supplied by the host import `env.nk_now_us`.
        unsafe { nk_now_us() }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0.0
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StreamReplayRequest {
    pub(crate) scenario: Option<String>,
    pub(crate) code: Option<String>,
    pub(crate) language: Option<String>,
    pub(crate) theme: String,
    pub(crate) depth: String,
    pub(crate) cadence: String,
    pub(crate) duration_s: f64,
    pub(crate) cols: usize,
    pub(crate) rows: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StreamOpenRequest {
    pub(crate) scenario: Option<String>,
    pub(crate) theme: String,
    pub(crate) depth: String,
    pub(crate) cadence: String,
    pub(crate) duration_s: f64,
    pub(crate) cols: usize,
    pub(crate) rows: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StreamOpenResponse {
    pub(crate) total_chunks: usize,
    pub(crate) total_bytes: usize,
    pub(crate) total_duration_ms: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StreamStepRequest {
    pub(crate) target_ms: f64,
    pub(crate) deadline_mode: String,
    pub(crate) budget_us: f64,
    pub(crate) sim_lag_us: f64,
    pub(crate) force_render: Option<bool>,
}

#[derive(Serialize)]
pub(crate) struct LaneMetricsOut {
    pub(crate) mib_s: f64,
    pub(crate) chunks_s: f64,
    pub(crate) p99_us: f64,
    pub(crate) flickers: usize,
    pub(crate) ansi_bytes: usize,
    pub(crate) ansi: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LiveLaneOut {
    pub(crate) mib_s: f64,
    pub(crate) chunks_s: f64,
    pub(crate) p99_us: f64,
    pub(crate) flickers: usize,
    pub(crate) ansi_bytes: usize,
    pub(crate) stale_lines: usize,
    pub(crate) ansi: String,
}

#[derive(Serialize)]
pub(crate) struct FlickerEventOut {
    pub(crate) side: &'static str,
    pub(crate) chunk: usize,
    pub(crate) line: usize,
    pub(crate) cells: usize,
    pub(crate) text: String,
    pub(crate) preview: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LiveStepOut {
    pub(crate) dirty: bool,
    pub(crate) reset_terminal: bool,
    pub(crate) reset_flickers: bool,
    pub(crate) t_ms: f64,
    pub(crate) total_duration_ms: f64,
    pub(crate) chunks: usize,
    pub(crate) total_chunks: usize,
    pub(crate) bytes: usize,
    pub(crate) total_bytes: usize,
    pub(crate) done: bool,
    pub(crate) frame_lex_us: f64,
    pub(crate) fast: LiveLaneOut,
    pub(crate) zero: LiveLaneOut,
    pub(crate) new_flickers: Vec<FlickerEventOut>,
}

#[derive(Serialize)]
pub(crate) struct CompareFrameOut {
    pub(crate) seq: usize,
    pub(crate) pass: usize,
    pub(crate) t_ms: f64,
    pub(crate) chunks: usize,
    pub(crate) total_chunks: usize,
    pub(crate) bytes: usize,
    pub(crate) total_bytes: usize,
    pub(crate) total_lines: usize,
    pub(crate) done: bool,
    pub(crate) fast: LaneMetricsOut,
    pub(crate) zero: LaneMetricsOut,
    pub(crate) new_flickers: Vec<FlickerEventOut>,
}

struct Rng(u64);

impl Rng {
    const fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn range_usize(&mut self, low: usize, high: usize) -> usize {
        let span = high.saturating_sub(low).saturating_add(1);
        let picked =
            usize::try_from(self.next_u64() % u64::try_from(span).unwrap_or(1)).unwrap_or(0);
        low.saturating_add(picked)
    }
}

struct ScheduledChunk {
    range: Range<usize>,
    arrive_ms: f64,
}

fn build_chunks(text: &str, cadence: &str) -> Vec<(Range<usize>, u64)> {
    if text.is_empty() {
        return Vec::new();
    }
    if cadence != "llm" {
        // Fine UTF-8 slices at constant byte velocity so 120Hz/240Hz monitors
        // receive fresh characters on every display refresh.
        let step = if cadence == "firehose" { 16 } else { 6 };
        let mut out = Vec::with_capacity(text.len() / step + 1);
        let mut start = 0;
        while start < text.len() {
            let mut end = start.saturating_add(step).min(text.len());
            while end < text.len() && !text.is_char_boundary(end) {
                end += 1;
            }
            let len_w = u64::try_from(end.saturating_sub(start).max(1)).unwrap_or(1);
            out.push((start..end, len_w));
            start = end;
        }
        return out;
    }

    let mut rng = Rng::new(
        u64::try_from(text.len())
            .unwrap_or(1)
            .wrapping_mul(0x517c_c1b7_2722_0a95),
    );
    let mut out = Vec::with_capacity(text.len() / 6 + 1);
    let bytes = text.as_bytes();
    let mut start = 0_usize;
    let mut burst = 0_usize;

    while start < text.len() {
        let desired = rng.range_usize(3, 12);
        let mut end = start.saturating_add(desired).min(text.len());
        while end < text.len() && !text.is_char_boundary(end) {
            end += 1;
        }
        let look = start
            .saturating_add(desired.saturating_add(4))
            .min(text.len());
        if let Some(nl) = bytes[start..end].iter().position(|&b| b == b'\n') {
            end = start + nl + 1;
        } else if end < look
            && let Some(sp) = bytes[end..look]
                .iter()
                .position(|&b| b == b' ' || b == b'\n')
        {
            end += sp + 1;
        }

        let slice = &text[start..end];
        if burst == 0 {
            burst = rng.range_usize(3, 10);
        }
        burst = burst.saturating_sub(1);
        let mut w = if burst > 0 { 65_u64 } else { 155_u64 };
        w = w.saturating_add(rng.next_u64() % 45);
        if slice.ends_with('\n') {
            w = w.saturating_add(140);
        }
        if slice == "\n" || slice.contains("```") {
            w = w.saturating_add(160);
        }
        out.push((start..end, w));
        start = end;
    }
    out
}

fn build_schedule(text: &str, cadence: &str, duration_ms: f64) -> Vec<ScheduledChunk> {
    let raw = build_chunks(text, cadence);
    let total_weight: u64 = raw.iter().map(|(_, w)| *w).sum::<u64>().max(1);
    let total_w_f = f64::from(u32::try_from(total_weight).unwrap_or(u32::MAX)).max(1.0);
    let mut acc = 0_u64;
    let mut out = Vec::with_capacity(raw.len());
    for (range, w) in raw {
        acc = acc.saturating_add(w);
        let acc_f = f64::from(u32::try_from(acc).unwrap_or(u32::MAX));
        out.push(ScheduledChunk {
            range,
            arrive_ms: duration_ms * acc_f / total_w_f,
        });
    }
    out
}

fn char_display_width(ch: char) -> usize {
    let cp = u32::from(ch);
    if cp < 0x20 || cp == 0x7f || matches!(cp, 0x0300..=0x036f | 0x200b..=0x200f | 0xfe00..=0xfe0f)
    {
        return 0;
    }
    if matches!(
        cp,
        0x1100..=0x115f
            | 0x2e80..=0xa4cf
            | 0xac00..=0xd7a3
            | 0xf900..=0xfaff
            | 0xfe10..=0xfe6f
            | 0xff00..=0xff60
            | 0xffe0..=0xffe6
            | 0x1f300..=0x1faff
            | 0x20000..=0x3fffd
    ) {
        return 2;
    }
    1
}

fn visual_rows(line: &str, cols: usize) -> usize {
    let width = cols.max(1);
    let mut rows = 1_usize;
    let mut col = 0_usize;
    for ch in line.chars() {
        if ch == '\t' {
            col = ((col / 8 + 1) * 8).min(width.saturating_sub(1));
            continue;
        }
        let w = char_display_width(ch);
        if w == 0 {
            continue;
        }
        if col + w > width {
            rows += 1;
            col = 0;
        }
        col = col.saturating_add(w);
    }
    rows
}

fn push_plain_sanitized(text: &str, out: &mut String) {
    out.push_str("\x1b[2m");
    for ch in text.chars() {
        if ch == '\t' || (ch >= ' ' && ch != '\x7f') {
            out.push(ch);
        }
    }
    out.push_str("\x1b[0m");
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

/// Renders all lines of `doc` from line 0 through the end so `libghostty-vt`
/// populates its full scrollback history cleanly after a seek or reset.
fn render_full_document(doc: &Document<Language>, renderer: &mut AnsiRenderer, out: &mut String) {
    out.clear();
    out.push_str(SYNC_START);
    let total = doc.line_count();
    for idx in 0..total {
        render_single_line(doc, renderer, idx, out);
        if idx + 1 < total {
            out.push_str("\r\n");
        }
    }
    out.push_str(SYNC_END);
}

/// Renders an incremental ANSI delta updating only lines `from_line..total`
/// inside `libghostty-vt`, preserving all earlier lines in native scrollback.
/// Returns `false` if `from_line` has already scrolled above the active
/// viewport and requires a full rewrite.
fn render_incremental_delta(
    doc: &Document<Language>,
    renderer: &mut AnsiRenderer,
    prev_vrows: &[usize],
    from_line: usize,
    rows: usize,
    out: &mut String,
) -> bool {
    let total = doc.line_count();
    let prev_total_lines = prev_vrows.len();
    if prev_total_lines == 0 {
        render_full_document(doc, renderer, out);
        return true;
    }
    let last_prev = prev_total_lines.saturating_sub(1);
    let clamped_from = from_line.min(last_prev);

    // Sum prior visual rows so cursor-up lands on the exact starting row
    // even when the trailing line wraps onto another row.
    let mut rows_up = 0_usize;
    for (idx, &vr) in prev_vrows
        .iter()
        .enumerate()
        .skip(clamped_from)
        .take(last_prev - clamped_from + 1)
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

    out.clear();
    out.push_str(SYNC_START);
    if rows_up > 0 {
        let _ = std::fmt::Write::write_fmt(out, format_args!("\x1b[{rows_up}A"));
    }
    out.push('\r');
    out.push_str("\x1b[J");
    for idx in clamped_from..total {
        render_single_line(doc, renderer, idx, out);
        if idx + 1 < total {
            out.push_str("\r\n");
        }
    }
    out.push_str(SYNC_END);
    true
}

fn record_emitted_vrows(doc: &Document<Language>, cols: usize, out: &mut Vec<usize>) {
    out.clear();
    let total = doc.line_count();
    out.reserve(total);
    for idx in 0..total {
        let vr = doc
            .line(idx)
            .map_or(1, |line| visual_rows(line.text(), cols));
        out.push(vr);
    }
}

fn render_viewport(
    doc: &Document<Language>,
    renderer: &mut AnsiRenderer,
    cols: usize,
    rows: usize,
    out: &mut String,
) {
    out.clear();
    out.push_str(SYNC_START);
    out.push_str("\x1b[H");

    let total = doc.line_count();
    let max_rows = rows.max(1);
    let mut used = 0_usize;
    let mut start = total;
    while start > 0 {
        let idx = start - 1;
        let needed = doc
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
        out.push_str("\x1b[K");
        if idx + 1 < total {
            out.push_str("\r\n");
        }
    }
    out.push_str("\x1b[J");
    out.push_str(SYNC_END);
}

fn committed_line_styles(doc: &Document<Language>, line_idx: usize) -> Vec<Style> {
    let Some(line) = doc.line(line_idx) else {
        return Vec::new();
    };
    let text = line.text();
    let committed_end = match line.freshness() {
        Freshness::Exact => text.len(),
        Freshness::Provisional { stable } => stable.min(text.len()),
        _ => 0,
    };
    if committed_end == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(committed_end);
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
    out
}

const MAX_STREAM_BYTES: usize = 128 * 1024;

fn diff_and_update_dirty_lines(
    prev: &mut Vec<Vec<Style>>,
    doc: &mut Document<Language>,
    side: &'static str,
    chunk_idx: usize,
    events: &mut Vec<FlickerEventOut>,
) -> usize {
    let Some(changes) = doc.take_changes() else {
        return 0;
    };
    let mut flickers = 0_usize;
    let end = changes.new_end.min(doc.line_count());
    if prev.len() < doc.line_count() {
        prev.resize_with(doc.line_count(), Vec::new);
    }

    for line_idx in changes.start..end {
        let now = committed_line_styles(doc, line_idx);
        if let Some(old) = prev.get(line_idx)
            && !old.is_empty()
        {
            let shared = old.len().min(now.len());
            let mut changed_cells = 0_usize;
            let mut first_byte = None;
            let mut last_byte = 0_usize;
            for byte_idx in 0..shared {
                if old[byte_idx] != now[byte_idx] {
                    changed_cells = changed_cells.saturating_add(1);
                    if first_byte.is_none() {
                        first_byte = Some(byte_idx);
                    }
                    last_byte = byte_idx.saturating_add(1);
                }
            }
            if changed_cells > 0 {
                flickers = flickers.saturating_add(changed_cells);
                if let Some(line) = doc.line(line_idx) {
                    let text = line.text();
                    let start = first_byte.unwrap_or(0).min(text.len());
                    let mut s = start;
                    while s > 0 && !text.is_char_boundary(s) {
                        s -= 1;
                    }
                    let mut e = last_byte.min(text.len());
                    while e < text.len() && !text.is_char_boundary(e) {
                        e += 1;
                    }
                    let slice = text.get(s..e).unwrap_or("").chars().take(28).collect();
                    let preview = text.chars().take(72).collect();
                    events.push(FlickerEventOut {
                        side,
                        chunk: chunk_idx,
                        line: line_idx + 1,
                        cells: changed_cells,
                        text: slice,
                        preview,
                    });
                }
            }
        }
        if let Some(slot) = prev.get_mut(line_idx) {
            *slot = now;
        }
    }
    flickers
}

fn clamp_utf8_prefix(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text.get(..end).unwrap_or("")
}

fn p99_rounded(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let idx = (sorted.len().saturating_sub(1) * 99) / 100;
    let raw = sorted.get(idx).copied().unwrap_or(0.0);
    (raw * 10.0).round() / 10.0
}

fn busy_wait_us(wait_us: f64) {
    if wait_us <= 0.0 {
        return;
    }
    let start = now_us();
    let deadline = start + wait_us;
    // Guard against environments where `now_us()` returns constant 0.
    if start == 0.0 {
        return;
    }
    while now_us() < deadline {
        std::hint::spin_loop();
    }
}

fn count_stale_lines(doc: &Document<Language>) -> usize {
    let total = doc.line_count();
    let mut stale = 0_usize;
    let mut idx = total;
    while idx > 0 {
        idx -= 1;
        if let Some(line) = doc.line(idx)
            && matches!(line.freshness(), Freshness::Stale)
        {
            stale += 1;
        } else {
            break;
        }
    }
    stale
}

fn first_stale_line(doc: &Document<Language>) -> Option<usize> {
    let stale = count_stale_lines(doc);
    if stale == 0 { None } else { Some(doc.line_count().saturating_sub(stale)) }
}

/// Stateful real-time streaming session stepped on every display frame.
pub(crate) struct LiveStreamSession {
    text: &'static str,
    lang: Language,
    theme: Theme,
    opts: AnsiOptions,
    cols: usize,
    rows: usize,
    duration_ms: f64,
    schedule: Vec<ScheduledChunk>,

    fast_doc: Document<Language>,
    zero_doc: Document<Language>,
    fast_r: AnsiRenderer,
    zero_r: AnsiRenderer,
    fast_prev: Vec<Vec<Style>>,
    zero_prev: Vec<Vec<Style>>,
    fast_ansi: String,
    zero_ansi: String,

    cursor: usize,
    finished: bool,
    current_ms: f64,
    bytes_sent: usize,
    fast_emitted_vrows: Vec<usize>,
    zero_emitted_vrows: Vec<usize>,
    fast_flickers: usize,
    zero_flickers: usize,
    fast_ansi_total: usize,
    zero_ansi_total: usize,
    fast_lex_us_total: f64,
    zero_lex_us_total: f64,
    fast_samples: Vec<f64>,
    zero_samples: Vec<f64>,
}

const SAMPLE_CAP: usize = 256;

impl LiveStreamSession {
    pub(crate) fn open(
        req: &StreamOpenRequest,
        custom_themes: &HashMap<String, Theme>,
    ) -> (Self, StreamOpenResponse) {
        let scenario = find_scenario(req.scenario.as_deref().unwrap_or("agent-uv-docker"));
        let text = clamp_utf8_prefix(scenario.text, MAX_STREAM_BYTES);
        let lang = scenario.language;
        let (_, theme) = resolve_theme(&req.theme, custom_themes);
        let depth = match req.depth.as_str() {
            "16" => ColorDepth::Ansi16,
            "256" => ColorDepth::Ansi256,
            _ => ColorDepth::TrueColor,
        };
        let duration_ms = if req.cadence == "firehose" {
            3000.0
        } else {
            req.duration_s.clamp(1.0, 90.0) * 1000.0
        };
        let schedule = build_schedule(text, &req.cadence, duration_ms);
        let total_chunks = schedule.len();
        let total_bytes = text.len();

        let opts = AnsiOptions::builder()
            .color_depth(depth)
            .background(AnsiBackground::None)
            .dim_provisional(true)
            .reset_at_eol(true)
            .build();

        let mut fast_doc = Document::new(lang, theme.clone());
        fast_doc.set_stability(Stability::Fast);
        let mut zero_doc = Document::new(lang, theme.clone());
        zero_doc.set_stability(Stability::ZeroFlicker);

        let session = Self {
            text,
            lang,
            theme,
            opts,
            cols: req.cols.clamp(40, 240),
            rows: req.rows.clamp(10, 80),
            duration_ms,
            schedule,
            fast_doc,
            zero_doc,
            fast_r: AnsiRenderer::new(opts),
            zero_r: AnsiRenderer::new(opts),
            fast_prev: Vec::new(),
            zero_prev: Vec::new(),
            fast_ansi: String::with_capacity(4096),
            zero_ansi: String::with_capacity(4096),
            cursor: 0,
            finished: false,
            current_ms: 0.0,
            bytes_sent: 0,
            fast_emitted_vrows: Vec::new(),
            zero_emitted_vrows: Vec::new(),
            fast_flickers: 0,
            zero_flickers: 0,
            fast_ansi_total: 0,
            zero_ansi_total: 0,
            fast_lex_us_total: 0.0,
            zero_lex_us_total: 0.0,
            fast_samples: Vec::with_capacity(SAMPLE_CAP),
            zero_samples: Vec::with_capacity(SAMPLE_CAP),
        };
        let resp = StreamOpenResponse {
            total_chunks,
            total_bytes,
            total_duration_ms: duration_ms,
        };
        (session, resp)
    }

    fn reset_state(&mut self) {
        self.fast_doc = Document::new(self.lang, self.theme.clone());
        self.fast_doc.set_stability(Stability::Fast);
        self.zero_doc = Document::new(self.lang, self.theme.clone());
        self.zero_doc.set_stability(Stability::ZeroFlicker);
        self.fast_r = AnsiRenderer::new(self.opts);
        self.zero_r = AnsiRenderer::new(self.opts);
        self.fast_prev.clear();
        self.zero_prev.clear();
        self.cursor = 0;
        self.finished = false;
        self.current_ms = 0.0;
        self.bytes_sent = 0;
        self.fast_emitted_vrows.clear();
        self.zero_emitted_vrows.clear();
        self.fast_flickers = 0;
        self.zero_flickers = 0;
        self.fast_ansi_total = 0;
        self.zero_ansi_total = 0;
        self.fast_lex_us_total = 0.0;
        self.zero_lex_us_total = 0.0;
        self.fast_samples.clear();
        self.zero_samples.clear();
    }

    fn push_sample(buf: &mut Vec<f64>, val: f64) {
        if buf.len() >= SAMPLE_CAP {
            buf.remove(0);
        }
        buf.push(val);
    }

    fn lex_lane_budgeted(
        doc: &mut Document<Language>,
        raw_delta_mode: bool,
        budget_us: f64,
        sim_lag_us: f64,
    ) -> (f64, bool) {
        let start = now_us();
        if !raw_delta_mode || budget_us <= 0.0 {
            let stale_before = count_stale_lines(doc);
            if sim_lag_us > 0.0 && stale_before > 0 {
                let count_f = f64::from(u32::try_from(stale_before).unwrap_or(1));
                busy_wait_us((sim_lag_us * count_f).min(40_000.0));
            }
            doc.lex(Until::End);
            let dt = (now_us() - start).max(0.0);
            return (dt, true);
        }

        // Progressive line-by-line lexing under a hard per-frame deadline.
        let mut lexed_any = false;
        while let Some(next_line) = first_stale_line(doc) {
            if lexed_any && (now_us() - start) >= budget_us {
                break;
            }
            if sim_lag_us > 0.0 {
                if (now_us() - start) + sim_lag_us > budget_us {
                    // Leave this line stale for the next display frame instead
                    // of blowing the frame budget.
                    break;
                }
                busy_wait_us(sim_lag_us);
            }
            doc.lex(Until::Line(next_line));
            lexed_any = true;
            if (now_us() - start) >= budget_us {
                break;
            }
        }
        // If no completed lines are stale, check the open provisional tail line
        // when time remains in budget.
        if first_stale_line(doc).is_none() && (now_us() - start) < budget_us {
            if sim_lag_us > 0.0 && (now_us() - start) + sim_lag_us <= budget_us {
                busy_wait_us(sim_lag_us);
                doc.lex(Until::End);
                lexed_any = true;
            } else if sim_lag_us <= 0.0 {
                doc.lex(Until::End);
                lexed_any = true;
            }
        }
        let dt = (now_us() - start).max(0.0);
        (dt, lexed_any)
    }

    pub(crate) fn step(&mut self, req: &StreamStepRequest) -> LiveStepOut {
        let target_ms = req.target_ms.clamp(0.0, self.duration_ms);
        let force_render = req.force_render.unwrap_or(false);
        let raw_delta_mode = req.deadline_mode == "raw-delta";
        let half_budget = if req.budget_us > 0.0 { req.budget_us * 0.5 } else { 0.0 };
        let sim_lag_us = req.sim_lag_us.clamp(0.0, 20_000.0);

        let mut reset_flickers = false;
        let is_seek_back = target_ms + 0.01 < self.current_ms;
        if is_seek_back {
            self.reset_state();
            reset_flickers = true;
        }
        self.current_ms = target_ms;

        let total_chunks = self.schedule.len();
        let mut target_cursor = self.cursor;
        while target_cursor < total_chunks && self.schedule[target_cursor].arrive_ms <= target_ms {
            target_cursor += 1;
        }

        let is_big_jump = is_seek_back || target_cursor.saturating_sub(self.cursor) > 24;
        let mut new_flickers: Vec<FlickerEventOut> = Vec::new();
        let mut pushed_any = false;
        let mut frame_lex_us = 0.0_f64;
        let fast_prev_lines = self.fast_emitted_vrows.len();
        let zero_prev_lines = self.zero_emitted_vrows.len();
        let mut fast_dirty_start = fast_prev_lines.saturating_sub(1);
        let mut zero_dirty_start = zero_prev_lines.saturating_sub(1);

        if is_big_jump {
            // Fast-forward cleanly for scrubbing / loop restart.
            let t0 = now_us();
            while self.cursor < target_cursor {
                let range = self.schedule[self.cursor].range.clone();
                let slice = self.text.get(range).unwrap_or("");
                self.fast_doc.push_str(slice);
                self.zero_doc.push_str(slice);
                self.bytes_sent = self.bytes_sent.saturating_add(slice.len());
                self.cursor += 1;
                pushed_any = true;
            }
            if self.cursor == total_chunks && !self.finished {
                self.fast_doc.finish();
                self.zero_doc.finish();
                self.finished = true;
            }
            self.fast_doc.lex(Until::End);
            self.zero_doc.lex(Until::End);
            let dt = (now_us() - t0).max(0.0);
            frame_lex_us = dt;
            self.fast_lex_us_total += dt * 0.5;
            self.zero_lex_us_total += dt * 0.5;
            self.fast_flickers = self
                .fast_flickers
                .saturating_add(diff_and_update_dirty_lines(
                    &mut self.fast_prev,
                    &mut self.fast_doc,
                    "fast",
                    self.cursor,
                    &mut new_flickers,
                ));
            self.zero_flickers = self
                .zero_flickers
                .saturating_add(diff_and_update_dirty_lines(
                    &mut self.zero_prev,
                    &mut self.zero_doc,
                    "zero-flicker",
                    self.cursor,
                    &mut new_flickers,
                ));
        } else {
            // Real-time incremental frame advance: push arrived chunks and lex
            // under the configured highlight deadline policy.
            let chunks_this_frame = target_cursor.saturating_sub(self.cursor);
            while self.cursor < target_cursor {
                let range = self.schedule[self.cursor].range.clone();
                let slice = self.text.get(range).unwrap_or("");
                fast_dirty_start =
                    fast_dirty_start.min(self.fast_doc.line_count().saturating_sub(1));
                zero_dirty_start =
                    zero_dirty_start.min(self.zero_doc.line_count().saturating_sub(1));

                self.fast_doc.push_str(slice);
                self.zero_doc.push_str(slice);
                self.bytes_sent = self.bytes_sent.saturating_add(slice.len());
                self.cursor += 1;
                pushed_any = true;

                // Alternate lane lexing order every chunk so coarse browser
                // timer ticks distribute symmetrically across Fast and
                // ZeroFlicker.
                if !raw_delta_mode && sim_lag_us <= 0.0 {
                    let (fdt, zdt) = if self.cursor.is_multiple_of(2) {
                        let t0 = now_us();
                        self.fast_doc.lex(Until::End);
                        let t1 = now_us();
                        self.zero_doc.lex(Until::End);
                        let t2 = now_us();
                        ((t1 - t0).max(0.0), (t2 - t1).max(0.0))
                    } else {
                        let t0 = now_us();
                        self.zero_doc.lex(Until::End);
                        let t1 = now_us();
                        self.fast_doc.lex(Until::End);
                        let t2 = now_us();
                        ((t2 - t1).max(0.0), (t1 - t0).max(0.0))
                    };
                    self.fast_lex_us_total += fdt;
                    self.zero_lex_us_total += zdt;
                    frame_lex_us += fdt + zdt;
                    self.fast_flickers =
                        self.fast_flickers
                            .saturating_add(diff_and_update_dirty_lines(
                                &mut self.fast_prev,
                                &mut self.fast_doc,
                                "fast",
                                self.cursor,
                                &mut new_flickers,
                            ));
                    self.zero_flickers =
                        self.zero_flickers
                            .saturating_add(diff_and_update_dirty_lines(
                                &mut self.zero_prev,
                                &mut self.zero_doc,
                                "zero-flicker",
                                self.cursor,
                                &mut new_flickers,
                            ));
                }
            }

            if self.cursor == total_chunks && !self.finished {
                self.fast_doc.finish();
                self.zero_doc.finish();
                self.finished = true;
                pushed_any = true;
            }

            let fast_first_stale = first_stale_line(&self.fast_doc);
            let zero_first_stale = first_stale_line(&self.zero_doc);
            if let Some(s) = fast_first_stale {
                fast_dirty_start = fast_dirty_start.min(s);
            }
            if let Some(s) = zero_first_stale {
                zero_dirty_start = zero_dirty_start.min(s);
            }

            if raw_delta_mode
                || sim_lag_us > 0.0
                || fast_first_stale.is_some()
                || zero_first_stale.is_some()
            {
                let (fdt, f_lexed, zdt, z_lexed) = if self.cursor.is_multiple_of(2) {
                    let (fd, fl) = Self::lex_lane_budgeted(
                        &mut self.fast_doc,
                        raw_delta_mode,
                        half_budget,
                        sim_lag_us,
                    );
                    let (zd, zl) = Self::lex_lane_budgeted(
                        &mut self.zero_doc,
                        raw_delta_mode,
                        half_budget,
                        sim_lag_us,
                    );
                    (fd, fl, zd, zl)
                } else {
                    let (zd, zl) = Self::lex_lane_budgeted(
                        &mut self.zero_doc,
                        raw_delta_mode,
                        half_budget,
                        sim_lag_us,
                    );
                    let (fd, fl) = Self::lex_lane_budgeted(
                        &mut self.fast_doc,
                        raw_delta_mode,
                        half_budget,
                        sim_lag_us,
                    );
                    (fd, fl, zd, zl)
                };
                self.fast_lex_us_total += fdt;
                self.zero_lex_us_total += zdt;
                frame_lex_us += fdt + zdt;
                if f_lexed {
                    self.fast_flickers =
                        self.fast_flickers
                            .saturating_add(diff_and_update_dirty_lines(
                                &mut self.fast_prev,
                                &mut self.fast_doc,
                                "fast",
                                self.cursor,
                                &mut new_flickers,
                            ));
                }
                if z_lexed {
                    self.zero_flickers =
                        self.zero_flickers
                            .saturating_add(diff_and_update_dirty_lines(
                                &mut self.zero_prev,
                                &mut self.zero_doc,
                                "zero-flicker",
                                self.cursor,
                                &mut new_flickers,
                            ));
                }
            }

            if chunks_this_frame > 0 && frame_lex_us > 0.0 {
                let denom = f64::from(u32::try_from(chunks_this_frame).unwrap_or(1));
                Self::push_sample(&mut self.fast_samples, (frame_lex_us * 0.5) / denom);
                Self::push_sample(&mut self.zero_samples, (frame_lex_us * 0.5) / denom);
            }
        }

        let fast_stale = count_stale_lines(&self.fast_doc);
        let zero_stale = count_stale_lines(&self.zero_doc);
        let dirty = pushed_any || force_render || is_seek_back || fast_stale > 0 || zero_stale > 0;
        let mut reset_terminal = is_big_jump || force_render || fast_prev_lines == 0;

        if dirty {
            if !reset_terminal {
                let fast_ok = render_incremental_delta(
                    &self.fast_doc,
                    &mut self.fast_r,
                    &self.fast_emitted_vrows,
                    fast_dirty_start,
                    self.rows,
                    &mut self.fast_ansi,
                );
                let zero_ok = render_incremental_delta(
                    &self.zero_doc,
                    &mut self.zero_r,
                    &self.zero_emitted_vrows,
                    zero_dirty_start,
                    self.rows,
                    &mut self.zero_ansi,
                );
                if !fast_ok || !zero_ok {
                    reset_terminal = true;
                }
            }
            if reset_terminal {
                render_full_document(&self.fast_doc, &mut self.fast_r, &mut self.fast_ansi);
                render_full_document(&self.zero_doc, &mut self.zero_r, &mut self.zero_ansi);
            }
            record_emitted_vrows(&self.fast_doc, self.cols, &mut self.fast_emitted_vrows);
            record_emitted_vrows(&self.zero_doc, self.cols, &mut self.zero_emitted_vrows);
            self.fast_ansi_total = self.fast_ansi_total.saturating_add(self.fast_ansi.len());
            self.zero_ansi_total = self.zero_ansi_total.saturating_add(self.zero_ansi.len());
        }

        let bytes_f = f64::from(u32::try_from(self.bytes_sent).unwrap_or(u32::MAX));
        let chunks_f = f64::from(u32::try_from(self.cursor).unwrap_or(u32::MAX));
        let sim_s = (self.current_ms / 1000.0).max(0.001);
        let fast_s = if self.fast_lex_us_total > 1.0 {
            self.fast_lex_us_total / 1_000_000.0
        } else {
            sim_s
        };
        let zero_s = if self.zero_lex_us_total > 1.0 {
            self.zero_lex_us_total / 1_000_000.0
        } else {
            sim_s
        };

        LiveStepOut {
            dirty,
            reset_terminal,
            reset_flickers,
            t_ms: self.current_ms,
            total_duration_ms: self.duration_ms,
            chunks: self.cursor,
            total_chunks,
            bytes: self.bytes_sent,
            total_bytes: self.text.len(),
            done: self.cursor >= total_chunks && fast_stale == 0 && zero_stale == 0,
            frame_lex_us: (frame_lex_us * 10.0).round() / 10.0,
            fast: LiveLaneOut {
                mib_s: bytes_f / (1024.0 * 1024.0) / fast_s,
                chunks_s: chunks_f / fast_s,
                p99_us: p99_rounded(&self.fast_samples),
                flickers: self.fast_flickers,
                ansi_bytes: self.fast_ansi_total,
                stale_lines: fast_stale,
                ansi: if dirty { self.fast_ansi.clone() } else { String::new() },
            },
            zero: LiveLaneOut {
                mib_s: bytes_f / (1024.0 * 1024.0) / zero_s,
                chunks_s: chunks_f / zero_s,
                p99_us: p99_rounded(&self.zero_samples),
                flickers: self.zero_flickers,
                ansi_bytes: self.zero_ansi_total,
                stale_lines: zero_stale,
                ansi: if dirty { self.zero_ansi.clone() } else { String::new() },
            },
            new_flickers,
        }
    }
}

pub(crate) fn stream_replay(
    req: &StreamReplayRequest,
    custom_themes: &HashMap<String, Theme>,
) -> Vec<CompareFrameOut> {
    let scenario = find_scenario(req.scenario.as_deref().unwrap_or("agent-uv-docker"));
    let raw_text = req.code.as_deref().unwrap_or(scenario.text);
    let text = clamp_utf8_prefix(raw_text, MAX_STREAM_BYTES);
    let lang = req
        .language
        .as_deref()
        .and_then(Language::from_name)
        .unwrap_or(scenario.language);

    let (_, theme) = resolve_theme(&req.theme, custom_themes);
    let depth = match req.depth.as_str() {
        "16" => ColorDepth::Ansi16,
        "256" => ColorDepth::Ansi256,
        _ => ColorDepth::TrueColor,
    };

    let chunks = build_chunks(text, &req.cadence);
    let total_chunks = chunks.len();
    let total_bytes = text.len();
    let total_weight: u64 = chunks.iter().map(|(_, w)| *w).sum::<u64>().max(1);
    let duration_ms = req.duration_s.clamp(1.0, 90.0) * 1000.0;

    let mut fast_doc = Document::new(lang, theme.clone());
    fast_doc.set_stability(Stability::Fast);
    let mut zero_doc = Document::new(lang, theme);
    zero_doc.set_stability(Stability::ZeroFlicker);

    let opts = AnsiOptions::builder()
        .color_depth(depth)
        .background(AnsiBackground::None)
        .dim_provisional(true)
        .reset_at_eol(true)
        .build();
    let mut fast_r = AnsiRenderer::new(opts);
    let mut zero_r = AnsiRenderer::new(opts);

    let cols = req.cols.clamp(40, 240);
    let rows = req.rows.clamp(10, 80);

    let stride = (total_chunks / 180).max(1);
    let mut frames = Vec::with_capacity((total_chunks / stride) + 4);

    let mut fast_prev: Vec<Vec<Style>> = Vec::new();
    let mut zero_prev: Vec<Vec<Style>> = Vec::new();
    let mut fast_flickers = 0_usize;
    let mut zero_flickers = 0_usize;
    let mut pending_flickers: Vec<FlickerEventOut> = Vec::new();
    let mut fast_ansi = String::with_capacity(4096);
    let mut zero_ansi = String::with_capacity(4096);
    let mut fast_ansi_total = 0_usize;
    let mut zero_ansi_total = 0_usize;
    let mut bytes_sent = 0_usize;
    let mut acc_weight = 0_u64;
    let mut seq = 0_usize;

    let mut fast_lex_us_total = 0.0_f64;
    let mut zero_lex_us_total = 0.0_f64;
    let mut fast_batch_us = 0.0_f64;
    let mut zero_batch_us = 0.0_f64;
    let mut batch_chunks = 0_usize;
    let mut fast_samples: Vec<f64> = Vec::with_capacity(200);
    let mut zero_samples: Vec<f64> = Vec::with_capacity(200);

    for (idx, (range, w)) in chunks.iter().enumerate() {
        let slice = text.get(range.clone()).unwrap_or("");
        let is_last = idx + 1 == total_chunks;

        let t0 = now_us();
        fast_doc.push_str(slice);
        fast_doc.lex(Until::End);
        if is_last {
            fast_doc.finish();
            fast_doc.lex(Until::End);
        }
        let t1 = now_us();
        let fast_dt = (t1 - t0).max(0.0);
        fast_lex_us_total += fast_dt;
        fast_batch_us += fast_dt;

        let t2 = now_us();
        zero_doc.push_str(slice);
        zero_doc.lex(Until::End);
        if is_last {
            zero_doc.finish();
            zero_doc.lex(Until::End);
        }
        let t3 = now_us();
        let zero_dt = (t3 - t2).max(0.0);
        zero_lex_us_total += zero_dt;
        zero_batch_us += zero_dt;
        batch_chunks = batch_chunks.saturating_add(1);

        fast_flickers = fast_flickers.saturating_add(diff_and_update_dirty_lines(
            &mut fast_prev,
            &mut fast_doc,
            "fast",
            idx + 1,
            &mut pending_flickers,
        ));
        zero_flickers = zero_flickers.saturating_add(diff_and_update_dirty_lines(
            &mut zero_prev,
            &mut zero_doc,
            "zero-flicker",
            idx + 1,
            &mut pending_flickers,
        ));

        bytes_sent = bytes_sent.saturating_add(slice.len());
        acc_weight = acc_weight.saturating_add(*w);

        let should_emit = idx % stride == 0 || is_last;
        if !should_emit {
            continue;
        }

        let batch_f = f64::from(u32::try_from(batch_chunks.max(1)).unwrap_or(1));
        fast_samples.push(fast_batch_us / batch_f);
        zero_samples.push(zero_batch_us / batch_f);
        fast_batch_us = 0.0;
        zero_batch_us = 0.0;
        batch_chunks = 0;

        render_viewport(&fast_doc, &mut fast_r, cols, rows, &mut fast_ansi);
        render_viewport(&zero_doc, &mut zero_r, cols, rows, &mut zero_ansi);
        fast_ansi_total = fast_ansi_total.saturating_add(fast_ansi.len());
        zero_ansi_total = zero_ansi_total.saturating_add(zero_ansi.len());

        let acc_f = f64::from(u32::try_from(acc_weight).unwrap_or(u32::MAX));
        let total_w_f = f64::from(u32::try_from(total_weight).unwrap_or(u32::MAX)).max(1.0);
        let t_ms = duration_ms * acc_f / total_w_f;
        let bytes_f = f64::from(u32::try_from(bytes_sent).unwrap_or(u32::MAX));
        let chunks_f = f64::from(u32::try_from(idx + 1).unwrap_or(u32::MAX));

        let sim_s = (t_ms / 1000.0).max(0.001);
        let fast_s = if fast_lex_us_total > 1.0 { fast_lex_us_total / 1_000_000.0 } else { sim_s };
        let zero_s = if zero_lex_us_total > 1.0 { zero_lex_us_total / 1_000_000.0 } else { sim_s };

        seq = seq.saturating_add(1);
        frames.push(CompareFrameOut {
            seq,
            pass: 1,
            t_ms,
            chunks: idx + 1,
            total_chunks,
            bytes: bytes_sent,
            total_bytes,
            total_lines: fast_doc.line_count(),
            done: is_last,
            fast: LaneMetricsOut {
                mib_s: bytes_f / (1024.0 * 1024.0) / fast_s,
                chunks_s: chunks_f / fast_s,
                p99_us: p99_rounded(&fast_samples),
                flickers: fast_flickers,
                ansi_bytes: fast_ansi_total,
                ansi: fast_ansi.clone(),
            },
            zero: LaneMetricsOut {
                mib_s: bytes_f / (1024.0 * 1024.0) / zero_s,
                chunks_s: chunks_f / zero_s,
                p99_us: p99_rounded(&zero_samples),
                flickers: zero_flickers,
                ansi_bytes: zero_ansi_total,
                ansi: zero_ansi.clone(),
            },
            new_flickers: std::mem::take(&mut pending_flickers),
        });
    }

    frames
}
