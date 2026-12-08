//! Deterministic UTF-8 chunking, token-rate scheduling, and terminal
//! display-width math shared by live streaming and `.cast` replay.

use std::ops::Range;

/// Hard upper bound on a single streamed scenario buffer (128 KiB).
pub(crate) const MAX_STREAM_BYTES: usize = 128 * 1024;

/// Approximate UTF-8 bytes per LLM token (standard ~4 chars/token BPE ratio).
pub(crate) const BYTES_PER_TOKEN: f64 = 4.0;

/// Minimum and maximum supported token arrival rates (`tok/s`).
pub(crate) const MIN_TPS: f64 = 10.0;
pub(crate) const MAX_TPS: f64 = 50_000.0;

/// One UTF-8 slice scheduled to arrive at `arrive_ms` along `[0..duration_ms]`.
pub(crate) struct ScheduledChunk {
    pub(crate) range: Range<usize>,
    pub(crate) arrive_ms: f64,
}

/// Clamps `text` to at most `max_bytes` on a valid UTF-8 boundary.
#[inline]
pub(crate) fn clamp_utf8_prefix(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text.get(..end).unwrap_or("")
}

/// Computes total playback duration in milliseconds for `total_bytes` at `tps`
/// tokens per second.
#[inline]
pub(crate) fn duration_ms_for_tps(total_bytes: usize, tps: f64) -> f64 {
    let clamped_tps = if tps.is_finite() {
        tps.clamp(MIN_TPS, MAX_TPS)
    } else {
        250.0
    };
    let bytes_f = f64::from(u32::try_from(total_bytes).unwrap_or(u32::MAX));
    let tokens = (bytes_f / BYTES_PER_TOKEN).max(1.0);
    (tokens / clamped_tps) * 1000.0
}

/// Splits `text` into smooth token-sized UTF-8 slices (~4 bytes each) so high
/// refresh-rate displays receive crisp incremental updates at exact `tok/s`.
pub(crate) fn build_chunks(text: &str) -> Vec<Range<usize>> {
    if text.is_empty() {
        return Vec::new();
    }
    let step = 4_usize;
    let mut out = Vec::with_capacity(text.len() / step + 1);
    let mut start = 0_usize;
    while start < text.len() {
        let mut end = start.saturating_add(step).min(text.len());
        while end < text.len() && !text.is_char_boundary(end) {
            end += 1;
        }
        out.push(start..end);
        start = end;
    }
    out
}

/// Maps chunks onto constant-velocity arrival timestamps matching `tps`
/// tokens per second.
///
/// No chunk arrives after `duration_ms`, so a step to the end delivers every chunk.
/// The product and quotient for the last chunk can round one unit past it.
pub(crate) fn build_schedule(text: &str, tps: f64) -> (Vec<ScheduledChunk>, f64) {
    let duration_ms = duration_ms_for_tps(text.len(), tps);
    let ranges = build_chunks(text);
    let total_bytes_f = f64::from(u32::try_from(text.len()).unwrap_or(u32::MAX)).max(1.0);
    let mut out = Vec::with_capacity(ranges.len());
    for range in ranges {
        let end_f = f64::from(u32::try_from(range.end).unwrap_or(u32::MAX));
        out.push(ScheduledChunk {
            range,
            arrive_ms: (duration_ms * end_f / total_bytes_f).min(duration_ms),
        });
    }
    (out, duration_ms)
}

#[inline]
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

/// Counts wrapped terminal visual rows for a single logical line at `cols`.
pub(crate) fn visual_rows(line: &str, cols: usize) -> usize {
    let width = cols.max(1);
    if line.is_ascii() && !line.as_bytes().iter().any(|&b| b < 0x20 || b == 0x7f) {
        return line.len().saturating_sub(1) / width + 1;
    }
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
