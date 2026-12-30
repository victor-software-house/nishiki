//! Hyyrö (2004) bit-parallel longest common subsequence (LCS) fast path.
//!
//! Uses 64-bit word parallelism (`u64` bit-vectors) for short intraline runs.
//! Pattern masks and dynamic programming (DP) states live on the stack.
//! No heap allocation is used for the DP table when one side has `<= 64`
//! tokens and the other has `<= 256` tokens.

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

use crate::{hunk::EditOp, myers::push_repeated};

/// Maximum pattern length supported by single-word `u64` bit-parallelism.
pub(crate) const MAX_WORD_BITS: usize = 64;

/// Maximum target length supported by the stack-allocated DP state table.
const MAX_STACK_TARGET: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SideOrder {
    Normal,
    Swapped,
}

#[derive(Clone, Copy, Debug)]
enum MaskLayout {
    /// Direct `O(1)` lookup when every token ID in `pat` is `< 64`.
    Dense,
    /// Compact linear lookup for arbitrary `u32` token IDs (at most 64
    /// entries).
    Sparse(usize),
}

/// Stack-allocated pattern-match lookup table for up to 64 tokens.
struct PatternMasks {
    masks: [u64; MAX_WORD_BITS],
    keys: [u32; MAX_WORD_BITS],
    layout: MaskLayout,
}

impl PatternMasks {
    fn build(pat: &[u32]) -> Self {
        let is_dense = pat
            .iter()
            .all(|&id| usize::try_from(id).is_ok_and(|idx| idx < MAX_WORD_BITS));
        if is_dense { Self::build_dense(pat) } else { Self::build_sparse(pat) }
    }

    fn build_dense(pat: &[u32]) -> Self {
        let mut masks = [0_u64; MAX_WORD_BITS];
        for (bit_idx, &id) in pat.iter().enumerate() {
            if let Some(slot) = usize::try_from(id).ok().and_then(|idx| masks.get_mut(idx)) {
                *slot |= 1_u64 << bit_idx;
            }
        }
        Self {
            masks,
            keys: [0_u32; MAX_WORD_BITS],
            layout: MaskLayout::Dense,
        }
    }

    fn build_sparse(pat: &[u32]) -> Self {
        let mut masks = [0_u64; MAX_WORD_BITS];
        let mut keys = [0_u32; MAX_WORD_BITS];
        let mut len = 0_usize;

        for (bit_idx, &id) in pat.iter().enumerate() {
            let bit = 1_u64 << bit_idx;
            let existing = keys
                .get(..len)
                .unwrap_or_default()
                .iter()
                .position(|&k| k == id);
            match existing {
                Some(pos) => {
                    if let Some(slot) = masks.get_mut(pos) {
                        *slot |= bit;
                    }
                }
                None => {
                    if let (Some(k_slot), Some(m_slot)) = (keys.get_mut(len), masks.get_mut(len)) {
                        *k_slot = id;
                        *m_slot = bit;
                        len += 1;
                    }
                }
            }
        }

        Self {
            masks,
            keys,
            layout: MaskLayout::Sparse(len),
        }
    }

    #[inline]
    fn get(&self, id: u32) -> u64 {
        match self.layout {
            MaskLayout::Dense => usize::try_from(id)
                .ok()
                .and_then(|idx| self.masks.get(idx).copied())
                .unwrap_or(0),
            MaskLayout::Sparse(len) => self
                .keys
                .get(..len)
                .unwrap_or_default()
                .iter()
                .position(|&k| k == id)
                .and_then(|pos| self.masks.get(pos).copied())
                .unwrap_or(0),
        }
    }
}

/// Computes an exact LCS edit script between `old_ids` and `new_ids` using
/// Hyyrö (2004) bit-parallel LCS when dimensions fit in the stack-allocated
/// `u64` fast path.
///
/// Returns `true` if handled, or `false` if the caller should fall back to
/// Myers.
pub(crate) fn bitparallel_lcs(old_ids: &[u32], new_ids: &[u32], out: &mut Vec<EditOp>) -> bool {
    match (old_ids.len(), new_ids.len()) {
        (0, new_len) => {
            push_repeated(out, EditOp::Insert, new_len);
            true
        }
        (old_len, 0) => {
            push_repeated(out, EditOp::Delete, old_len);
            true
        }
        (old_len, new_len) if old_len <= MAX_WORD_BITS && new_len <= MAX_STACK_TARGET => {
            run_bitparallel(old_ids, new_ids, SideOrder::Normal, out);
            true
        }
        (old_len, new_len) if new_len <= MAX_WORD_BITS && old_len <= MAX_STACK_TARGET => {
            run_bitparallel(new_ids, old_ids, SideOrder::Swapped, out);
            true
        }
        _ => false,
    }
}

/// Executes Hyyrö's bit-parallel recurrence on `pat` (`len <= 64`) and `text`
/// (`len <= 256`) and traces back an exact LCS edit script into `out`.
fn run_bitparallel(pat: &[u32], text: &[u32], order: SideOrder, out: &mut Vec<EditOp>) {
    let pm = PatternMasks::build(pat);
    let mut s_states = [u64::MAX; MAX_STACK_TARGET + 1];
    let mut state = u64::MAX;

    for (col_idx, &token) in text.iter().enumerate() {
        let masked = state & pm.get(token);
        state = state.wrapping_add(masked) | (state ^ masked);
        if let Some(slot) = s_states.get_mut(col_idx.saturating_add(1)) {
            *slot = state;
        }
    }

    let del_op = match order {
        SideOrder::Normal => EditOp::Delete,
        SideOrder::Swapped => EditOp::Insert,
    };
    let ins_op = match order {
        SideOrder::Normal => EditOp::Insert,
        SideOrder::Swapped => EditOp::Delete,
    };

    let start_len = out.len();
    let mut row = pat.len();
    let mut col = text.len();

    while row > 0 && col > 0 {
        if pat.get(row - 1) == text.get(col - 1) {
            out.push(EditOp::Equal);
            row -= 1;
            col -= 1;
        } else {
            let state_col = s_states.get(col).copied().unwrap_or(u64::MAX);
            // Bit `row - 1` of `state_col` is 1 iff L[row, col] == L[row - 1,
            // col].
            if ((state_col >> (row - 1)) & 1) != 0 {
                out.push(del_op);
                row -= 1;
            } else {
                out.push(ins_op);
                col -= 1;
            }
        }
    }

    push_repeated(out, del_op, row);
    push_repeated(out, ins_op, col);

    if let Some(added) = out.get_mut(start_len..) {
        added.reverse();
    }
}

#[cfg(test)]
mod tests;
