//! Line and intraline diff engine and unified patch parser for nishiki.
//!
//! `nishiki-diff` computes line differences with Histogram, Patience, Myers,
//! and Wu. It supports anchored line pinning, indent-aware hunk sliding,
//! bit-parallel intraline word or char highlights, exact moved blocks, and
//! unified/`git diff` patch parsing.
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

#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]

extern crate alloc;

mod anchored;
mod apply;
mod bitparallel;
mod histogram;
mod hunk;
mod intern;
mod intraline;
mod merge3;
mod moved;
mod moves;
mod myers;
mod options;
mod pairing;
mod patch;
mod patience;
mod slider;
mod wu;

#[cfg(not(feature = "std"))]
use alloc::{borrow::ToOwned, vec::Vec};

pub use apply::{PatchApplyError, apply_hunks, apply_selected_hunks, reject_hunks, reverse_hunks};
pub use hunk::{
    ByteSpan, DiffLine, DiffResult, DiffStats, EditOp, Hunk, HunkRange, MovedRange, SplitRow,
    build_hunks, build_split_rows, to_unified_string,
};
pub use intraline::{apply_intraline_with_tokens, compute_intraline_with_tokens};
pub use merge3::{
    ConflictStyle, MergeOptions, MergeOptionsBuilder, MergeRegion, MergeResult, merge3,
};
pub use moved::{MovedBlock, MovedBlockOptions, detect_moved_blocks};
pub use options::{
    DiffAlgorithm, DiffOptions, DiffOptionsBuilder, HunkSlider, IntralineMode, MoveDetection,
    WhitespaceMode,
};
pub use pairing::pair_block_lines;
pub use patch::{FilePatch, ParsePatchError, PatchHeader, parse_unified_diff};

use crate::{
    anchored::{diff_anchored, dispatch_algorithm},
    hunk::{build_hunk_ranges_from_edits, build_hunks_from_edits},
    intern::{LineInterner, TrailingNewline, split_lines},
    intraline::apply_intraline_highlights,
    moves::{SideLines, detect_exact_moves},
    myers::push_repeated,
    slider::slide_edits,
};

/// Computes a full line diff between `old` and `new` according to `options`.
#[must_use]
pub fn diff_lines(old: &str, new: &str, options: &DiffOptions) -> DiffResult {
    let old_lines = split_lines(old);
    let new_lines = split_lines(new);
    let old_eof = TrailingNewline::from_text(old);
    let new_eof = TrailingNewline::from_text(new);

    let (prefix, suffix) = if matches!(options.move_detection, MoveDetection::Off)
        && options.anchored_lines.is_empty()
    {
        common_line_affixes(&old_lines, &new_lines, old_eof, new_eof, options.whitespace)
    } else {
        (0, 0)
    };

    let old_mid_end = old_lines.len().saturating_sub(suffix);
    let new_mid_end = new_lines.len().saturating_sub(suffix);
    let old_mid = old_lines.get(prefix..old_mid_end).unwrap_or_default();
    let new_mid = new_lines.get(prefix..new_mid_end).unwrap_or_default();

    let mut edits = Vec::with_capacity(old_lines.len().saturating_add(new_mid.len()));
    push_repeated(&mut edits, EditOp::Equal, prefix);

    let (old_ids, new_ids) = compute_middle_edits(
        old_mid, new_mid, suffix, old_eof, new_eof, options, &mut edits,
    );

    push_repeated(&mut edits, EditOp::Equal, suffix);

    let has_changes = !old_mid.is_empty() || !new_mid.is_empty();
    if has_changes {
        finalize_edits(
            &mut edits, &old_lines, &new_lines, old_eof, new_eof, options,
        );
    }

    let moves = detect_exact_moves(
        &edits,
        SideLines {
            lines: &old_lines,
            ids: &old_ids,
        },
        SideLines {
            lines: &new_lines,
            ids: &new_ids,
        },
        prefix,
        options.move_detection,
    );
    let (mut lines, stats) = materialize_lines(
        &edits,
        &old_lines,
        &new_lines,
        old_eof,
        new_eof,
        options.whitespace,
    );
    if has_changes {
        apply_intraline_highlights(
            &edits,
            &mut lines,
            options.intraline,
            options.max_intraline_line_bytes,
        );
    }
    let has_eof_change = old_eof != new_eof && (!old_lines.is_empty() || !new_lines.is_empty());
    let hunks = if has_changes || has_eof_change {
        build_hunks_from_edits(&edits, &lines, options.context_lines)
    } else {
        Vec::new()
    };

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

/// Computes grouped [`HunkRange`]s between `old` and `new` without allocating
/// owned [`DiffLine`] strings.
#[must_use]
pub fn diff_hunk_ranges(old: &str, new: &str, options: &DiffOptions) -> Vec<HunkRange> {
    let old_lines = split_lines(old);
    let new_lines = split_lines(new);
    let old_eof = TrailingNewline::from_text(old);
    let new_eof = TrailingNewline::from_text(new);
    let Some(edits) = compute_edit_script(&old_lines, &new_lines, old_eof, new_eof, options) else {
        if old_eof != new_eof && !old_lines.is_empty() {
            let len = old_lines.len();
            let start = len.saturating_sub(1).saturating_sub(options.context_lines);
            let count = len.saturating_sub(start);
            return alloc::vec![HunkRange {
                old_start: start.saturating_add(1),
                old_count: count,
                new_start: start.saturating_add(1),
                new_count: count,
            }];
        }
        return Vec::new();
    };
    build_hunk_ranges_from_edits(
        &edits,
        old_lines.len(),
        new_lines.len(),
        old_eof,
        new_eof,
        options.context_lines,
    )
}

/// Computes a normalized, optionally slid line edit script between `old_lines`
/// and `new_lines`.
///
/// Returns `None` when both inputs are identical under `options.whitespace`.
pub(crate) fn compute_edit_script(
    old_lines: &[&str],
    new_lines: &[&str],
    old_eof: TrailingNewline,
    new_eof: TrailingNewline,
    options: &DiffOptions,
) -> Option<Vec<EditOp>> {
    let (prefix, suffix) = if options.anchored_lines.is_empty() {
        common_line_affixes(old_lines, new_lines, old_eof, new_eof, options.whitespace)
    } else {
        (0, 0)
    };

    let old_mid_end = old_lines.len().saturating_sub(suffix);
    let new_mid_end = new_lines.len().saturating_sub(suffix);
    let old_mid = old_lines.get(prefix..old_mid_end).unwrap_or_default();
    let new_mid = new_lines.get(prefix..new_mid_end).unwrap_or_default();

    if old_mid.is_empty() && new_mid.is_empty() {
        return None;
    }

    let mut edits = Vec::with_capacity(old_lines.len().saturating_add(new_mid.len()));
    push_repeated(&mut edits, EditOp::Equal, prefix);
    let _ = compute_middle_edits(
        old_mid, new_mid, suffix, old_eof, new_eof, options, &mut edits,
    );
    push_repeated(&mut edits, EditOp::Equal, suffix);

    finalize_edits(&mut edits, old_lines, new_lines, old_eof, new_eof, options);
    Some(edits)
}

fn finalize_edits(
    edits: &mut [EditOp],
    old_lines: &[&str],
    new_lines: &[&str],
    old_eof: TrailingNewline,
    new_eof: TrailingNewline,
    options: &DiffOptions,
) {
    normalize_edit_runs(edits);
    if options.slider == HunkSlider::Enabled
        && slide_edits(
            edits,
            old_lines,
            new_lines,
            old_eof,
            new_eof,
            options.whitespace,
        )
    {
        normalize_edit_runs(edits);
    }
}

fn compute_middle_edits(
    old_mid: &[&str],
    new_mid: &[&str],
    suffix: usize,
    old_eof: TrailingNewline,
    new_eof: TrailingNewline,
    options: &DiffOptions,
    edits: &mut Vec<EditOp>,
) -> (Vec<u32>, Vec<u32>) {
    match (old_mid.is_empty(), new_mid.is_empty()) {
        (true, true) => return (Vec::new(), Vec::new()),
        (true, false) => {
            push_repeated(edits, EditOp::Insert, new_mid.len());
            return (Vec::new(), Vec::new());
        }
        (false, true) => {
            push_repeated(edits, EditOp::Delete, old_mid.len());
            return (Vec::new(), Vec::new());
        }
        (false, false) => {}
    }

    let old_mid_eof = if suffix == 0 { old_eof } else { TrailingNewline::Present };
    let new_mid_eof = if suffix == 0 { new_eof } else { TrailingNewline::Present };
    let expected_unique = old_mid.len().max(new_mid.len());
    let mut interner = LineInterner::with_capacity(options.whitespace, expected_unique);
    let old_ids = interner.intern_all(old_mid, old_mid_eof);
    let new_ids = interner.intern_all(new_mid, new_mid_eof);
    let num_tokens = interner.num_tokens();

    if options.anchored_lines.is_empty() {
        dispatch_algorithm(
            &old_ids,
            &new_ids,
            num_tokens,
            options.algorithm,
            options.max_edit_distance,
            edits,
        );
    } else {
        diff_anchored(
            &old_ids,
            &new_ids,
            &interner,
            &options.anchored_lines,
            options.algorithm,
            options.max_edit_distance,
            edits,
        );
    }
    (old_ids, new_ids)
}

/// Counts byte-identical leading and trailing lines before interning,
/// respecting EOF trailing-newline semantics in `Exact` mode.
fn common_line_affixes(
    old_lines: &[&str],
    new_lines: &[&str],
    old_eof: TrailingNewline,
    new_eof: TrailingNewline,
    whitespace: WhitespaceMode,
) -> (usize, usize) {
    let min_len = old_lines.len().min(new_lines.len());
    let exact = whitespace == WhitespaceMode::Exact;

    // In Exact mode, a missing-EOF last line cannot match a line with a
    // trailing newline.
    let max_prefix = if exact
        && (!old_eof.is_present() || !new_eof.is_present())
        && (old_eof != new_eof || old_lines.len() != new_lines.len())
    {
        min_len.saturating_sub(1)
    } else {
        min_len
    };

    let prefix = old_lines
        .get(..max_prefix)
        .unwrap_or_default()
        .iter()
        .zip(new_lines.get(..max_prefix).unwrap_or_default().iter())
        .take_while(|(a, b)| a == b)
        .count();

    if exact && old_eof != new_eof {
        return (prefix, 0);
    }

    let old_rem = old_lines.get(prefix..).unwrap_or_default();
    let new_rem = new_lines.get(prefix..).unwrap_or_default();
    let suffix = old_rem
        .iter()
        .rev()
        .zip(new_rem.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();

    (prefix, suffix)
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
    whitespace: WhitespaceMode,
) -> (Vec<DiffLine>, DiffStats) {
    let is_exact = whitespace == WhitespaceMode::Exact;
    let mut lines = Vec::with_capacity(edits.len());
    let mut stats = DiffStats::default();
    let mut old_idx = 0;
    let mut new_idx = 0;
    let old_missing_eof = !old_eof.is_present();
    let new_missing_eof = !new_eof.is_present();

    for &op in edits {
        match op {
            EditOp::Equal => {
                let text = new_lines
                    .get(new_idx)
                    .or_else(|| old_lines.get(old_idx))
                    .copied()
                    .unwrap_or_default();
                let old_text = if is_exact {
                    None
                } else {
                    old_lines
                        .get(old_idx)
                        .copied()
                        .filter(|old| *old != text)
                        .map(str::to_owned)
                };
                old_idx += 1;
                new_idx += 1;
                stats.unchanged += 1;
                let old_missing_newline = old_missing_eof && old_idx == old_lines.len();
                let new_missing_newline = new_missing_eof && new_idx == new_lines.len();
                lines.push(DiffLine {
                    op,
                    old_line: Some(old_idx),
                    new_line: Some(new_idx),
                    text: text.to_owned(),
                    old_text,
                    old_missing_newline,
                    new_missing_newline,
                    highlights: Vec::new(),
                });
            }
            EditOp::Delete => {
                let text = old_lines.get(old_idx).copied().unwrap_or_default();
                old_idx += 1;
                stats.deletions += 1;
                let old_missing_newline = old_missing_eof && old_idx == old_lines.len();
                lines.push(DiffLine {
                    op,
                    old_line: Some(old_idx),
                    new_line: None,
                    text: text.to_owned(),
                    old_text: None,
                    old_missing_newline,
                    new_missing_newline: false,
                    highlights: Vec::new(),
                });
            }
            EditOp::Insert => {
                let text = new_lines.get(new_idx).copied().unwrap_or_default();
                new_idx += 1;
                stats.additions += 1;
                let new_missing_newline = new_missing_eof && new_idx == new_lines.len();
                lines.push(DiffLine {
                    op,
                    old_line: None,
                    new_line: Some(new_idx),
                    text: text.to_owned(),
                    old_text: None,
                    old_missing_newline: false,
                    new_missing_newline,
                    highlights: Vec::new(),
                });
            }
        }
    }

    (lines, stats)
}
