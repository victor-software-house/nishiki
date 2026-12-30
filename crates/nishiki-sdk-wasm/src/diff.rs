//! Packed line diffing, intraline spans, moved blocks, and unified diff
//! formatting.

use nishiki::diff::{
    DiffAlgorithm, DiffOptions, EditOp, HunkSlider, IntralineMode, MoveDetection, WhitespaceMode,
    diff_lines as compute_diff_lines,
};

use crate::{DIFF_LINE_STRIDE, state::SdkEngine};

/// Bitmask for diff algorithm bits (`0..2`).
pub const DIFF_FLAG_ALGORITHM_MASK: u32 = 0b11;

/// Flag value selecting [`DiffAlgorithm::Patience`].
pub const DIFF_FLAG_ALGORITHM_PATIENCE: u32 = 1;

/// Flag value selecting [`DiffAlgorithm::Myers`].
pub const DIFF_FLAG_ALGORITHM_MYERS: u32 = 2;

/// Flag value selecting [`DiffAlgorithm::Wu`].
pub const DIFF_FLAG_ALGORITHM_WU: u32 = 3;

/// Bitmask for intraline highlight bits (`2..4`).
pub const DIFF_FLAG_INTRALINE_MASK: u32 = 0b11 << 2;

/// Flag value selecting [`IntralineMode::Char`].
pub const DIFF_FLAG_INTRALINE_CHAR: u32 = 1 << 2;

/// Flag value selecting [`IntralineMode::Off`].
pub const DIFF_FLAG_INTRALINE_OFF: u32 = 2 << 2;

/// Bitmask for whitespace handling bits (`4..6`).
pub const DIFF_FLAG_WHITESPACE_MASK: u32 = 0b11 << 4;

/// Flag value selecting [`WhitespaceMode::IgnoreTrailing`].
pub const DIFF_FLAG_WHITESPACE_TRAILING: u32 = 1 << 4;

/// Flag value selecting [`WhitespaceMode::IgnoreAll`].
pub const DIFF_FLAG_WHITESPACE_ALL: u32 = 2 << 4;

/// Flag bit disabling the indent-aware hunk slider (`1 << 6`).
pub const DIFF_FLAG_DISABLE_SLIDER: u32 = 1 << 6;

/// Flag bit enabling exact block-move detection with `min_lines = 3`
/// (`1 << 7`).
pub const DIFF_FLAG_ENABLE_MOVES: u32 = 1 << 7;

#[inline]
fn to_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn decode_options(flags: u32, context_lines: u32) -> DiffOptions {
    let algorithm = match flags & DIFF_FLAG_ALGORITHM_MASK {
        DIFF_FLAG_ALGORITHM_PATIENCE => DiffAlgorithm::Patience,
        DIFF_FLAG_ALGORITHM_MYERS => DiffAlgorithm::Myers,
        DIFF_FLAG_ALGORITHM_WU => DiffAlgorithm::Wu,
        _ => DiffAlgorithm::Histogram,
    };
    let intraline = match flags & DIFF_FLAG_INTRALINE_MASK {
        DIFF_FLAG_INTRALINE_CHAR => IntralineMode::Char,
        DIFF_FLAG_INTRALINE_OFF => IntralineMode::Off,
        _ => IntralineMode::Word,
    };
    let whitespace = match flags & DIFF_FLAG_WHITESPACE_MASK {
        DIFF_FLAG_WHITESPACE_TRAILING => WhitespaceMode::IgnoreTrailing,
        DIFF_FLAG_WHITESPACE_ALL => WhitespaceMode::IgnoreAll,
        _ => WhitespaceMode::Exact,
    };
    let slider = if flags & DIFF_FLAG_DISABLE_SLIDER != 0 {
        HunkSlider::Disabled
    } else {
        HunkSlider::Enabled
    };
    let move_detection = if flags & DIFF_FLAG_ENABLE_MOVES != 0 {
        MoveDetection::Exact { min_lines: 3 }
    } else {
        MoveDetection::Off
    };
    let context = usize::try_from(context_lines).unwrap_or(3);
    DiffOptions::new()
        .with_algorithm(algorithm)
        .with_intraline(intraline)
        .with_whitespace(whitespace)
        .with_slider(slider)
        .with_move_detection(move_detection)
        .with_context_lines(context)
}

/// Collects `(byte_start, byte_len)` for each line of `text`, matching
/// `nishiki-diff`'s line splitting (stripping only `\n` and preserving `\r`).
fn collect_line_spans(text: &str) -> Vec<(u32, u32)> {
    if text.is_empty() {
        return Vec::new();
    }
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut start = 0_usize;

    for (idx, &byte) in bytes.iter().enumerate() {
        if byte == b'\n' {
            spans.push((to_u32(start), to_u32(idx.saturating_sub(start))));
            start = idx + 1;
        }
    }

    if start < bytes.len() {
        spans.push((to_u32(start), to_u32(bytes.len().saturating_sub(start))));
    }

    spans
}

const fn encode_op(op: EditOp) -> u32 {
    match op {
        EditOp::Equal => 0,
        EditOp::Delete => 1,
        EditOp::Insert | _ => 2,
    }
}

impl SdkEngine {
    /// Computes a packed line diff between `old` and `new`.
    ///
    /// Populates `diff_lines_buf`, `diff_hunks_buf`, `diff_spans_buf`,
    /// `diff_moves_buf`, and `diff_stats`, returning the total line count.
    pub fn diff_lines(&mut self, old: &str, new: &str, flags: u32, context_lines: u32) -> usize {
        let options = decode_options(flags, context_lines);
        let result = compute_diff_lines(old, new, &options);
        let old_spans = collect_line_spans(old);
        let new_spans = collect_line_spans(new);

        self.diff.lines.clear();
        self.diff.hunks.clear();
        self.diff.spans.clear();
        self.diff.moves.clear();

        self.diff
            .lines
            .reserve(result.lines.len().saturating_mul(DIFF_LINE_STRIDE));

        for line in &result.lines {
            let op_code = encode_op(line.op);
            let old_line = line.old_line.map_or(0, to_u32);
            let new_line = line.new_line.map_or(0, to_u32);
            let (byte_start, byte_len, old_byte_start, old_byte_len) = match line.op {
                EditOp::Delete => {
                    let (start, len) = line
                        .old_line
                        .and_then(|n| n.checked_sub(1))
                        .and_then(|idx| old_spans.get(idx).copied())
                        .unwrap_or_else(|| (0, to_u32(line.text.len())));
                    (start, len, 0, 0)
                }
                EditOp::Equal => {
                    let (new_start, new_len) = line
                        .new_line
                        .and_then(|n| n.checked_sub(1))
                        .and_then(|idx| new_spans.get(idx).copied())
                        .unwrap_or_else(|| (0, to_u32(line.text.len())));
                    let (old_start, old_len) = line
                        .old_line
                        .and_then(|n| n.checked_sub(1))
                        .and_then(|idx| old_spans.get(idx).copied())
                        .unwrap_or((new_start, new_len));
                    (new_start, new_len, old_start, old_len)
                }
                EditOp::Insert | _ => {
                    let (start, len) = line
                        .new_line
                        .and_then(|n| n.checked_sub(1))
                        .and_then(|idx| new_spans.get(idx).copied())
                        .unwrap_or_else(|| (0, to_u32(line.text.len())));
                    (start, len, 0, 0)
                }
            };
            let span_start_idx = to_u32(self.diff.spans.len() / 2);
            let span_count = to_u32(line.highlights.len());
            for span in &line.highlights {
                self.diff.spans.push(to_u32(span.start));
                self.diff.spans.push(to_u32(span.end));
            }
            self.diff.lines.extend([
                op_code,
                old_line,
                new_line,
                byte_start,
                byte_len,
                span_start_idx,
                span_count,
                old_byte_start,
                old_byte_len,
            ]);
        }

        let mut search_from = 0_usize;
        for hunk in &result.hunks {
            let mut line_start_idx = search_from;
            if let Some(first) = hunk.lines.first() {
                while let Some(candidate) = result.lines.get(line_start_idx) {
                    if candidate.op == first.op
                        && candidate.old_line == first.old_line
                        && candidate.new_line == first.new_line
                    {
                        break;
                    }
                    line_start_idx += 1;
                }
                search_from = line_start_idx.saturating_add(hunk.lines.len());
            }
            self.diff.hunks.extend([
                to_u32(hunk.old_start),
                to_u32(hunk.old_count),
                to_u32(hunk.new_start),
                to_u32(hunk.new_count),
                to_u32(line_start_idx),
                to_u32(hunk.lines.len()),
            ]);
        }

        for moved in &result.moves {
            self.diff.moves.push(to_u32(moved.old_start));
            self.diff.moves.push(to_u32(moved.new_start));
            self.diff.moves.push(to_u32(moved.line_count));
        }

        self.diff.stats = [
            to_u32(result.stats.additions),
            to_u32(result.stats.deletions),
            to_u32(result.stats.unchanged),
            to_u32(result.hunks.len()),
        ];

        result.lines.len()
    }

    /// Computes a unified diff between `old` and `new` and writes UTF-8 output
    /// into [`Self::output_bytes`].
    ///
    /// Returns the UTF-8 byte length written.
    pub fn diff_unified(&mut self, old: &str, new: &str, flags: u32, context_lines: u32) -> usize {
        let options = decode_options(flags, context_lines);
        let result = compute_diff_lines(old, new, &options);
        let unified = result.to_unified_string("a", "b");
        self.output_bytes.clear();
        self.output_bytes.extend_from_slice(unified.as_bytes());
        self.output_bytes.len()
    }
}
