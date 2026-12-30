//! Three-way change alignment, overlap clustering, and `ZDiff3` minimization.

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

use crate::{
    hunk::EditOp,
    intern::TrailingNewline,
    merge3::{ConflictStyle, MergeRegion},
};

#[derive(Clone, Copy, Debug)]
pub(super) struct MergeEof {
    pub(super) base: TrailingNewline,
    pub(super) ours: TrailingNewline,
    pub(super) theirs: TrailingNewline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Change {
    base_start: usize,
    base_end: usize,
    side_start: usize,
    side_end: usize,
}

impl Change {
    #[inline]
    const fn overlaps(self, other: Self) -> bool {
        self.base_start <= other.base_end && other.base_start <= self.base_end
    }
}

/// Converts a normalized edit script into contiguous base-anchored [`Change`]
/// spans.
pub(super) fn extract_changes(edits: &[EditOp]) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut base_idx: usize = 0;
    let mut side_idx: usize = 0;
    let mut pos: usize = 0;

    while let Some(&op) = edits.get(pos) {
        if op == EditOp::Equal {
            base_idx += 1;
            side_idx += 1;
            pos += 1;
            continue;
        }

        let base_start = base_idx;
        let side_start = side_idx;
        while let Some(&run_op) = edits.get(pos) {
            match run_op {
                EditOp::Equal => break,
                EditOp::Delete => {
                    base_idx += 1;
                    pos += 1;
                }
                EditOp::Insert => {
                    side_idx += 1;
                    pos += 1;
                }
            }
        }

        changes.push(Change {
            base_start,
            base_end: base_idx,
            side_start,
            side_end: side_idx,
        });
    }

    changes
}

enum NextStep {
    Done,
    TakeOurs(Change),
    TakeTheirs(Change),
    Overlap,
}

fn classify_next(ca: Option<Change>, cb: Option<Change>) -> NextStep {
    match (ca, cb) {
        (None, None) => NextStep::Done,
        (Some(a), None) => NextStep::TakeOurs(a),
        (Some(a), Some(b)) if a.overlaps(b) => NextStep::Overlap,
        (Some(a), Some(b)) if a.base_end < b.base_start => NextStep::TakeOurs(a),
        (None | Some(_), Some(b)) => NextStep::TakeTheirs(b),
    }
}

/// Aligns `changes_a` (`ours`) and `changes_b` (`theirs`) against `base_lines`
/// into coalesced [`MergeRegion`]s.
pub(super) fn align_three_way<'a>(
    base_lines: &[&'a str],
    ours_lines: &[&'a str],
    theirs_lines: &[&'a str],
    changes_a: &[Change],
    changes_b: &[Change],
    eof: MergeEof,
    style: ConflictStyle,
) -> Vec<MergeRegion<'a>> {
    let mut regions: Vec<MergeRegion<'a>> = Vec::new();
    let mut base_pos: usize = 0;
    let mut ia: usize = 0;
    let mut ib: usize = 0;

    loop {
        match classify_next(changes_a.get(ia).copied(), changes_b.get(ib).copied()) {
            NextStep::Done => {
                push_clean(&mut regions, base_lines.get(base_pos..).unwrap_or_default());
                break;
            }
            NextStep::TakeOurs(a) => {
                push_clean(
                    &mut regions,
                    base_lines.get(base_pos..a.base_start).unwrap_or_default(),
                );
                push_clean(
                    &mut regions,
                    ours_lines.get(a.side_start..a.side_end).unwrap_or_default(),
                );
                base_pos = a.base_end;
                ia += 1;
            }
            NextStep::TakeTheirs(b) => {
                push_clean(
                    &mut regions,
                    base_lines.get(base_pos..b.base_start).unwrap_or_default(),
                );
                push_clean(
                    &mut regions,
                    theirs_lines
                        .get(b.side_start..b.side_end)
                        .unwrap_or_default(),
                );
                base_pos = b.base_end;
                ib += 1;
            }
            NextStep::Overlap => {
                let cluster = expand_overlap_cluster(changes_a, changes_b, ia, ib);
                push_clean(
                    &mut regions,
                    base_lines
                        .get(base_pos..cluster.base_start)
                        .unwrap_or_default(),
                );
                let base_slice = base_lines
                    .get(cluster.base_start..cluster.base_end)
                    .unwrap_or_default();
                let ours_slice = slice_for_cluster(
                    ours_lines,
                    changes_a.get(ia..cluster.ours_end).unwrap_or_default(),
                    cluster.base_start,
                    cluster.base_end,
                );
                let theirs_slice = slice_for_cluster(
                    theirs_lines,
                    changes_b.get(ib..cluster.theirs_end).unwrap_or_default(),
                    cluster.base_start,
                    cluster.base_end,
                );
                let cluster_eof = (cluster.base_end == base_lines.len()).then_some(eof);
                resolve_cluster(
                    &mut regions,
                    base_slice,
                    ours_slice,
                    theirs_slice,
                    cluster_eof,
                    style,
                );
                base_pos = cluster.base_end;
                ia = cluster.ours_end;
                ib = cluster.theirs_end;
            }
        }
    }

    regions
}

#[derive(Clone, Copy, Debug)]
struct OverlapCluster {
    base_start: usize,
    base_end: usize,
    ours_end: usize,
    theirs_end: usize,
}

fn expand_overlap_cluster(
    changes_a: &[Change],
    changes_b: &[Change],
    ours_idx: usize,
    theirs_idx: usize,
) -> OverlapCluster {
    let first_a = changes_a.get(ours_idx).copied();
    let first_b = changes_b.get(theirs_idx).copied();
    let (Some(a), Some(b)) = (first_a, first_b) else {
        return OverlapCluster {
            base_start: 0,
            base_end: 0,
            ours_end: ours_idx,
            theirs_end: theirs_idx,
        };
    };

    let base_start = a.base_start.min(b.base_start);
    let mut base_end = a.base_end.max(b.base_end);
    let mut ours_end = ours_idx.saturating_add(1);
    let mut theirs_end = theirs_idx.saturating_add(1);

    loop {
        let mut grew = false;
        if let Some(&next_a) = changes_a.get(ours_end)
            && next_a.base_start <= base_end
        {
            base_end = base_end.max(next_a.base_end);
            ours_end += 1;
            grew = true;
        }
        if let Some(&next_b) = changes_b.get(theirs_end)
            && next_b.base_start <= base_end
        {
            base_end = base_end.max(next_b.base_end);
            theirs_end += 1;
            grew = true;
        }
        if !grew {
            break;
        }
    }

    OverlapCluster {
        base_start,
        base_end,
        ours_end,
        theirs_end,
    }
}

fn slice_for_cluster<'a, 'b>(
    side_lines: &'b [&'a str],
    cluster_changes: &[Change],
    cluster_base_start: usize,
    cluster_base_end: usize,
) -> &'b [&'a str] {
    let (Some(first), Some(last)) = (cluster_changes.first(), cluster_changes.last()) else {
        return &[];
    };
    let lead = first.base_start.saturating_sub(cluster_base_start);
    let trail = cluster_base_end.saturating_sub(last.base_end);
    let start = first.side_start.saturating_sub(lead);
    let end = last.side_end.saturating_add(trail);
    side_lines.get(start..end).unwrap_or_default()
}

fn resolve_cluster<'a>(
    regions: &mut Vec<MergeRegion<'a>>,
    base_slice: &[&'a str],
    ours_slice: &[&'a str],
    theirs_slice: &[&'a str],
    eof: Option<MergeEof>,
    style: ConflictStyle,
) {
    let ours_eq_theirs = ours_slice == theirs_slice && eof.is_none_or(|e| e.ours == e.theirs);
    let theirs_eq_base = theirs_slice == base_slice && eof.is_none_or(|e| e.theirs == e.base);
    let ours_eq_base = ours_slice == base_slice && eof.is_none_or(|e| e.ours == e.base);

    match (ours_eq_theirs || theirs_eq_base, ours_eq_base) {
        (true, _) => push_clean(regions, ours_slice),
        (false, true) => push_clean(regions, theirs_slice),
        (false, false) => match style {
            ConflictStyle::Merge | ConflictStyle::Diff3 => {
                regions.push(MergeRegion::Conflict {
                    base: base_slice.to_vec(),
                    ours: ours_slice.to_vec(),
                    theirs: theirs_slice.to_vec(),
                });
            }
            ConflictStyle::ZDiff3 => {
                emit_zdiff3_conflict(regions, base_slice, ours_slice, theirs_slice, eof);
            }
        },
    }
}

fn emit_zdiff3_conflict<'a>(
    regions: &mut Vec<MergeRegion<'a>>,
    base_slice: &[&'a str],
    ours_slice: &[&'a str],
    theirs_slice: &[&'a str],
    eof: Option<MergeEof>,
) {
    let eof_differs = eof.is_some_and(|e| e.ours != e.theirs);
    let shared_len = ours_slice.len().min(theirs_slice.len());
    let unterminated_in_shared = eof.is_some_and(|e| {
        e.ours != e.theirs
            && if e.ours.is_present() {
                theirs_slice.len() == shared_len
            } else {
                ours_slice.len() == shared_len
            }
    });
    let max_prefix = if unterminated_in_shared { shared_len.saturating_sub(1) } else { shared_len };
    let common_prefix = ours_slice
        .get(..max_prefix)
        .unwrap_or_default()
        .iter()
        .zip(theirs_slice.get(..max_prefix).unwrap_or_default().iter())
        .take_while(|(a, b)| a == b)
        .count();

    let ours_after_prefix = ours_slice.get(common_prefix..).unwrap_or_default();
    let theirs_after_prefix = theirs_slice.get(common_prefix..).unwrap_or_default();

    let common_suffix = if eof_differs {
        0
    } else {
        ours_after_prefix
            .iter()
            .rev()
            .zip(theirs_after_prefix.iter().rev())
            .take_while(|(a, b)| a == b)
            .count()
    };

    let prefix_lines = ours_slice.get(..common_prefix).unwrap_or_default();
    let suffix_start = ours_after_prefix.len().saturating_sub(common_suffix);
    let suffix_lines = ours_after_prefix.get(suffix_start..).unwrap_or_default();

    let ours_mid = ours_after_prefix.get(..suffix_start).unwrap_or_default();
    let theirs_mid = theirs_after_prefix
        .get(..theirs_after_prefix.len().saturating_sub(common_suffix))
        .unwrap_or_default();

    // Trim matching prefix and suffix lines from `base_slice` only when `base`
    // also shares those exact boundary lines.
    let base_prefix = base_slice
        .iter()
        .zip(prefix_lines.iter())
        .take_while(|(b, p)| b == p)
        .count();
    let base_after_prefix = base_slice.get(base_prefix..).unwrap_or_default();
    let base_suffix = base_after_prefix
        .iter()
        .rev()
        .zip(suffix_lines.iter().rev())
        .take_while(|(b, s)| b == s)
        .count();
    let base_mid = base_after_prefix
        .get(..base_after_prefix.len().saturating_sub(base_suffix))
        .unwrap_or_default();

    push_clean(regions, prefix_lines);
    regions.push(MergeRegion::Conflict {
        base: base_mid.to_vec(),
        ours: ours_mid.to_vec(),
        theirs: theirs_mid.to_vec(),
    });
    push_clean(regions, suffix_lines);
}

fn push_clean<'a>(regions: &mut Vec<MergeRegion<'a>>, lines: &[&'a str]) {
    if lines.is_empty() {
        return;
    }
    if let Some(MergeRegion::Clean(existing)) = regions.last_mut() {
        existing.extend_from_slice(lines);
    } else {
        regions.push(MergeRegion::Clean(lines.to_vec()));
    }
}
