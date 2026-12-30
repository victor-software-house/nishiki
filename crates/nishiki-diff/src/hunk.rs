//! Public diff output types, hunk grouping, split rows, and unified formatting.

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};
use core::fmt::Write as _;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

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
    /// Whether this final line lacked a trailing `\n` in its source.
    pub missing_newline: bool,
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
        if line.op == EditOp::Equal {
            continue;
        }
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

    let mut hunks = Vec::with_capacity(ranges.len());
    for (start, end) in ranges {
        let slice = lines.get(start..end).unwrap_or_default();
        hunks.push(hunk_from_slice(lines, start, slice));
    }
    hunks
}

fn collect_edit_ranges(edits: &[EditOp], context_lines: usize) -> Vec<(usize, usize)> {
    let total = edits.len();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for (idx, &op) in edits.iter().enumerate() {
        if op == EditOp::Equal {
            continue;
        }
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
    ranges
}

/// Computes grouped [`HunkRange`]s directly from an edit script without
/// materializing owned [`DiffLine`] values.
#[must_use]
pub(crate) fn build_hunk_ranges_from_edits(
    edits: &[EditOp],
    context_lines: usize,
) -> Vec<HunkRange> {
    let ranges = collect_edit_ranges(edits, context_lines);
    let mut hunks = Vec::with_capacity(ranges.len());
    let mut cursor = 0;
    let mut old_line = 0;
    let mut new_line = 0;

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
/// rather than the full `DiffLine` vector.
#[must_use]
pub(crate) fn build_hunks_from_edits(
    edits: &[EditOp],
    lines: &[DiffLine],
    context_lines: usize,
) -> Vec<Hunk> {
    let total = edits.len().min(lines.len());
    let ranges = collect_edit_ranges(edits.get(..total).unwrap_or_default(), context_lines);
    let mut hunks = Vec::with_capacity(ranges.len());
    for (start, end) in ranges {
        let slice = lines.get(start..end).unwrap_or_default();
        hunks.push(hunk_from_slice(lines, start, slice));
    }
    hunks
}

fn hunk_from_slice(all_lines: &[DiffLine], start: usize, slice: &[DiffLine]) -> Hunk {
    let mut old_count = 0;
    let mut new_count = 0;
    let mut first_old: Option<usize> = None;
    let mut first_new: Option<usize> = None;

    for line in slice {
        match line.op {
            EditOp::Equal => {
                old_count += 1;
                new_count += 1;
                if first_old.is_none() {
                    first_old = line.old_line;
                }
                if first_new.is_none() {
                    first_new = line.new_line;
                }
            }
            EditOp::Delete => {
                old_count += 1;
                if first_old.is_none() {
                    first_old = line.old_line;
                }
            }
            EditOp::Insert => {
                new_count += 1;
                if first_new.is_none() {
                    first_new = line.new_line;
                }
            }
        }
    }

    let old_start = first_old.unwrap_or_else(|| preceding_old_line(all_lines, start));
    let new_start = first_new.unwrap_or_else(|| preceding_new_line(all_lines, start));

    Hunk {
        old_start,
        old_count,
        new_start,
        new_count,
        lines: slice.to_vec(),
    }
}

fn preceding_old_line(lines: &[DiffLine], before: usize) -> usize {
    lines
        .get(..before)
        .unwrap_or_default()
        .iter()
        .rev()
        .find_map(|l| l.old_line)
        .unwrap_or(0)
}

fn preceding_new_line(lines: &[DiffLine], before: usize) -> usize {
    lines
        .get(..before)
        .unwrap_or_default()
        .iter()
        .rev()
        .find_map(|l| l.new_line)
        .unwrap_or(0)
}

/// Pairs `lines` into side-by-side [`SplitRow`]s.
///
/// Unchanged lines appear on both sides, using [`DiffLine::old_text`] on the
/// left side when whitespace normalization matched differing raw lines.
/// Adjacent delete and insert runs are paired 1-to-1 in order, with surplus
/// lines on either side paired against `None`.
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
        let row_count = dels.len().max(ins.len());

        for offset in 0..row_count {
            rows.push(SplitRow {
                left: dels.get(offset).cloned(),
                right: ins.get(offset).cloned(),
            });
        }
    }

    rows
}

/// Formats `hunks` as a standard unified diff string.
///
/// Emits `\ No newline at end of file` after any line with
/// [`DiffLine::missing_newline`] set.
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
            let prefix = match line.op {
                EditOp::Equal => ' ',
                EditOp::Delete => '-',
                EditOp::Insert => '+',
            };
            let _ = writeln!(out, "{prefix}{}", line.text);
            if line.missing_newline {
                let _ = writeln!(out, "\\ No newline at end of file");
            }
        }
    }

    out
}
