//! Patience line-diff algorithm with Myers fallback.

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
use core::iter;

use crate::{
    hunk::EditOp,
    myers::{
        MyersScratch, common_prefix_len, common_suffix_len, diff_myers_with_scratch, push_repeated,
    },
};

const NONE: u32 = u32::MAX;
const DUP: u32 = u32::MAX - 1;

struct PatienceScratch {
    old_pos: Vec<u32>,
    new_pos: Vec<u32>,
    pairs: Vec<(usize, usize)>,
    tail_indices: Vec<usize>,
    predecessors: Vec<u32>,
    myers: MyersScratch,
}

impl PatienceScratch {
    fn new(num_tokens: usize) -> Self {
        Self {
            old_pos: iter::repeat_n(NONE, num_tokens).collect(),
            new_pos: iter::repeat_n(NONE, num_tokens).collect(),
            pairs: Vec::new(),
            tail_indices: Vec::new(),
            predecessors: Vec::new(),
            myers: MyersScratch::default(),
        }
    }
}

/// Computes an edit script using Patience diff (unique line anchors and
/// longest increasing subsequence), falling back to Myers when no unique
/// common line exists.
pub(crate) fn diff_patience(
    old_ids: &[u32],
    new_ids: &[u32],
    num_tokens: usize,
    max_edit_distance: usize,
    out: &mut Vec<EditOp>,
) {
    let mut scratch = PatienceScratch::new(num_tokens);
    diff_patience_with_scratch(old_ids, new_ids, max_edit_distance, &mut scratch, out);
}

fn diff_patience_with_scratch(
    old_ids: &[u32],
    new_ids: &[u32],
    max_edit_distance: usize,
    scratch: &mut PatienceScratch,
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
        let anchors = patience_anchors(old_mid, new_mid, scratch);
        if anchors.is_empty() {
            diff_myers_with_scratch(old_mid, new_mid, max_edit_distance, &mut scratch.myers, out);
        } else {
            let mut prev_a = 0;
            let mut prev_b = 0;
            for (a_pos, b_pos) in anchors {
                let old_gap = old_mid.get(prev_a..a_pos).unwrap_or_default();
                let new_gap = new_mid.get(prev_b..b_pos).unwrap_or_default();
                diff_patience_with_scratch(old_gap, new_gap, max_edit_distance, scratch, out);
                out.push(EditOp::Equal);
                prev_a = a_pos.saturating_add(1);
                prev_b = b_pos.saturating_add(1);
            }
            let old_tail = old_mid.get(prev_a..).unwrap_or_default();
            let new_tail = new_mid.get(prev_b..).unwrap_or_default();
            diff_patience_with_scratch(old_tail, new_tail, max_edit_distance, scratch, out);
        }
    }

    push_repeated(out, EditOp::Equal, suffix);
}

fn patience_anchors(
    old_ids: &[u32],
    new_ids: &[u32],
    scratch: &mut PatienceScratch,
) -> Vec<(usize, usize)> {
    for (idx, &id) in old_ids.iter().enumerate() {
        if let Some(slot) = scratch.old_pos.get_mut(token_idx(id)) {
            if *slot == NONE {
                *slot = u32::try_from(idx).unwrap_or(DUP);
            } else {
                *slot = DUP;
            }
        }
    }

    for (idx, &id) in new_ids.iter().enumerate() {
        if let Some(slot) = scratch.new_pos.get_mut(token_idx(id)) {
            if *slot == NONE {
                *slot = u32::try_from(idx).unwrap_or(DUP);
            } else {
                *slot = DUP;
            }
        }
    }

    scratch.pairs.clear();
    for (b_pos, &id) in new_ids.iter().enumerate() {
        let tid = token_idx(id);
        let a_raw = scratch.old_pos.get(tid).copied().unwrap_or(NONE);
        let b_raw = scratch.new_pos.get(tid).copied().unwrap_or(NONE);
        if a_raw < DUP && b_raw < DUP {
            scratch.pairs.push((token_idx(a_raw), b_pos));
        }
    }

    // Dirty-reset touched slots before recursing.
    for &id in old_ids {
        if let Some(slot) = scratch.old_pos.get_mut(token_idx(id)) {
            *slot = NONE;
        }
    }
    for &id in new_ids {
        if let Some(slot) = scratch.new_pos.get_mut(token_idx(id)) {
            *slot = NONE;
        }
    }

    longest_increasing_subsequence(
        &scratch.pairs,
        &mut scratch.tail_indices,
        &mut scratch.predecessors,
    )
}

fn longest_increasing_subsequence(
    pairs: &[(usize, usize)],
    tail_indices: &mut Vec<usize>,
    predecessors: &mut Vec<u32>,
) -> Vec<(usize, usize)> {
    if pairs.is_empty() {
        return Vec::new();
    }

    tail_indices.clear();
    predecessors.clear();
    predecessors.resize(pairs.len(), NONE);

    for (idx, &(a_pos, _)) in pairs.iter().enumerate() {
        let pos = tail_indices
            .partition_point(|&tail_idx| pairs.get(tail_idx).is_some_and(|&(ta, _)| ta < a_pos));
        if pos > 0
            && let Some(prev_idx) = tail_indices.get(pos - 1).copied()
            && let Some(slot) = predecessors.get_mut(idx)
        {
            *slot = u32::try_from(prev_idx).unwrap_or(NONE);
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
        cursor = predecessors
            .get(idx)
            .copied()
            .filter(|&prev| prev != NONE)
            .map(token_idx);
    }
    result.reverse();
    result
}

#[inline]
fn token_idx(id: u32) -> usize {
    usize::try_from(id).unwrap_or(usize::MAX)
}
