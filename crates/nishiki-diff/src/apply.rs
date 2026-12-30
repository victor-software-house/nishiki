//! Patch application, selective hunk accept/reject, and hunk reversal.

#[cfg(not(feature = "std"))]
use alloc::{borrow::ToOwned, string::String, vec::Vec};
use core::iter;

use thiserror::Error;

use crate::{
    hunk::{DiffLine, EditOp, Hunk},
    intern::{TrailingNewline, split_lines},
};

/// Error returned when applying one or more [`Hunk`]s fails.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum PatchApplyError {
    /// A hunk's old-side line range falls outside the target text or overlaps
    /// a preceding hunk.
    #[error("hunk {hunk} out of range: -{old_start},{old_count} against {line_count} input lines")]
    HunkOutOfRange {
        /// 0-based index of the offending hunk.
        hunk: usize,
        /// 1-based start line declared by the hunk.
        old_start: usize,
        /// Number of old-side lines declared by the hunk.
        old_count: usize,
        /// Total number of lines in the target input.
        line_count: usize,
    },
    /// A context or deleted line in a hunk did not match the target text.
    #[error("line mismatch in hunk {hunk} at 1-based line {expected_line}")]
    LineMismatch {
        /// 0-based index of the offending hunk.
        hunk: usize,
        /// 1-based line number in the target input that failed to match.
        expected_line: usize,
    },
    /// A selected or rejected hunk index is out of bounds for the hunk slice.
    #[error("invalid hunk index {index} for slice of {count} hunks")]
    InvalidHunkIndex {
        /// Out-of-bounds hunk index supplied by the caller.
        index: usize,
        /// Total number of hunks available.
        count: usize,
    },
}

/// Applies all `hunks` to `old` and returns the patched text.
///
/// Preserves trailing-newline semantics, including `\ No newline at end of
/// file` additions and removals encoded via [`DiffLine::old_missing_newline`]
/// and [`DiffLine::new_missing_newline`].
///
/// # Errors
///
/// Returns [`PatchApplyError::HunkOutOfRange`] when a hunk falls outside `old`
/// or overlaps an earlier hunk, or [`PatchApplyError::LineMismatch`] when a
/// context or deleted line does not match `old`.
pub fn apply_hunks(old: &str, hunks: &[Hunk]) -> Result<String, PatchApplyError> {
    apply_filtered_hunks(old, hunks, None)
}

/// Applies only the hunks whose 0-based indices appear in `selected`.
///
/// Duplicate or unsorted indices in `selected` are deduplicated and applied in
/// original hunk order.
/// Unselected hunks leave their corresponding lines in `old` unchanged.
///
/// # Errors
///
/// Returns [`PatchApplyError::InvalidHunkIndex`] if any index in `selected` is
/// greater than or equal to `hunks.len()`.
/// Also returns [`PatchApplyError::HunkOutOfRange`] or
/// [`PatchApplyError::LineMismatch`] if a selected hunk fails to apply.
pub fn apply_selected_hunks(
    old: &str,
    hunks: &[Hunk],
    selected: &[usize],
) -> Result<String, PatchApplyError> {
    let mut keep: Vec<bool> = iter::repeat_n(false, hunks.len()).collect();
    for &index in selected {
        if let Some(slot) = keep.get_mut(index) {
            *slot = true;
        } else {
            return Err(PatchApplyError::InvalidHunkIndex {
                index,
                count: hunks.len(),
            });
        }
    }
    apply_filtered_hunks(old, hunks, Some(&keep))
}

/// Applies every hunk in `hunks` except those whose 0-based indices appear in
/// `rejected`.
///
/// Duplicate or unsorted indices in `rejected` are deduplicated cleanly.
///
/// # Errors
///
/// Returns [`PatchApplyError::InvalidHunkIndex`] if any index in `rejected` is
/// greater than or equal to `hunks.len()`.
/// Also returns [`PatchApplyError::HunkOutOfRange`] or
/// [`PatchApplyError::LineMismatch`] if a kept hunk fails to apply.
pub fn reject_hunks(
    old: &str,
    hunks: &[Hunk],
    rejected: &[usize],
) -> Result<String, PatchApplyError> {
    let mut keep: Vec<bool> = iter::repeat_n(true, hunks.len()).collect();
    for &index in rejected {
        if let Some(slot) = keep.get_mut(index) {
            *slot = false;
        } else {
            return Err(PatchApplyError::InvalidHunkIndex {
                index,
                count: hunks.len(),
            });
        }
    }
    apply_filtered_hunks(old, hunks, Some(&keep))
}

/// Reverses every hunk so applying the returned hunks to the new text
/// reconstructs the old text.
///
/// Swaps `old_start`/`old_count` with `new_start`/`new_count`, flips
/// [`EditOp::Insert`] and [`EditOp::Delete`], swaps `old_line` and `new_line`,
/// swaps [`DiffLine::old_missing_newline`] and
/// [`DiffLine::new_missing_newline`], and normalizes contiguous change runs so
/// deletions precede insertions.
#[must_use]
pub fn reverse_hunks(hunks: &[Hunk]) -> Vec<Hunk> {
    hunks.iter().map(reverse_single_hunk).collect()
}

fn reverse_single_hunk(hunk: &Hunk) -> Hunk {
    let Hunk {
        old_start,
        old_count,
        new_start,
        new_count,
        lines,
    } = hunk;
    let mut reversed_lines: Vec<DiffLine> = lines.iter().map(reverse_diff_line).collect();
    normalize_hunk_lines(&mut reversed_lines);
    Hunk {
        old_start: *new_start,
        old_count: *new_count,
        new_start: *old_start,
        new_count: *old_count,
        lines: reversed_lines,
    }
}

fn reverse_diff_line(line: &DiffLine) -> DiffLine {
    let DiffLine {
        op,
        old_line,
        new_line,
        text,
        old_text,
        old_missing_newline,
        new_missing_newline,
        highlights,
    } = line;
    let reversed_op = match op {
        EditOp::Equal => EditOp::Equal,
        EditOp::Delete => EditOp::Insert,
        EditOp::Insert => EditOp::Delete,
    };
    let (new_text, new_old_text) = match (op, old_text) {
        (EditOp::Equal, Some(orig)) => (orig.clone(), Some(text.clone())),
        (EditOp::Equal, None) | (EditOp::Delete | EditOp::Insert, _) => (text.clone(), None),
    };
    DiffLine {
        op: reversed_op,
        old_line: *new_line,
        new_line: *old_line,
        text: new_text,
        old_text: new_old_text,
        old_missing_newline: *new_missing_newline,
        new_missing_newline: *old_missing_newline,
        highlights: highlights.clone(),
    }
}

/// Orders each contiguous non-`Equal` run so `Delete` lines precede `Insert`
/// lines while preserving relative order within each operation.
fn normalize_hunk_lines(lines: &mut [DiffLine]) {
    let mut start = 0;
    while start < lines.len() {
        if lines.get(start).is_some_and(|l| l.op == EditOp::Equal) {
            start += 1;
            continue;
        }
        let mut end = start;
        while lines.get(end).is_some_and(|l| l.op != EditOp::Equal) {
            end += 1;
        }
        if let Some(run) = lines.get_mut(start..end) {
            run.sort_by_key(|line| match line.op {
                EditOp::Delete => 0_u8,
                EditOp::Insert => 1,
                EditOp::Equal => 2,
            });
        }
        start = end;
    }
}

fn apply_filtered_hunks(
    old: &str,
    hunks: &[Hunk],
    keep: Option<&[bool]>,
) -> Result<String, PatchApplyError> {
    let any_selected = keep.map_or(!hunks.is_empty(), |flags| flags.iter().any(|&flag| flag));
    if !any_selected {
        return Ok(old.to_owned());
    }

    let old_lines = split_lines(old);
    let old_eof = TrailingNewline::from_text(old);
    let total_old = old_lines.len();

    let mut out_lines: Vec<(&str, bool)> = Vec::with_capacity(total_old);
    let mut cursor: usize = 0;

    for (hunk_idx, hunk) in hunks.iter().enumerate() {
        if let Some(flags) = keep
            && !flags.get(hunk_idx).copied().unwrap_or(false)
        {
            continue;
        }

        let start_idx = resolve_hunk_start(hunk_idx, hunk, cursor, total_old)?;

        // Copy unchanged lines before this hunk.
        copy_old_range(&old_lines, cursor, start_idx, old_eof, &mut out_lines);
        cursor = start_idx;

        let mut consumed_old: usize = 0;
        for line in &hunk.lines {
            match line.op {
                EditOp::Equal => {
                    verify_old_line(&old_lines, cursor, hunk_idx, hunk, line, old_eof)?;
                    cursor += 1;
                    consumed_old += 1;
                    out_lines.push((line.text.as_str(), line.new_missing_newline));
                }
                EditOp::Delete => {
                    verify_old_line(&old_lines, cursor, hunk_idx, hunk, line, old_eof)?;
                    cursor += 1;
                    consumed_old += 1;
                }
                EditOp::Insert => {
                    out_lines.push((line.text.as_str(), line.new_missing_newline));
                }
            }
        }

        if consumed_old != hunk.old_count {
            return Err(hunk_out_of_range(
                hunk_idx,
                hunk.old_start,
                hunk.old_count,
                total_old,
            ));
        }
    }

    copy_old_range(&old_lines, cursor, total_old, old_eof, &mut out_lines);

    Ok(join_output_lines(&out_lines))
}

const fn hunk_out_of_range(
    hunk: usize,
    old_start: usize,
    old_count: usize,
    line_count: usize,
) -> PatchApplyError {
    PatchApplyError::HunkOutOfRange {
        hunk,
        old_start,
        old_count,
        line_count,
    }
}

fn resolve_hunk_start(
    hunk_idx: usize,
    hunk: &Hunk,
    cursor: usize,
    total_old: usize,
) -> Result<usize, PatchApplyError> {
    let out_of_range = || hunk_out_of_range(hunk_idx, hunk.old_start, hunk.old_count, total_old);

    let start_idx = if hunk.old_count == 0 {
        hunk.old_start
    } else {
        hunk.old_start.checked_sub(1).ok_or_else(out_of_range)?
    };

    let end_idx = start_idx
        .checked_add(hunk.old_count)
        .ok_or_else(out_of_range)?;
    if start_idx < cursor || end_idx > total_old {
        return Err(out_of_range());
    }

    Ok(start_idx)
}

fn verify_old_line(
    old_lines: &[&str],
    cursor: usize,
    hunk_idx: usize,
    hunk: &Hunk,
    line: &DiffLine,
    old_eof: TrailingNewline,
) -> Result<(), PatchApplyError> {
    let expected = if line.op == EditOp::Equal {
        line.old_text.as_deref().unwrap_or(line.text.as_str())
    } else {
        line.text.as_str()
    };
    let actual_missing_newline =
        old_eof == TrailingNewline::Missing && cursor.saturating_add(1) == old_lines.len();
    match old_lines.get(cursor) {
        None => Err(hunk_out_of_range(
            hunk_idx,
            hunk.old_start,
            hunk.old_count,
            old_lines.len(),
        )),
        Some(&actual)
            if actual != expected || line.old_missing_newline != actual_missing_newline =>
        {
            Err(PatchApplyError::LineMismatch {
                hunk: hunk_idx,
                expected_line: cursor.saturating_add(1),
            })
        }
        Some(_) => Ok(()),
    }
}

fn copy_old_range<'a>(
    old_lines: &[&'a str],
    start: usize,
    end: usize,
    old_eof: TrailingNewline,
    out: &mut Vec<(&'a str, bool)>,
) {
    let old_missing_eof = !old_eof.is_present();
    let last_idx = old_lines.len().saturating_sub(1);
    for (offset, &line) in old_lines
        .get(start..end)
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        let idx = start.saturating_add(offset);
        let missing = old_missing_eof && idx == last_idx;
        out.push((line, missing));
    }
}

fn join_output_lines(lines: &[(&str, bool)]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let cap: usize = lines
        .iter()
        .map(|(text, _)| text.len().saturating_add(1))
        .sum();
    let mut out = String::with_capacity(cap);
    let last_idx = lines.len().saturating_sub(1);
    for (idx, &(text, missing_newline)) in lines.iter().enumerate() {
        out.push_str(text);
        if !(idx == last_idx && missing_newline) {
            out.push('\n');
        }
    }
    out
}
