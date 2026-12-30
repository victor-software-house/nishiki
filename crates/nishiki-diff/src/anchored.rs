//! Anchored line-diff splitting (`git diff --anchored=<text>` semantics).

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};
use core::iter;

use crate::{
    histogram::diff_histogram,
    hunk::EditOp,
    intern::LineInterner,
    myers::{diff_myers, push_repeated},
    options::DiffAlgorithm,
    patience::diff_patience,
    wu::diff_wu,
};

const NONE: u32 = u32::MAX;
const DUP: u32 = u32::MAX - 1;

struct SegmentRemap {
    remap: Vec<u32>,
    local_old: Vec<u32>,
    local_new: Vec<u32>,
}

impl SegmentRemap {
    fn new(num_tokens: usize) -> Self {
        Self {
            remap: iter::repeat_n(NONE, num_tokens).collect(),
            local_old: Vec::new(),
            local_new: Vec::new(),
        }
    }

    fn compact(&mut self, old_seg: &[u32], new_seg: &[u32]) -> usize {
        self.local_old.clear();
        self.local_new.clear();
        let mut next_id = 0_u32;

        for &id in old_seg {
            self.local_old
                .push(remap_token(&mut self.remap, &mut next_id, id));
        }
        for &id in new_seg {
            self.local_new
                .push(remap_token(&mut self.remap, &mut next_id, id));
        }
        token_idx(next_id)
    }

    fn reset(&mut self, old_seg: &[u32], new_seg: &[u32]) {
        for &id in old_seg {
            if let Some(slot) = self.remap.get_mut(token_idx(id)) {
                *slot = NONE;
            }
        }
        for &id in new_seg {
            if let Some(slot) = self.remap.get_mut(token_idx(id)) {
                *slot = NONE;
            }
        }
    }
}

#[inline]
fn remap_token(remap: &mut [u32], next_id: &mut u32, id: u32) -> u32 {
    let Some(slot) = remap.get_mut(token_idx(id)) else {
        return 0;
    };
    if *slot == NONE {
        let assigned = *next_id;
        *slot = assigned;
        *next_id = next_id.saturating_add(1);
    }
    *slot
}

/// Compares `old_ids` and `new_ids` with pinned anchor lines.
///
/// Lines matching `anchored_lines` that appear once in each input are pinned.
/// Multiple anchors are ordered by longest increasing subsequence.
/// Each gap between anchors is diffed with `algorithm`.
pub(crate) fn diff_anchored(
    old_ids: &[u32],
    new_ids: &[u32],
    interner: &LineInterner<'_>,
    anchored_lines: &[String],
    algorithm: DiffAlgorithm,
    max_edit_distance: usize,
    out: &mut Vec<EditOp>,
) {
    let num_tokens = interner.num_tokens();
    let anchors = find_unique_anchors(old_ids, new_ids, interner, anchored_lines);
    if anchors.is_empty() {
        dispatch_algorithm(
            old_ids,
            new_ids,
            num_tokens,
            algorithm,
            max_edit_distance,
            out,
        );
        return;
    }

    let mut scratch = SegmentRemap::new(num_tokens);
    let mut prev_old = 0_usize;
    let mut prev_new = 0_usize;

    for (a_old, a_new) in anchors {
        let old_seg = old_ids.get(prev_old..a_old).unwrap_or_default();
        let new_seg = new_ids.get(prev_new..a_new).unwrap_or_default();
        diff_segment(
            old_seg,
            new_seg,
            &mut scratch,
            algorithm,
            max_edit_distance,
            out,
        );
        out.push(EditOp::Equal);
        prev_old = a_old.saturating_add(1);
        prev_new = a_new.saturating_add(1);
    }

    let old_tail = old_ids.get(prev_old..).unwrap_or_default();
    let new_tail = new_ids.get(prev_new..).unwrap_or_default();
    diff_segment(
        old_tail,
        new_tail,
        &mut scratch,
        algorithm,
        max_edit_distance,
        out,
    );
}

fn diff_segment(
    old_seg: &[u32],
    new_seg: &[u32],
    scratch: &mut SegmentRemap,
    algorithm: DiffAlgorithm,
    max_edit_distance: usize,
    out: &mut Vec<EditOp>,
) {
    match (old_seg.is_empty(), new_seg.is_empty()) {
        (true, true) => {}
        (true, false) => push_repeated(out, EditOp::Insert, new_seg.len()),
        (false, true) => push_repeated(out, EditOp::Delete, old_seg.len()),
        (false, false) => {
            let local_tokens = scratch.compact(old_seg, new_seg);
            dispatch_algorithm(
                &scratch.local_old,
                &scratch.local_new,
                local_tokens,
                algorithm,
                max_edit_distance,
                out,
            );
            scratch.reset(old_seg, new_seg);
        }
    }
}

pub(crate) fn dispatch_algorithm(
    old_ids: &[u32],
    new_ids: &[u32],
    num_tokens: usize,
    algorithm: DiffAlgorithm,
    max_edit_distance: usize,
    out: &mut Vec<EditOp>,
) {
    match algorithm {
        DiffAlgorithm::Histogram => {
            diff_histogram(old_ids, new_ids, num_tokens, max_edit_distance, out);
        }
        DiffAlgorithm::Patience => {
            diff_patience(old_ids, new_ids, num_tokens, max_edit_distance, out);
        }
        DiffAlgorithm::Myers => {
            diff_myers(old_ids, new_ids, num_tokens, max_edit_distance, out);
        }
        DiffAlgorithm::Wu => {
            diff_wu(old_ids, new_ids, num_tokens, max_edit_distance, out);
        }
    }
}

fn find_unique_anchors(
    old_ids: &[u32],
    new_ids: &[u32],
    interner: &LineInterner<'_>,
    anchored_lines: &[String],
) -> Vec<(usize, usize)> {
    let num_tokens = interner.num_tokens();
    let mut is_anchor: Vec<bool> = iter::repeat_n(false, num_tokens).collect();
    let mut any_anchor = false;

    for text in anchored_lines {
        for id in interner.lookup_matching(text) {
            if let Some(slot) = is_anchor.get_mut(token_idx(id)) {
                *slot = true;
                any_anchor = true;
            }
        }
    }
    if !any_anchor {
        return Vec::new();
    }

    let mut old_pos: Vec<u32> = iter::repeat_n(NONE, num_tokens).collect();
    let mut new_pos: Vec<u32> = iter::repeat_n(NONE, num_tokens).collect();

    for (idx, &id) in old_ids.iter().enumerate() {
        let tid = token_idx(id);
        if is_anchor.get(tid).copied() == Some(true)
            && let Some(slot) = old_pos.get_mut(tid)
        {
            *slot = if *slot == NONE { u32::try_from(idx).unwrap_or(DUP) } else { DUP };
        }
    }
    for (idx, &id) in new_ids.iter().enumerate() {
        let tid = token_idx(id);
        if is_anchor.get(tid).copied() == Some(true)
            && let Some(slot) = new_pos.get_mut(tid)
        {
            *slot = if *slot == NONE { u32::try_from(idx).unwrap_or(DUP) } else { DUP };
        }
    }

    let mut pairs = Vec::new();
    for (b_pos, &id) in new_ids.iter().enumerate() {
        let tid = token_idx(id);
        if is_anchor.get(tid).copied() == Some(true) {
            let a_raw = old_pos.get(tid).copied().unwrap_or(NONE);
            let b_raw = new_pos.get(tid).copied().unwrap_or(NONE);
            if a_raw < DUP && b_raw < DUP {
                pairs.push((token_idx(a_raw), b_pos));
            }
        }
    }

    longest_increasing_subsequence(&pairs)
}

fn longest_increasing_subsequence(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    if pairs.is_empty() {
        return Vec::new();
    }

    let mut tail_indices: Vec<usize> = Vec::new();
    let mut predecessors: Vec<u32> = iter::repeat_n(NONE, pairs.len()).collect();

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
