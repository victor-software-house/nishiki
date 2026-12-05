//! Chunking, LLM-like bursty pacing schedules, and wrap-safe ANSI viewport
//! rendering for `stream-sim`.

use std::ops::Range;
use std::time::Duration;

use nishiki::{AnsiRenderer, Document, Language, SYNC_END, SYNC_START};

/// Stream delivery cadence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cadence {
    /// Realistic LLM token-sized chunks with bursty inter-token pauses.
    Llm,
    /// Uniform byte chunks at a steady rate or target duration.
    Steady,
    /// Uncapped firehose speed for throughput and latency stress tests.
    Firehose,
}

/// One scheduled stream chunk with its source byte range and target emit time
/// relative to the start of the pass.
#[derive(Clone, Debug)]
pub struct ScheduledChunk {
    /// UTF-8 byte range in the scenario source text.
    pub range: Range<usize>,
    /// Target offset from pass start when this chunk should arrive.
    pub target_at: Duration,
}

/// Splits `text` into UTF-8 safe chunks of at most `max_bytes` (rounding up
/// only when a single UTF-8 scalar exceeds `max_bytes`).
#[must_use]
pub fn chunk_ranges(text: &str, max_bytes: usize) -> Vec<Range<usize>> {
    let step = max_bytes.max(1);
    let mut ranges = Vec::with_capacity(text.len() / step + 1);
    let mut start = 0;
    while start < text.len() {
        let mut end = start.saturating_add(step).min(text.len());
        while end < text.len() && !text.is_char_boundary(end) {
            end += 1;
        }
        ranges.push(start..end);
        start = end;
    }
    ranges
}

/// Deterministic xorshift64 PRNG so LLM cadence traces stay reproducible.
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

    fn range_usize(&mut self, low: usize, high_inclusive: usize) -> usize {
        let span = high_inclusive.saturating_sub(low).saturating_add(1);
        let picked =
            usize::try_from(self.next_u64() % u64::try_from(span).unwrap_or(1)).unwrap_or(0);
        low.saturating_add(picked)
    }
}

/// Splits `text` into realistic LLM subword-token chunks (3..=16 bytes,
/// snapping softly near ASCII spaces, newlines, and punctuation) with bursty
/// relative timing weights.
fn build_llm_chunks(text: &str) -> Vec<(Range<usize>, u64)> {
    let mut rng = Rng::new(
        u64::try_from(text.len())
            .unwrap_or(1)
            .wrapping_mul(0x517c_c1b7_2722_0a95),
    );
    let mut out = Vec::with_capacity(text.len() / 6 + 1);
    let bytes = text.as_bytes();
    let mut start = 0usize;
    let mut in_burst = 0usize;

    while start < text.len() {
        let desired = rng.range_usize(3, 14);
        let mut end = start.saturating_add(desired).min(text.len());
        while end < text.len() && !text.is_char_boundary(end) {
            end += 1;
        }

        // Snap slightly forward or backward to a newline or space when close,
        // matching BPE token boundaries.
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
        if in_burst == 0 {
            in_burst = rng.range_usize(3, 10);
        }
        in_burst = in_burst.saturating_sub(1);

        let mut weight = if in_burst > 0 { 65_u64 } else { 155_u64 };
        weight = weight.saturating_add(rng.next_u64() % 45);
        if slice.ends_with('\n') {
            weight = weight.saturating_add(140);
        }
        if slice == "\n" || slice.contains("```") {
            weight = weight.saturating_add(240);
        } else if slice.ends_with(". ") || slice.ends_with(":\n") {
            weight = weight.saturating_add(110);
        }

        out.push((start..end, weight));
        start = end;
    }
    out
}

/// Builds the full chunk delivery schedule for `cadence`, `chunk_bytes`,
/// `rate_tps`, and optional `duration_s` (`0.0` means derive from `rate_tps`).
#[must_use]
pub fn build_schedule(
    text: &str,
    cadence: Cadence,
    chunk_bytes: usize,
    rate_tps: u64,
    duration_s: f64,
) -> Vec<ScheduledChunk> {
    if cadence == Cadence::Firehose {
        return chunk_ranges(text, chunk_bytes)
            .into_iter()
            .map(|range| ScheduledChunk {
                range,
                target_at: Duration::ZERO,
            })
            .collect();
    }

    let weighted: Vec<(Range<usize>, u64)> = match cadence {
        Cadence::Llm => build_llm_chunks(text),
        Cadence::Steady => chunk_ranges(text, chunk_bytes)
            .into_iter()
            .map(|range| (range, 100_u64))
            .collect(),
        Cadence::Firehose => unreachable!(),
    };

    let total_chunks = weighted.len().max(1);
    let total_ns: u128 = if duration_s.is_finite() && duration_s > 0.0 {
        Duration::from_secs_f64(duration_s.clamp(0.5, 600.0)).as_nanos()
    } else if rate_tps > 0 {
        let chunks_u128 = u128::try_from(total_chunks).unwrap_or(1);
        chunks_u128.saturating_mul(1_000_000_000) / u128::from(rate_tps)
    } else {
        0
    };

    let weight_sum: u128 = weighted
        .iter()
        .map(|(_, w)| u128::from(*w))
        .sum::<u128>()
        .max(1);

    let mut acc = 0_u128;
    weighted
        .into_iter()
        .map(|(range, w)| {
            acc = acc.saturating_add(u128::from(w));
            let ns = total_ns.saturating_mul(acc) / weight_sum;
            let clamped = u64::try_from(ns).unwrap_or(u64::MAX);
            ScheduledChunk {
                range,
                target_at: Duration::from_nanos(clamped),
            }
        })
        .collect()
}

/// Conservative terminal cell width for one scalar (1 for narrow, 2 for East
/// Asian wide and emoji ranges, 0 for combining marks and control codes).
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

/// Counts visual terminal rows occupied by `line` at `cols` terminal columns
/// using 8-column tab stops and terminal-accurate wide-character wrapping.
fn visual_rows(line: &str, cols: usize) -> usize {
    let width = cols.max(1);
    let mut rows = 1usize;
    let mut col = 0usize;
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

/// Renders the trailing lines of `doc` that fit inside `rows` visual terminal
/// rows at width `cols` into a `DEC 2026` synchronized ANSI frame so wrapped
/// lines never overflow into phantom scrollback.
pub fn render_viewport_frame(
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
    let mut used = 0usize;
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
