//! Order-preserving line pairing for intraline comparison.
//!
//! Aligns removed and added lines inside a change block with byte-bigram Dice
//! similarity and bounded dynamic programming (DP).
//! Inserted or deleted lines do not shift edited lines onto wrong partners.

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
use core::{cmp::Ordering, iter};

use crate::hunk::{DiffLine, SplitRow};

/// Maximum `removed.len() * added.len()` cell budget for DP pairing.
/// Larger blocks fall back to positional pairing so work stays bounded.
const MAX_PAIRING_CELLS: usize = 4_096;

/// Maximum byte bigrams extracted per line.
const MAX_LINE_BIGRAMS: usize = 2_048;

/// Minimum Dice similarity percent: `2 * matches * 100 >= 35 * (len_a +
/// len_b)`.
const DICE_THRESHOLD_PERCENT: u64 = 35;

/// Fixed-point integer scale for DP similarity weights (1.0 == 1000).
const SCORE_SCALE: u32 = 1_000;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TraceDir {
    Up,
    Left,
    Diag,
}

/// Pairs lines in `removed` with lines in `added` in strictly increasing order
/// using byte-bigram Dice similarity (`>= 0.35`).
///
/// Returns `(removed_index, added_index)` pairs in ascending order.
/// Unmatched lines on either side are omitted.
/// Falls back to positional `(0..min(removed.len(), added.len()))` pairing
/// when `removed.len() * added.len() > 4096`.
#[must_use]
pub fn pair_block_lines(removed: &[&str], added: &[&str]) -> Vec<(usize, usize)> {
    let rem_len = removed.len();
    let add_len = added.len();
    match (rem_len, add_len) {
        (0, _) | (_, 0) => Vec::new(),
        (r, a) if r.saturating_mul(a) > MAX_PAIRING_CELLS => {
            (0..r.min(a)).map(|idx| (idx, idx)).collect()
        }
        _ => pair_block_lines_dp(removed, added),
    }
}

fn pair_block_lines_dp(removed: &[&str], added: &[&str]) -> Vec<(usize, usize)> {
    let rem_len = removed.len();
    let add_len = added.len();
    let rem_bigrams: Vec<Vec<u16>> = removed.iter().map(|line| extract_bigrams(line)).collect();
    let add_bigrams: Vec<Vec<u16>> = added.iter().map(|line| extract_bigrams(line)).collect();

    let rows = rem_len.saturating_add(1);
    let cols = add_len.saturating_add(1);
    let table_len = rows.saturating_mul(cols);
    let mut dp: Vec<u32> = iter::repeat_n(0_u32, table_len).collect();
    let mut choice: Vec<TraceDir> = iter::repeat_n(TraceDir::Up, table_len).collect();

    for i in 1..=rem_len {
        let rem_text = removed.get(i - 1).copied().unwrap_or_default();
        let rem_bg = rem_bigrams.get(i - 1).map_or(&[][..], Vec::as_slice);
        for j in 1..=add_len {
            let up_idx = (i - 1).saturating_mul(cols).saturating_add(j);
            let left_idx = i.saturating_mul(cols).saturating_add(j - 1);
            let diag_idx = (i - 1).saturating_mul(cols).saturating_add(j - 1);
            let cur_idx = i.saturating_mul(cols).saturating_add(j);

            let add_text = added.get(j - 1).copied().unwrap_or_default();
            let add_bg = add_bigrams.get(j - 1).map_or(&[][..], Vec::as_slice);
            let pair_score = dice_similarity_score(rem_text, add_text, rem_bg, add_bg);

            let (best, dir) = best_cell_transition(
                dp.get(up_idx).copied().unwrap_or(0),
                dp.get(left_idx).copied().unwrap_or(0),
                dp.get(diag_idx).copied().unwrap_or(0),
                pair_score,
            );
            if let Some(slot) = dp.get_mut(cur_idx) {
                *slot = best;
            }
            if let Some(slot) = choice.get_mut(cur_idx) {
                *slot = dir;
            }
        }
    }

    traceback_pairs(&choice, rem_len, add_len, cols)
}

#[inline]
const fn best_cell_transition(up: u32, left: u32, diag: u32, pair_score: u32) -> (u32, TraceDir) {
    let (mut best, mut dir) = if left > up { (left, TraceDir::Left) } else { (up, TraceDir::Up) };
    if pair_score > 0 {
        let diag_score = diag.saturating_add(pair_score);
        if diag_score > best {
            best = diag_score;
            dir = TraceDir::Diag;
        }
    }
    (best, dir)
}

fn traceback_pairs(
    choice: &[TraceDir],
    rem_len: usize,
    add_len: usize,
    cols: usize,
) -> Vec<(usize, usize)> {
    let mut pairs = Vec::with_capacity(rem_len.min(add_len));
    let mut i = rem_len;
    let mut j = add_len;

    while i > 0 && j > 0 {
        let idx = i.saturating_mul(cols).saturating_add(j);
        match choice.get(idx).copied().unwrap_or(TraceDir::Up) {
            TraceDir::Diag => {
                pairs.push((i - 1, j - 1));
                i -= 1;
                j -= 1;
            }
            TraceDir::Left => {
                j -= 1;
            }
            TraceDir::Up => {
                i -= 1;
            }
        }
    }

    pairs.reverse();
    pairs
}

fn extract_bigrams(line: &str) -> Vec<u16> {
    let bytes = line.as_bytes();
    if bytes.len() < 2 {
        return Vec::new();
    }
    let bigram_count = bytes.len().saturating_sub(1).min(MAX_LINE_BIGRAMS);
    let mut bigrams = Vec::with_capacity(bigram_count);
    for window in bytes.windows(2).take(bigram_count) {
        if let &[first, second] = window {
            bigrams.push(u16::from_be_bytes([first, second]));
        }
    }
    bigrams.sort_unstable();
    bigrams
}

/// Computes an integer Dice similarity score in `0..=SCORE_SCALE`.
///
/// Returns `0` when similarity is below [`DICE_THRESHOLD_PERCENT`] percent.
fn dice_similarity_score(lhs_text: &str, rhs_text: &str, lhs_bg: &[u16], rhs_bg: &[u16]) -> u32 {
    match lhs_bg.len().saturating_add(rhs_bg.len()) {
        0 if lhs_text == rhs_text => SCORE_SCALE,
        0 => 0,
        total => {
            let matches_u64 =
                u64::try_from(count_sorted_intersection(lhs_bg, rhs_bg)).unwrap_or(u64::MAX);
            let total_u64 = u64::try_from(total).unwrap_or(u64::MAX);
            if matches_u64.saturating_mul(200) < total_u64.saturating_mul(DICE_THRESHOLD_PERCENT) {
                0
            } else {
                let scaled = matches_u64
                    .saturating_mul(2)
                    .saturating_mul(u64::from(SCORE_SCALE))
                    / total_u64;
                u32::try_from(scaled).unwrap_or(SCORE_SCALE).max(1)
            }
        }
    }
}

fn count_sorted_intersection(lhs: &[u16], rhs: &[u16]) -> usize {
    let mut i = 0;
    let mut j = 0;
    let mut matches = 0;

    while let (Some(&left), Some(&right)) = (lhs.get(i), rhs.get(j)) {
        match left.cmp(&right) {
            Ordering::Equal => {
                matches += 1;
                i += 1;
                j += 1;
            }
            Ordering::Less => {
                i += 1;
            }
            Ordering::Greater => {
                j += 1;
            }
        }
    }

    matches
}

/// Appends side-by-side [`SplitRow`]s for a contiguous delete/insert block
/// aligned via [`pair_block_lines`].
pub(crate) fn push_paired_split_rows(
    dels: &[DiffLine],
    ins: &[DiffLine],
    rows: &mut Vec<SplitRow>,
) {
    if dels.len() == 1 && ins.len() == 1 {
        rows.push(SplitRow {
            left: dels.first().cloned(),
            right: ins.first().cloned(),
        });
        return;
    }
    let pairs = if !dels.is_empty() && !ins.is_empty() {
        let removed: Vec<&str> = dels.iter().map(|l| l.text.as_str()).collect();
        let added: Vec<&str> = ins.iter().map(|l| l.text.as_str()).collect();
        pair_block_lines(&removed, &added)
    } else {
        Vec::new()
    };
    let (mut del_cur, mut ins_cur) = (0, 0);
    for (del_idx, ins_idx) in pairs {
        for del in dels.get(del_cur..del_idx).unwrap_or_default() {
            rows.push(SplitRow {
                left: Some(del.clone()),
                right: None,
            });
        }
        for ins_line in ins.get(ins_cur..ins_idx).unwrap_or_default() {
            rows.push(SplitRow {
                left: None,
                right: Some(ins_line.clone()),
            });
        }
        rows.push(SplitRow {
            left: dels.get(del_idx).cloned(),
            right: ins.get(ins_idx).cloned(),
        });
        del_cur = del_idx.saturating_add(1);
        ins_cur = ins_idx.saturating_add(1);
    }
    for del in dels.get(del_cur..).unwrap_or_default() {
        rows.push(SplitRow {
            left: Some(del.clone()),
            right: None,
        });
    }
    for ins_line in ins.get(ins_cur..).unwrap_or_default() {
        rows.push(SplitRow {
            left: None,
            right: Some(ins_line.clone()),
        });
    }
}
