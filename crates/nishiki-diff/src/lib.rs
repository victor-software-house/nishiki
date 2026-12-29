//! Line and intraline diff engine and unified patch parser for nishiki.
//!
//! `nishiki-diff` computes line diffs with Histogram, Patience, and Myers.
//! It slides hunk bounds using indent cues and marks word or char edits.
//! It also finds exact moved blocks and parses unified and `git diff` patches.
//!
//! # Quick start
//!
//! ```
//! use nishiki_diff::{DiffOptions, EditOp, diff_lines};
//!
//! let old = "fn greet() {\n    println!(\"hello\");\n}\n";
//! let new = "fn greet() {\n    println!(\"world\");\n}\n";
//! let result = diff_lines(old, new, &DiffOptions::new());
//!
//! assert_eq!(result.stats.additions, 1);
//! assert_eq!(result.stats.deletions, 1);
//! assert_eq!(result.hunks.len(), 1);
//! assert!(
//!     result
//!         .lines
//!         .iter()
//!         .any(|l| l.op == EditOp::Insert && !l.highlights.is_empty())
//! );
//! ```

#![cfg_attr(docsrs, feature(doc_cfg))]

mod histogram;
mod hunk;
mod intern;
mod intraline;
mod moves;
mod myers;
mod options;
mod patch;
mod slider;

pub use hunk::{
    ByteSpan, DiffLine, DiffResult, DiffStats, EditOp, Hunk, MovedBlock, SplitRow, build_hunks,
    build_split_rows, to_unified_string,
};
pub use options::{
    DiffAlgorithm, DiffOptions, DiffOptionsBuilder, HunkSlider, IntralineMode, MoveDetection,
    WhitespaceMode,
};
pub use patch::{FilePatch, ParsePatchError, PatchHeader, parse_unified_diff};

use crate::{
    histogram::{diff_histogram, diff_patience},
    intern::{LineInterner, TrailingNewline, split_lines},
    intraline::apply_intraline_highlights,
    moves::detect_moved_blocks,
    myers::diff_myers,
    slider::slide_edits,
};

/// Computes a full line diff between `old` and `new` according to `options`.
#[must_use]
pub fn diff_lines(old: &str, new: &str, options: &DiffOptions) -> DiffResult {
    let old_lines = split_lines(old);
    let new_lines = split_lines(new);
    let old_eof = TrailingNewline::from_text(old);
    let new_eof = TrailingNewline::from_text(new);

    let mut interner = LineInterner::with_capacity(
        options.whitespace,
        old_lines.len().saturating_add(new_lines.len()),
    );
    let old_ids = interner.intern_all(&old_lines, old_eof);
    let new_ids = interner.intern_all(&new_lines, new_eof);

    let mut edits = Vec::with_capacity(old_ids.len().saturating_add(new_ids.len()));
    match options.algorithm {
        DiffAlgorithm::Histogram => {
            diff_histogram(&old_ids, &new_ids, options.max_edit_distance, &mut edits);
        }
        DiffAlgorithm::Patience => {
            diff_patience(&old_ids, &new_ids, options.max_edit_distance, &mut edits);
        }
        DiffAlgorithm::Myers => {
            diff_myers(&old_ids, &new_ids, options.max_edit_distance, &mut edits);
        }
    }

    normalize_edit_runs(&mut edits);
    if options.slider == HunkSlider::Enabled {
        slide_edits(&mut edits, &old_ids, &new_ids, &old_lines, &new_lines);
        normalize_edit_runs(&mut edits);
    }

    let moves = detect_moved_blocks(&edits, &old_ids, &new_ids, options.move_detection);
    let (mut lines, stats) = materialize_lines(&edits, &old_lines, &new_lines, old_eof, new_eof);
    apply_intraline_highlights(
        &mut lines,
        options.intraline,
        options.max_intraline_line_bytes,
    );
    let hunks = build_hunks(&lines, options.context_lines);

    DiffResult {
        lines,
        hunks,
        stats,
        moves,
        old_trailing_newline: old_eof.is_present(),
        new_trailing_newline: new_eof.is_present(),
    }
}

/// Computes only the grouped unified [`Hunk`]s between `old` and `new`.
#[must_use]
pub fn diff_hunks(old: &str, new: &str, options: &DiffOptions) -> Vec<Hunk> {
    diff_lines(old, new, options).hunks
}

/// Orders every contiguous non-`Equal` edit run with all `Delete`s before
/// `Insert`s.
fn normalize_edit_runs(edits: &mut [EditOp]) {
    let mut start = 0;
    while start < edits.len() {
        if edits.get(start) == Some(&EditOp::Equal) {
            start += 1;
            continue;
        }
        let mut end = start;
        let mut deletes = 0;
        while let Some(&op) = edits.get(end) {
            match op {
                EditOp::Equal => break,
                EditOp::Delete => {
                    deletes += 1;
                    end += 1;
                }
                EditOp::Insert => {
                    end += 1;
                }
            }
        }
        if let Some(run) = edits.get_mut(start..end) {
            if let Some(del_slice) = run.get_mut(..deletes) {
                del_slice.fill(EditOp::Delete);
            }
            if let Some(ins_slice) = run.get_mut(deletes..) {
                ins_slice.fill(EditOp::Insert);
            }
        }
        start = end;
    }
}

fn materialize_lines(
    edits: &[EditOp],
    old_lines: &[&str],
    new_lines: &[&str],
    old_eof: TrailingNewline,
    new_eof: TrailingNewline,
) -> (Vec<DiffLine>, DiffStats) {
    let mut lines = Vec::with_capacity(edits.len());
    let mut stats = DiffStats::default();
    let mut old_idx = 0;
    let mut new_idx = 0;

    for &op in edits {
        match op {
            EditOp::Equal => {
                let text = new_lines
                    .get(new_idx)
                    .or_else(|| old_lines.get(old_idx))
                    .copied()
                    .unwrap_or_default();
                let old_text = old_lines
                    .get(old_idx)
                    .copied()
                    .filter(|old| *old != text)
                    .map(str::to_owned);
                old_idx += 1;
                new_idx += 1;
                stats.unchanged += 1;
                let missing_newline = !old_eof.is_present()
                    && old_idx == old_lines.len()
                    && !new_eof.is_present()
                    && new_idx == new_lines.len();
                lines.push(DiffLine {
                    op,
                    old_line: Some(old_idx),
                    new_line: Some(new_idx),
                    text: text.to_owned(),
                    old_text,
                    missing_newline,
                    highlights: Vec::new(),
                });
            }
            EditOp::Delete => {
                let text = old_lines.get(old_idx).copied().unwrap_or_default();
                old_idx += 1;
                stats.deletions += 1;
                let missing_newline = !old_eof.is_present() && old_idx == old_lines.len();
                lines.push(DiffLine {
                    op,
                    old_line: Some(old_idx),
                    new_line: None,
                    text: text.to_owned(),
                    old_text: None,
                    missing_newline,
                    highlights: Vec::new(),
                });
            }
            EditOp::Insert => {
                let text = new_lines.get(new_idx).copied().unwrap_or_default();
                new_idx += 1;
                stats.additions += 1;
                let missing_newline = !new_eof.is_present() && new_idx == new_lines.len();
                lines.push(DiffLine {
                    op,
                    old_line: None,
                    new_line: Some(new_idx),
                    text: text.to_owned(),
                    old_text: None,
                    missing_newline,
                    highlights: Vec::new(),
                });
            }
        }
    }

    (lines, stats)
}
