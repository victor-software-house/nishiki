//! Histogram and Patience line-diff algorithms with Myers fallback.

use std::collections::HashMap;

use crate::{
    hunk::EditOp,
    myers::{common_prefix_len, common_suffix_len, diff_myers, push_repeated},
};

const MAX_HISTOGRAM_CHAIN: usize = 64;
const MAX_HISTOGRAM_SPLITS: usize = 128;

/// Computes an edit script using Histogram diff, falling back to Myers when no
/// low-frequency common anchor exists or the split budget is exhausted.
pub(crate) fn diff_histogram(
    old_ids: &[u32],
    new_ids: &[u32],
    max_edit_distance: usize,
    out: &mut Vec<EditOp>,
) {
    let mut splits_left = MAX_HISTOGRAM_SPLITS;
    diff_histogram_bounded(old_ids, new_ids, max_edit_distance, &mut splits_left, out);
}

fn diff_histogram_bounded(
    mut old_ids: &[u32],
    mut new_ids: &[u32],
    max_edit_distance: usize,
    splits_left: &mut usize,
    out: &mut Vec<EditOp>,
) {
    let mut pending_suffix: usize = 0;

    loop {
        let prefix = common_prefix_len(old_ids, new_ids);
        let old_rem = old_ids.get(prefix..).unwrap_or_default();
        let new_rem = new_ids.get(prefix..).unwrap_or_default();
        let suffix = common_suffix_len(old_rem, new_rem);

        let old_mid = old_rem
            .get(..old_rem.len().saturating_sub(suffix))
            .unwrap_or_default();
        let new_mid = new_rem
            .get(..new_rem.len().saturating_sub(suffix))
            .unwrap_or_default();

        push_repeated(out, EditOp::Equal, prefix);

        match (old_mid.is_empty(), new_mid.is_empty()) {
            (true, _) => {
                push_repeated(out, EditOp::Insert, new_mid.len());
                pending_suffix = pending_suffix.saturating_add(suffix);
                break;
            }
            (false, true) => {
                push_repeated(out, EditOp::Delete, old_mid.len());
                pending_suffix = pending_suffix.saturating_add(suffix);
                break;
            }
            (false, false) => {
                if *splits_left == 0 {
                    diff_patience(old_mid, new_mid, max_edit_distance, out);
                    pending_suffix = pending_suffix.saturating_add(suffix);
                    break;
                }
                match find_histogram_lcs(old_mid, new_mid) {
                    HistogramSearch::Found(region) => {
                        *splits_left = splits_left.saturating_sub(1);
                        let old_left = old_mid.get(..region.old_start).unwrap_or_default();
                        let new_left = new_mid.get(..region.new_start).unwrap_or_default();
                        let old_right = old_mid.get(region.old_end..).unwrap_or_default();
                        let new_right = new_mid.get(region.new_end..).unwrap_or_default();

                        diff_histogram_bounded(
                            old_left,
                            new_left,
                            max_edit_distance,
                            splits_left,
                            out,
                        );
                        push_repeated(
                            out,
                            EditOp::Equal,
                            region.old_end.saturating_sub(region.old_start),
                        );
                        pending_suffix = pending_suffix.saturating_add(suffix);
                        old_ids = old_right;
                        new_ids = new_right;
                    }
                    HistogramSearch::TooFrequent => {
                        diff_myers(old_mid, new_mid, max_edit_distance, out);
                        pending_suffix = pending_suffix.saturating_add(suffix);
                        break;
                    }
                    HistogramSearch::NoCommonLines => {
                        push_repeated(out, EditOp::Delete, old_mid.len());
                        push_repeated(out, EditOp::Insert, new_mid.len());
                        pending_suffix = pending_suffix.saturating_add(suffix);
                        break;
                    }
                }
            }
        }
    }

    push_repeated(out, EditOp::Equal, pending_suffix);
}

#[derive(Clone, Copy, Debug)]
enum HistogramSearch {
    Found(LcsRegion),
    TooFrequent,
    NoCommonLines,
}

#[derive(Clone, Copy, Debug)]
struct LcsRegion {
    old_start: usize,
    old_end: usize,
    new_start: usize,
    new_end: usize,
    min_count: usize,
}

impl LcsRegion {
    #[inline]
    const fn len(self) -> usize {
        self.old_end.saturating_sub(self.old_start)
    }

    #[inline]
    const fn is_better_than(self, other: Self) -> bool {
        self.min_count < other.min_count
            || (self.min_count == other.min_count && self.len() > other.len())
    }
}

struct OccurrenceTable {
    heads: HashMap<u32, (usize, usize)>,
    next: Vec<Option<usize>>,
}

impl OccurrenceTable {
    fn build(ids: &[u32]) -> Self {
        let mut heads: HashMap<u32, (usize, usize)> = HashMap::with_capacity(ids.len());
        let mut next = vec![None; ids.len()];

        for (idx, &id) in ids.iter().enumerate().rev() {
            if let Some((head, count)) = heads.get_mut(&id) {
                if let Some(slot) = next.get_mut(idx) {
                    *slot = Some(*head);
                }
                *head = idx;
                *count = count.saturating_add(1);
            } else {
                heads.insert(id, (idx, 1));
            }
        }

        Self { heads, next }
    }

    #[inline]
    fn lookup(&self, id: u32) -> Option<(usize, usize)> {
        self.heads.get(&id).copied()
    }

    #[inline]
    fn count(&self, id: u32) -> usize {
        self.heads.get(&id).map_or(usize::MAX, |&(_, c)| c)
    }
}

fn find_histogram_lcs(old_ids: &[u32], new_ids: &[u32]) -> HistogramSearch {
    let table = OccurrenceTable::build(old_ids);
    let mut best: Option<LcsRegion> = None;
    let mut has_common_line = false;
    let mut b_pos = 0;

    while b_pos < new_ids.len() {
        let mut next_b = b_pos.saturating_add(1);
        let Some(&line_id) = new_ids.get(b_pos) else {
            break;
        };
        let Some((mut a_cursor, count)) = table.lookup(line_id) else {
            b_pos = next_b;
            continue;
        };
        has_common_line = true;
        let limit = best.map_or(MAX_HISTOGRAM_CHAIN, |r| {
            r.min_count.min(MAX_HISTOGRAM_CHAIN)
        });
        if count > limit {
            b_pos = next_b;
            continue;
        }

        let mut steps = 0;
        while steps < MAX_HISTOGRAM_CHAIN {
            let candidate = extend_match(old_ids, new_ids, &table, a_cursor, b_pos, count);
            if candidate.new_end > next_b {
                next_b = candidate.new_end;
            }
            if best.is_none_or(|current| candidate.is_better_than(current)) {
                best = Some(candidate);
            }
            let Some(next_a) = table.next.get(a_cursor).copied().flatten() else {
                break;
            };
            a_cursor = next_a;
            steps += 1;
        }

        b_pos = next_b;
    }

    match (best, has_common_line) {
        (Some(region), _) => HistogramSearch::Found(region),
        (None, true) => HistogramSearch::TooFrequent,
        (None, false) => HistogramSearch::NoCommonLines,
    }
}

fn extend_match(
    old_ids: &[u32],
    new_ids: &[u32],
    table: &OccurrenceTable,
    a_anchor: usize,
    b_anchor: usize,
    anchor_count: usize,
) -> LcsRegion {
    let mut a_start = a_anchor;
    let mut b_start = b_anchor;
    let mut min_count = anchor_count;

    while a_start > 0 && b_start > 0 {
        let prev_a = a_start - 1;
        let prev_b = b_start - 1;
        let Some(&a_id) = old_ids.get(prev_a) else {
            break;
        };
        if new_ids.get(prev_b) != Some(&a_id) {
            break;
        }
        a_start = prev_a;
        b_start = prev_b;
        min_count = min_count.min(table.count(a_id));
    }

    let mut a_end = a_anchor.saturating_add(1);
    let mut b_end = b_anchor.saturating_add(1);
    while a_end < old_ids.len() && b_end < new_ids.len() {
        let Some(&a_id) = old_ids.get(a_end) else {
            break;
        };
        if new_ids.get(b_end) != Some(&a_id) {
            break;
        }
        a_end += 1;
        b_end += 1;
        min_count = min_count.min(table.count(a_id));
    }

    LcsRegion {
        old_start: a_start,
        old_end: a_end,
        new_start: b_start,
        new_end: b_end,
        min_count,
    }
}

/// Computes an edit script using Patience diff (unique line anchors and
/// longest increasing subsequence), falling back to Myers when no unique
/// common line exists.
pub(crate) fn diff_patience(
    old_ids: &[u32],
    new_ids: &[u32],
    max_edit_distance: usize,
    out: &mut Vec<EditOp>,
) {
    let prefix = common_prefix_len(old_ids, new_ids);
    let old_rem = old_ids.get(prefix..).unwrap_or_default();
    let new_rem = new_ids.get(prefix..).unwrap_or_default();
    let suffix = common_suffix_len(old_rem, new_rem);

    let old_mid = old_rem
        .get(..old_rem.len().saturating_sub(suffix))
        .unwrap_or_default();
    let new_mid = new_rem
        .get(..new_rem.len().saturating_sub(suffix))
        .unwrap_or_default();

    push_repeated(out, EditOp::Equal, prefix);

    if old_mid.is_empty() {
        push_repeated(out, EditOp::Insert, new_mid.len());
    } else if new_mid.is_empty() {
        push_repeated(out, EditOp::Delete, old_mid.len());
    } else {
        let anchors = patience_anchors(old_mid, new_mid);
        if anchors.is_empty() {
            diff_myers(old_mid, new_mid, max_edit_distance, out);
        } else {
            let mut prev_a = 0;
            let mut prev_b = 0;
            for (a_pos, b_pos) in anchors {
                let old_gap = old_mid.get(prev_a..a_pos).unwrap_or_default();
                let new_gap = new_mid.get(prev_b..b_pos).unwrap_or_default();
                diff_patience(old_gap, new_gap, max_edit_distance, out);
                out.push(EditOp::Equal);
                prev_a = a_pos.saturating_add(1);
                prev_b = b_pos.saturating_add(1);
            }
            let old_tail = old_mid.get(prev_a..).unwrap_or_default();
            let new_tail = new_mid.get(prev_b..).unwrap_or_default();
            diff_patience(old_tail, new_tail, max_edit_distance, out);
        }
    }

    push_repeated(out, EditOp::Equal, suffix);
}

#[derive(Clone, Copy, Debug)]
enum UniquePos {
    Once(usize),
    Duplicate,
}

fn patience_anchors(old_ids: &[u32], new_ids: &[u32]) -> Vec<(usize, usize)> {
    let mut old_unique: HashMap<u32, UniquePos> = HashMap::with_capacity(old_ids.len());
    for (idx, &id) in old_ids.iter().enumerate() {
        old_unique
            .entry(id)
            .and_modify(|slot| *slot = UniquePos::Duplicate)
            .or_insert(UniquePos::Once(idx));
    }

    let mut new_unique: HashMap<u32, UniquePos> = HashMap::with_capacity(new_ids.len());
    for (idx, &id) in new_ids.iter().enumerate() {
        new_unique
            .entry(id)
            .and_modify(|slot| *slot = UniquePos::Duplicate)
            .or_insert(UniquePos::Once(idx));
    }

    let mut pairs = Vec::new();
    for (b_pos, &id) in new_ids.iter().enumerate() {
        if let Some(UniquePos::Once(a_pos)) = old_unique.get(&id).copied()
            && matches!(new_unique.get(&id), Some(UniquePos::Once(_)))
        {
            pairs.push((a_pos, b_pos));
        }
    }

    longest_increasing_subsequence(&pairs)
}

fn longest_increasing_subsequence(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    if pairs.is_empty() {
        return Vec::new();
    }

    let mut tail_indices: Vec<usize> = Vec::with_capacity(pairs.len());
    let mut predecessors: Vec<Option<usize>> = vec![None; pairs.len()];

    for (idx, &(a_pos, _)) in pairs.iter().enumerate() {
        let pos = tail_indices
            .partition_point(|&tail_idx| pairs.get(tail_idx).is_some_and(|&(ta, _)| ta < a_pos));
        if pos > 0
            && let Some(prev_idx) = tail_indices.get(pos - 1).copied()
            && let Some(slot) = predecessors.get_mut(idx)
        {
            *slot = Some(prev_idx);
        }
        if let Some(slot) = tail_indices.get_mut(pos) {
            *slot = idx;
        } else {
            tail_indices.push(idx);
        }
    }

    let mut result = Vec::with_capacity(tail_indices.len());
    let mut cursor = tail_indices.last().copied();
    while let Some(idx) = cursor {
        if let Some(&pair) = pairs.get(idx) {
            result.push(pair);
        }
        cursor = predecessors.get(idx).copied().flatten();
    }
    result.reverse();
    result
}
