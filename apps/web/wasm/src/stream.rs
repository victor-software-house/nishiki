//! Pure client-side Fast vs ZeroFlicker ANSI streaming replay generator for
//! the Ghostty Stream Lab in `nishiki-wasm`.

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
        // SAFETY: Supplied by the host JS import `env.nk_now_us`.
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
pub(crate) struct FlickerEventOut {
    pub(crate) side: &'static str,
    pub(crate) chunk: usize,
    pub(crate) line: usize,
    pub(crate) cells: usize,
    pub(crate) text: String,
    pub(crate) preview: String,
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

fn build_chunks(text: &str, cadence: &str) -> Vec<(Range<usize>, u64)> {
    if text.is_empty() {
        return Vec::new();
    }
    if cadence != "llm" {
        let step = if cadence == "firehose" { 24 } else { 10 };
        let mut out = Vec::with_capacity(text.len() / step + 1);
        let mut start = 0;
        while start < text.len() {
            let mut end = start.saturating_add(step).min(text.len());
            while end < text.len() && !text.is_char_boundary(end) {
                end += 1;
            }
            out.push((start..end, 100));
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
        let desired = rng.range_usize(3, 14);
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
            renderer.render_line_with_freshness_into(
                line.text(),
                line.tokens(),
                line.freshness(),
                doc.highlighter(),
                doc.theme(),
                out,
            );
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

    // Emit up to ~180 evenly-spaced viewport frames so scrubbing and playback
    // stay instant and 60fps across the full fixed timeline.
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

        // Report real measured WASM lexing throughput (bytes/chunks per engine
        // second), falling back to simulated stream rate only when timer
        // resolution is unavailable.
        let sim_s = (t_ms / 1000.0).max(0.001);
        let fast_s = if fast_lex_us_total > 1.0 { fast_lex_us_total / 1_000_000.0 } else { sim_s };
        let zero_s = if zero_lex_us_total > 1.0 { zero_lex_us_total / 1_000_000.0 } else { sim_s };

        let fast_mib_s = bytes_f / (1024.0 * 1024.0) / fast_s;
        let zero_mib_s = bytes_f / (1024.0 * 1024.0) / zero_s;
        let fast_chunks_s = chunks_f / fast_s;
        let zero_chunks_s = chunks_f / zero_s;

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
                mib_s: fast_mib_s,
                chunks_s: fast_chunks_s,
                p99_us: p99_rounded(&fast_samples),
                flickers: fast_flickers,
                ansi_bytes: fast_ansi_total,
                ansi: fast_ansi.clone(),
            },
            zero: LaneMetricsOut {
                mib_s: zero_mib_s,
                chunks_s: zero_chunks_s,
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
