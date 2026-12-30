//! Public diff output types, hunk grouping, split rows, and unified formatting.

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};
use core::fmt::Write as _;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{intern::TrailingNewline, pairing::push_paired_split_rows};

/// Line-level edit operation in a diff script.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum EditOp {
    /// Line is unchanged between the old and new inputs.
    Equal,
    /// Line removed from the old input.
    Delete,
    /// Line added in the new input.
    Insert,
}

/// Half-open byte range `[start, end)` within a single line's UTF-8 text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ByteSpan {
    /// Inclusive starting byte offset.
    pub start: usize,
    /// Exclusive ending byte offset.
    pub end: usize,
}

impl ByteSpan {
    /// Creates a byte span `[start, end)`.
    #[inline]
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// Length of the span in bytes.
    #[inline]
    #[must_use]
    pub const fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// Whether the span covers zero bytes.
    #[inline]
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start >= self.end
    }
}

/// One line in a computed or parsed diff.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DiffLine {
    /// Whether the line is unchanged, deleted, or inserted.
    pub op: EditOp,
    /// 1-based line number in the old input, if present.
    pub old_line: Option<usize>,
    /// 1-based line number in the new input, if present.
    pub new_line: Option<usize>,
    /// Line contents without the trailing `\n`.
    pub text: String,
    /// Original old-side line text when `op` is [`EditOp::Equal`] and
    /// whitespace normalization matched two lines with different raw bytes.
    pub old_text: Option<String>,
    /// Whether this final line lacked a trailing `\n` in the old input.
    pub old_missing_newline: bool,
    /// Whether this final line lacked a trailing `\n` in the new input.
    pub new_missing_newline: bool,
    /// Intraline changed byte spans within `text`.
    pub highlights: Vec<ByteSpan>,
}

/// Line-index range of a single unified diff hunk without owned line text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct HunkRange {
    /// 1-based start line in the old input (`0` when `old_count == 0` at start
    /// of file).
    pub old_start: usize,
    /// Number of old-input lines covered by this hunk.
    pub old_count: usize,
    /// 1-based start line in the new input (`0` when `new_count == 0` at start
    /// of file).
    pub new_start: usize,
    /// Number of new-input lines covered by this hunk.
    pub new_count: usize,
}

/// A contiguous unified diff hunk with 1-based line ranges.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Hunk {
    /// 1-based start line in the old input (`0` when `old_count == 0` at start
    /// of file).
    pub old_start: usize,
    /// Number of old-input lines covered by this hunk.
    pub old_count: usize,
    /// 1-based start line in the new input (`0` when `new_count == 0` at start
    /// of file).
    pub new_start: usize,
    /// Number of new-input lines covered by this hunk.
    pub new_count: usize,
    /// Lines belonging to this hunk in display order.
    pub lines: Vec<DiffLine>,
}

/// One side-by-side row pairing an old-side line with a new-side line.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct SplitRow {
    /// Line on the old (left) side, if any.
    pub left: Option<DiffLine>,
    /// Line on the new (right) side, if any.
    pub right: Option<DiffLine>,
}

/// Summary counts of a line diff.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DiffStats {
    /// Number of inserted lines.
    pub additions: usize,
    /// Number of deleted lines.
    pub deletions: usize,
    /// Number of unchanged lines.
    pub unchanged: usize,
}

/// An exact block of lines deleted at `old_start` and inserted at `new_start`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MovedBlock {
    /// 1-based starting line in the old input.
    pub old_start: usize,
    /// 1-based starting line in the new input.
    pub new_start: usize,
    /// Number of identical lines in the moved block.
    pub line_count: usize,
}

/// Complete output of [`diff_lines`](crate::diff_lines).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DiffResult {
    /// Full sequence of unchanged, deleted, and inserted lines.
    pub lines: Vec<DiffLine>,
    /// Grouped hunks trimmed to the configured context radius.
    pub hunks: Vec<Hunk>,
    /// Summary line counts.
    pub stats: DiffStats,
    /// Detected moved blocks (empty when move detection is off).
    pub moves: Vec<MovedBlock>,
    /// Whether the old input ended with `\n` (or was empty).
    pub old_trailing_newline: bool,
    /// Whether the new input ended with `\n` (or was empty).
    pub new_trailing_newline: bool,
}

impl DiffResult {
    /// Builds side-by-side rows from `self.lines`.
    #[must_use]
    pub fn split_rows(&self) -> Vec<SplitRow> {
        build_split_rows(&self.lines)
    }

    /// Formats `self.hunks` as a unified diff string with `old_label` and
    /// `new_label` headers.
    #[must_use]
    pub fn to_unified_string(&self, old_label: &str, new_label: &str) -> String {
        to_unified_string(&self.hunks, old_label, new_label)
    }
}

/// Groups changed lines from `lines` into [`Hunk`]s with up to `context_lines`
/// unchanged lines on each side.
#[must_use]
pub fn build_hunks(lines: &[DiffLine], context_lines: usize) -> Vec<Hunk> {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let total = lines.len();

    for (idx, line) in lines.iter().enumerate() {
        if line.op != EditOp::Equal || line.old_missing_newline != line.new_missing_newline {
            push_context_range(&mut ranges, idx, total, context_lines);
        }
    }

    ranges
        .into_iter()
        .map(|(start, end)| {
            hunk_from_slice(lines, start, lines.get(start..end).unwrap_or_default())
        })
        .collect()
}

fn push_context_range(
    ranges: &mut Vec<(usize, usize)>,
    idx: usize,
    total: usize,
    context_lines: usize,
) {
    let start = idx.saturating_sub(context_lines);
    let end = idx
        .saturating_add(context_lines)
        .saturating_add(1)
        .min(total);
    if let Some(last) = ranges.last_mut()
        && start <= last.1
    {
        last.1 = last.1.max(end);
    } else {
        ranges.push((start, end));
    }
}

/// Computes grouped [`HunkRange`]s directly from an edit script without
/// materializing owned [`DiffLine`] values.
#[must_use]
pub(crate) fn build_hunk_ranges_from_edits(
    edits: &[EditOp],
    old_len: usize,
    new_len: usize,
    old_eof: TrailingNewline,
    new_eof: TrailingNewline,
    context_lines: usize,
) -> Vec<HunkRange> {
    let old_missing_eof = !old_eof.is_present();
    let new_missing_eof = !new_eof.is_present();
    let total = edits.len();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let (mut scan_old, mut scan_new) = (0, 0);
    for (idx, &op) in edits.iter().enumerate() {
        let changed = match op {
            EditOp::Equal => {
                scan_old += 1;
                scan_new += 1;
                (old_missing_eof && scan_old == old_len) != (new_missing_eof && scan_new == new_len)
            }
            EditOp::Delete => {
                scan_old += 1;
                true
            }
            EditOp::Insert => {
                scan_new += 1;
                true
            }
        };
        if changed {
            push_context_range(&mut ranges, idx, total, context_lines);
        }
    }
    let mut hunks = Vec::with_capacity(ranges.len());
    let (mut cursor, mut old_line, mut new_line) = (0, 0, 0);

    for (start, end) in ranges {
        for &op in edits.get(cursor..start).unwrap_or_default() {
            match op {
                EditOp::Equal => {
                    old_line += 1;
                    new_line += 1;
                }
                EditOp::Delete => old_line += 1,
                EditOp::Insert => new_line += 1,
            }
        }
        let before_old = old_line;
        let before_new = new_line;
        let mut old_count = 0;
        let mut new_count = 0;
        let mut first_old: Option<usize> = None;
        let mut first_new: Option<usize> = None;

        for &op in edits.get(start..end).unwrap_or_default() {
            match op {
                EditOp::Equal => {
                    old_line += 1;
                    new_line += 1;
                    old_count += 1;
                    new_count += 1;
                    first_old = first_old.or(Some(old_line));
                    first_new = first_new.or(Some(new_line));
                }
                EditOp::Delete => {
                    old_line += 1;
                    old_count += 1;
                    first_old = first_old.or(Some(old_line));
                }
                EditOp::Insert => {
                    new_line += 1;
                    new_count += 1;
                    first_new = first_new.or(Some(new_line));
                }
            }
        }
        cursor = end;

        hunks.push(HunkRange {
            old_start: first_old.unwrap_or(before_old),
            old_count,
            new_start: first_new.unwrap_or(before_new),
            new_count,
        });
    }

    hunks
}

/// Groups changed lines into [`Hunk`]s by scanning the compact `edits` array
/// and checking for EOF trailing-newline transitions on `Equal` lines.
#[must_use]
pub(crate) fn build_hunks_from_edits(
    edits: &[EditOp],
    lines: &[DiffLine],
    context_lines: usize,
) -> Vec<Hunk> {
    let total = edits.len().min(lines.len());
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for (idx, (&op, line)) in edits
        .get(..total)
        .unwrap_or_default()
        .iter()
        .zip(lines.get(..total).unwrap_or_default().iter())
        .enumerate()
    {
        if op != EditOp::Equal || line.old_missing_newline != line.new_missing_newline {
            push_context_range(&mut ranges, idx, total, context_lines);
        }
    }
    ranges
        .into_iter()
        .map(|(start, end)| {
            hunk_from_slice(lines, start, lines.get(start..end).unwrap_or_default())
        })
        .collect()
}

fn hunk_from_slice(all_lines: &[DiffLine], start: usize, slice: &[DiffLine]) -> Hunk {
    let (mut old_count, mut new_count) = (0, 0);
    let (mut first_old, mut first_new) = (None, None);

    for line in slice {
        match line.op {
            EditOp::Equal => {
                old_count += 1;
                new_count += 1;
                first_old = first_old.or(line.old_line);
                first_new = first_new.or(line.new_line);
            }
            EditOp::Delete => {
                old_count += 1;
                first_old = first_old.or(line.old_line);
            }
            EditOp::Insert => {
                new_count += 1;
                first_new = first_new.or(line.new_line);
            }
        }
    }

    Hunk {
        old_start: first_old.unwrap_or_else(|| preceding_line(all_lines, start, |l| l.old_line)),
        old_count,
        new_start: first_new.unwrap_or_else(|| preceding_line(all_lines, start, |l| l.new_line)),
        new_count,
        lines: slice.to_vec(),
    }
}

fn preceding_line(
    lines: &[DiffLine],
    before: usize,
    side: impl Fn(&DiffLine) -> Option<usize>,
) -> usize {
    lines
        .get(..before)
        .unwrap_or_default()
        .iter()
        .rev()
        .find_map(side)
        .unwrap_or(0)
}

/// Pairs `lines` into side-by-side [`SplitRow`]s.
///
/// Unchanged lines appear on both sides, using [`DiffLine::old_text`] on the
/// left side when whitespace normalization matched differing raw lines.
/// Adjacent delete and insert runs align via
/// [`pair_block_lines`](crate::pair_block_lines), with unmatched lines paired
/// against `None`.
#[must_use]
pub fn build_split_rows(lines: &[DiffLine]) -> Vec<SplitRow> {
    let mut rows = Vec::with_capacity(lines.len());
    let mut idx = 0;

    while idx < lines.len() {
        let Some(line) = lines.get(idx) else {
            break;
        };
        if line.op == EditOp::Equal {
            let mut left = line.clone();
            if let Some(old_text) = left.old_text.take() {
                left.text = old_text;
            }
            let mut right = line.clone();
            right.old_text = None;
            rows.push(SplitRow {
                left: Some(left),
                right: Some(right),
            });
            idx += 1;
            continue;
        }

        let del_start = idx;
        while lines.get(idx).is_some_and(|l| l.op == EditOp::Delete) {
            idx += 1;
        }
        let del_end = idx;
        let ins_start = idx;
        while lines.get(idx).is_some_and(|l| l.op == EditOp::Insert) {
            idx += 1;
        }
        let ins_end = idx;

        let dels = lines.get(del_start..del_end).unwrap_or_default();
        let ins = lines.get(ins_start..ins_end).unwrap_or_default();
        push_paired_split_rows(dels, ins, &mut rows);
    }

    rows
}

/// Formats `hunks` as a standard unified diff string.
///
/// Emits `\ No newline at end of file` after any line whose source side lacked
/// a trailing newline ([`DiffLine::old_missing_newline`] or
/// [`DiffLine::new_missing_newline`]).
/// Returns an empty string when `hunks` is empty.
#[must_use]
pub fn to_unified_string(hunks: &[Hunk], old_label: &str, new_label: &str) -> String {
    if hunks.is_empty() {
        return String::new();
    }

    let mut out = String::new();
    let _ = writeln!(out, "--- {old_label}");
    let _ = writeln!(out, "+++ {new_label}");

    for hunk in hunks {
        let _ = writeln!(
            out,
            "@@ -{},{} +{},{} @@",
            hunk.old_start, hunk.old_count, hunk.new_start, hunk.new_count
        );
        for line in &hunk.lines {
            write_unified_line(&mut out, line);
        }
    }

    out
}

fn write_unified_line(out: &mut String, line: &DiffLine) {
    const NO_NEWLINE: &str = "\\ No newline at end of file";
    match line.op {
        EditOp::Equal if line.old_missing_newline != line.new_missing_newline => {
            let old_text = line.old_text.as_deref().unwrap_or(line.text.as_str());
            let _ = writeln!(out, "-{old_text}");
            if line.old_missing_newline {
                let _ = writeln!(out, "{NO_NEWLINE}");
            }
            let _ = writeln!(out, "+{}", line.text);
            if line.new_missing_newline {
                let _ = writeln!(out, "{NO_NEWLINE}");
            }
        }
        EditOp::Equal | EditOp::Delete | EditOp::Insert => {
            let (prefix, missing) = match line.op {
                EditOp::Equal => (' ', line.old_missing_newline),
                EditOp::Delete => ('-', line.old_missing_newline),
                EditOp::Insert => ('+', line.new_missing_newline),
            };
            let _ = writeln!(out, "{prefix}{}", line.text);
            if missing {
                let _ = writeln!(out, "{NO_NEWLINE}");
            }
        }
    }
}
