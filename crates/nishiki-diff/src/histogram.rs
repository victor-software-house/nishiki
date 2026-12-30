//! Histogram line-diff algorithm with Patience and Myers fallbacks.

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
use core::iter;

use crate::{
    hunk::EditOp,
    myers::{
        MyersScratch, common_prefix_len, common_suffix_len, diff_myers_with_scratch, push_repeated,
    },
    patience::diff_patience,
};

const MAX_HISTOGRAM_CHAIN: u32 = 64;
const MAX_HISTOGRAM_SPLITS: usize = 128;
const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug)]
struct TokenHead {
    head: u32,
    count: u32,
}

impl TokenHead {
    const EMPTY: Self = Self {
        head: NONE,
        count: 0,
    };
}

struct HistogramScratch {
    tokens: Vec<TokenHead>,
    next: Vec<u32>,
    myers: MyersScratch,
}

impl HistogramScratch {
    fn new(num_tokens: usize, max_old_len: usize) -> Self {
        Self {
            tokens: iter::repeat_n(TokenHead::EMPTY, num_tokens).collect(),
            next: iter::repeat_n(NONE, max_old_len).collect(),
            myers: MyersScratch::default(),
        }
    }
}

/// Computes an edit script using Histogram diff, falling back to Myers when no
/// low-frequency common anchor exists or the split budget is exhausted.
pub(crate) fn diff_histogram(
    old_ids: &[u32],
    new_ids: &[u32],
    num_tokens: usize,
    max_edit_distance: usize,
    out: &mut Vec<EditOp>,
) {
    let mut scratch = HistogramScratch::new(num_tokens, old_ids.len());
    let mut splits_left = MAX_HISTOGRAM_SPLITS;
    diff_histogram_bounded(
        old_ids,
        new_ids,
        num_tokens,
        max_edit_distance,
        &mut splits_left,
        &mut scratch,
        out,
    );
}

enum HistogramStep {
    Insert(usize),
    Delete(usize),
    Patience,
    Split(LcsRegion),
    TooFrequent,
    NoCommonLines,
}

#[inline]
fn next_histogram_step(
    old_mid: &[u32],
    new_mid: &[u32],
    splits_left: usize,
    scratch: &mut HistogramScratch,
) -> HistogramStep {
    match (old_mid.is_empty(), new_mid.is_empty(), splits_left) {
        (true, _, _) => HistogramStep::Insert(new_mid.len()),
        (false, true, _) => HistogramStep::Delete(old_mid.len()),
        (false, false, 0) => HistogramStep::Patience,
        (false, false, _) => match find_histogram_lcs(old_mid, new_mid, scratch) {
            HistogramSearch::Found(region) => HistogramStep::Split(region),
            HistogramSearch::TooFrequent => HistogramStep::TooFrequent,
            HistogramSearch::NoCommonLines => HistogramStep::NoCommonLines,
        },
    }
}

fn diff_histogram_bounded(
    mut old_ids: &[u32],
    mut new_ids: &[u32],
    num_tokens: usize,
    max_edit_distance: usize,
    splits_left: &mut usize,
    scratch: &mut HistogramScratch,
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
        pending_suffix = pending_suffix.saturating_add(suffix);

        match next_histogram_step(old_mid, new_mid, *splits_left, scratch) {
            HistogramStep::Insert(count) => {
                push_repeated(out, EditOp::Insert, count);
                break;
            }
            HistogramStep::Delete(count) => {
                push_repeated(out, EditOp::Delete, count);
                break;
            }
            HistogramStep::Patience => {
                diff_patience(old_mid, new_mid, num_tokens, max_edit_distance, out);
                break;
            }
            HistogramStep::Split(region) => {
                *splits_left = splits_left.saturating_sub(1);
                let old_left = old_mid.get(..region.old_start).unwrap_or_default();
                let new_left = new_mid.get(..region.new_start).unwrap_or_default();
                let old_right = old_mid.get(region.old_end..).unwrap_or_default();
                let new_right = new_mid.get(region.new_end..).unwrap_or_default();

                diff_histogram_bounded(
                    old_left,
                    new_left,
                    num_tokens,
                    max_edit_distance,
                    splits_left,
                    scratch,
                    out,
                );
                push_repeated(
                    out,
                    EditOp::Equal,
                    region.old_end.saturating_sub(region.old_start),
                );
                old_ids = old_right;
                new_ids = new_right;
            }
            HistogramStep::TooFrequent => {
                diff_myers_with_scratch(
                    old_mid,
                    new_mid,
                    max_edit_distance,
                    &mut scratch.myers,
                    out,
                );
                break;
            }
            HistogramStep::NoCommonLines => {
                push_repeated(out, EditOp::Delete, old_mid.len());
                push_repeated(out, EditOp::Insert, new_mid.len());
                break;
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
    min_count: u32,
}

impl LcsRegion {
    #[inline]
    const fn len(self) -> usize {
        self.old_end.saturating_sub(self.old_start)
    }

    /// Prefers lower minimum occurrence count, then longer matched span, then
    /// a span closer to `mid_target` to keep divide-and-conquer balanced.
    #[inline]
    const fn is_better_than(self, other: Self, mid_target: usize) -> bool {
        if self.min_count == other.min_count {
            let self_len = self.len();
            let other_len = other.len();
            if self_len == other_len {
                let self_mid = self.old_start.saturating_add(self.old_end) / 2;
                let other_mid = other.old_start.saturating_add(other.old_end) / 2;
                self_mid.abs_diff(mid_target) < other_mid.abs_diff(mid_target)
            } else {
                self_len > other_len
            }
        } else {
            self.min_count < other.min_count
        }
    }
}

fn find_histogram_lcs(
    old_ids: &[u32],
    new_ids: &[u32],
    scratch: &mut HistogramScratch,
) -> HistogramSearch {
    // Populate occurrence linked lists for `old_ids` in reverse order so
    // heads point to earliest occurrences.
    for (idx, &id) in old_ids.iter().enumerate().rev() {
        let Some(slot) = scratch.tokens.get_mut(token_idx(id)) else {
            continue;
        };
        let next_count = slot.count.saturating_add(1);
        slot.count = next_count;
        if next_count <= MAX_HISTOGRAM_CHAIN {
            if let Some(next_slot) = scratch.next.get_mut(idx) {
                *next_slot = slot.head;
            }
            slot.head = u32::try_from(idx).unwrap_or(NONE);
        }
    }

    let mid_target = old_ids.len() / 2;
    let mut best: Option<LcsRegion> = None;
    let mut has_common_line = false;
    let mut b_pos = 0;

    while b_pos < new_ids.len() {
        let mut next_b = b_pos.saturating_add(1);
        let Some(&line_id) = new_ids.get(b_pos) else {
            break;
        };
        let Some(slot) = scratch.tokens.get(token_idx(line_id)).copied() else {
            b_pos = next_b;
            continue;
        };
        if slot.count == 0 {
            b_pos = next_b;
            continue;
        }
        has_common_line = true;
        let limit = best.map_or(MAX_HISTOGRAM_CHAIN, |r| {
            r.min_count.min(MAX_HISTOGRAM_CHAIN)
        });
        if slot.count > limit {
            b_pos = next_b;
            continue;
        }

        let mut a_cursor = slot.head;
        let mut steps: u32 = 0;
        while a_cursor != NONE && steps < MAX_HISTOGRAM_CHAIN {
            let a_idx = token_idx(a_cursor);
            let candidate =
                extend_match(old_ids, new_ids, &scratch.tokens, a_idx, b_pos, slot.count);
            if candidate.new_end > next_b {
                next_b = candidate.new_end;
            }
            if best.is_none_or(|current| candidate.is_better_than(current, mid_target)) {
                best = Some(candidate);
            }
            a_cursor = scratch.next.get(a_idx).copied().unwrap_or(NONE);
            steps += 1;
        }

        b_pos = next_b;
    }

    // Dirty-reset only the token slots touched by `old_ids`.
    for &id in old_ids {
        if let Some(slot) = scratch.tokens.get_mut(token_idx(id)) {
            *slot = TokenHead::EMPTY;
        }
    }

    match (best, has_common_line) {
        (Some(region), _) => HistogramSearch::Found(region),
        (None, true) => HistogramSearch::TooFrequent,
        (None, false) => HistogramSearch::NoCommonLines,
    }
}

#[inline]
fn extend_match(
    old_ids: &[u32],
    new_ids: &[u32],
    tokens: &[TokenHead],
    a_anchor: usize,
    b_anchor: usize,
    anchor_count: u32,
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
        if let Some(slot) = tokens.get(token_idx(a_id)) {
            min_count = min_count.min(slot.count);
        }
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
        if let Some(slot) = tokens.get(token_idx(a_id)) {
            min_count = min_count.min(slot.count);
        }
    }

    LcsRegion {
        old_start: a_start,
        old_end: a_end,
        new_start: b_start,
        new_end: b_end,
        min_count,
    }
}

#[inline]
fn token_idx(id: u32) -> usize {
    usize::try_from(id).unwrap_or(usize::MAX)
}
