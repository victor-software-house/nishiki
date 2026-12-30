//! Linear-space Myers `O(ND)` divide-and-conquer diff on interned `u32` IDs.

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
use core::iter;

use crate::hunk::EditOp;

/// Reusable diagonal scratch buffers for Myers divide-and-conquer.
#[derive(Default)]
pub(crate) struct MyersScratch {
    vf: Vec<u32>,
    vb: Vec<u32>,
}

/// Computes an edit script transforming `old_ids` into `new_ids` using
/// linear-space Myers divide-and-conquer, bounded by `max_edit_distance`.
///
/// When `num_tokens` is provided, lines whose token never appears on the other
/// side are filtered out before running Myers and re-inserted into the edit
/// script in linear time, preserving shortest-edit-script optimality.
pub(crate) fn diff_myers(
    old_ids: &[u32],
    new_ids: &[u32],
    num_tokens: usize,
    max_edit_distance: usize,
    out: &mut Vec<EditOp>,
) {
    let mut scratch = MyersScratch::default();
    if num_tokens == 0 || old_ids.len().min(new_ids.len()) < 8 {
        diff_myers_with_scratch(old_ids, new_ids, max_edit_distance, &mut scratch, out);
        return;
    }

    let mut presence: Vec<u8> = iter::repeat_n(0_u8, num_tokens).collect();
    for &id in old_ids {
        if let Some(slot) = presence.get_mut(token_idx(id)) {
            *slot |= 1;
        }
    }
    for &id in new_ids {
        if let Some(slot) = presence.get_mut(token_idx(id)) {
            *slot |= 2;
        }
    }

    let mut comp_old = Vec::with_capacity(old_ids.len());
    for &id in old_ids {
        if presence.get(token_idx(id)).copied() == Some(3) {
            comp_old.push(id);
        }
    }
    let mut comp_new = Vec::with_capacity(new_ids.len());
    for &id in new_ids {
        if presence.get(token_idx(id)).copied() == Some(3) {
            comp_new.push(id);
        }
    }

    let filtered_old = old_ids.len().saturating_sub(comp_old.len());
    let filtered_new = new_ids.len().saturating_sub(comp_new.len());
    if filtered_old == 0 && filtered_new == 0 {
        diff_myers_with_scratch(old_ids, new_ids, max_edit_distance, &mut scratch, out);
    } else if comp_old.is_empty() || comp_new.is_empty() {
        push_repeated(out, EditOp::Delete, old_ids.len());
        push_repeated(out, EditOp::Insert, new_ids.len());
    } else {
        let remaining_budget =
            max_edit_distance.saturating_sub(filtered_old.saturating_add(filtered_new));
        let mut comp_edits = Vec::with_capacity(comp_old.len().saturating_add(comp_new.len()));
        diff_myers_with_scratch(
            &comp_old,
            &comp_new,
            remaining_budget,
            &mut scratch,
            &mut comp_edits,
        );

        expand_filtered_edits(old_ids, new_ids, &presence, &comp_edits, out);
    }
}

fn expand_filtered_edits(
    old_ids: &[u32],
    new_ids: &[u32],
    presence: &[u8],
    comp_edits: &[EditOp],
    out: &mut Vec<EditOp>,
) {
    let mut old_pos = 0;
    let mut new_pos = 0;

    for &op in comp_edits {
        while let Some(&id) = old_ids.get(old_pos) {
            if presence.get(token_idx(id)).copied() == Some(3) {
                break;
            }
            out.push(EditOp::Delete);
            old_pos += 1;
        }
        while let Some(&id) = new_ids.get(new_pos) {
            if presence.get(token_idx(id)).copied() == Some(3) {
                break;
            }
            out.push(EditOp::Insert);
            new_pos += 1;
        }
        out.push(op);
        match op {
            EditOp::Equal => {
                old_pos += 1;
                new_pos += 1;
            }
            EditOp::Delete => {
                old_pos += 1;
            }
            EditOp::Insert => {
                new_pos += 1;
            }
        }
    }

    while old_pos < old_ids.len() {
        out.push(EditOp::Delete);
        old_pos += 1;
    }
    while new_pos < new_ids.len() {
        out.push(EditOp::Insert);
        new_pos += 1;
    }
}

/// Computes a Myers edit script reusing `scratch` diagonal buffers.
pub(crate) fn diff_myers_with_scratch(
    old_ids: &[u32],
    new_ids: &[u32],
    max_edit_distance: usize,
    scratch: &mut MyersScratch,
    out: &mut Vec<EditOp>,
) {
    diff_range(old_ids, new_ids, max_edit_distance, scratch, out);
}

#[derive(Clone, Copy, Debug)]
struct MiddleSnake {
    x_start: usize,
    y_start: usize,
    x_end: usize,
    y_end: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeltaParity {
    Even,
    Odd,
}

struct SearchCtx<'a> {
    old_ids: &'a [u32],
    new_ids: &'a [u32],
    offset: usize,
    delta: isize,
    parity: DeltaParity,
}

enum MyersStep {
    Insert(usize),
    Delete(usize),
    Split(MiddleSnake),
    Replace,
}

#[inline]
fn next_myers_step(
    old_mid: &[u32],
    new_mid: &[u32],
    max_edit_distance: usize,
    scratch: &mut MyersScratch,
) -> MyersStep {
    match (old_mid.is_empty(), new_mid.is_empty()) {
        (true, _) => MyersStep::Insert(new_mid.len()),
        (false, true) => MyersStep::Delete(old_mid.len()),
        (false, false) => find_middle_snake(old_mid, new_mid, max_edit_distance, scratch)
            .filter(|snake| {
                snake.x_start > 0
                    || snake.y_start > 0
                    || snake.x_end < old_mid.len()
                    || snake.y_end < new_mid.len()
            })
            .map_or(MyersStep::Replace, MyersStep::Split),
    }
}

fn diff_range(
    mut old_ids: &[u32],
    mut new_ids: &[u32],
    max_edit_distance: usize,
    scratch: &mut MyersScratch,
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

        match next_myers_step(old_mid, new_mid, max_edit_distance, scratch) {
            MyersStep::Insert(count) => {
                push_repeated(out, EditOp::Insert, count);
                break;
            }
            MyersStep::Delete(count) => {
                push_repeated(out, EditOp::Delete, count);
                break;
            }
            MyersStep::Replace => {
                push_repeated(out, EditOp::Delete, old_mid.len());
                push_repeated(out, EditOp::Insert, new_mid.len());
                break;
            }
            MyersStep::Split(snake) => {
                let old_left = old_mid.get(..snake.x_start).unwrap_or_default();
                let new_left = new_mid.get(..snake.y_start).unwrap_or_default();
                let old_right = old_mid.get(snake.x_end..).unwrap_or_default();
                let new_right = new_mid.get(snake.y_end..).unwrap_or_default();

                diff_range(old_left, new_left, max_edit_distance, scratch, out);
                push_repeated(
                    out,
                    EditOp::Equal,
                    snake.x_end.saturating_sub(snake.x_start),
                );
                old_ids = old_right;
                new_ids = new_right;
            }
        }
    }

    push_repeated(out, EditOp::Equal, pending_suffix);
}

fn find_middle_snake(
    old_ids: &[u32],
    new_ids: &[u32],
    max_edit_distance: usize,
    scratch: &mut MyersScratch,
) -> Option<MiddleSnake> {
    let n = old_ids.len();
    let m = new_ids.len();
    if u32::try_from(n).is_err() || u32::try_from(m).is_err() {
        return None;
    }
    let n_isize = isize::try_from(n).ok()?;
    let m_isize = isize::try_from(m).ok()?;
    let delta = n_isize.checked_sub(m_isize)?;
    let parity = if (delta & 1) == 0 { DeltaParity::Even } else { DeltaParity::Odd };

    let depth_cap = match parity {
        DeltaParity::Even => max_edit_distance / 2,
        DeltaParity::Odd => max_edit_distance.div_ceil(2),
    };
    let max_d = n.saturating_add(m).div_ceil(2).min(depth_cap);
    let offset = max_d.saturating_add(1);
    let buf_len = offset.saturating_mul(2).saturating_add(1);

    // Grow lazily without zeroing the full buffer; only `offset + 1` is read
    // at `d = 0`, and every subsequent `d` reads only slots written at `d - 1`.
    if scratch.vf.len() < buf_len {
        scratch.vf.resize(buf_len, 0);
    }
    if scratch.vb.len() < buf_len {
        scratch.vb.resize(buf_len, 0);
    }
    if let Some(slot) = scratch.vf.get_mut(offset.saturating_add(1)) {
        *slot = 0;
    }
    if let Some(slot) = scratch.vb.get_mut(offset.saturating_add(1)) {
        *slot = 0;
    }

    let ctx = SearchCtx {
        old_ids,
        new_ids,
        offset,
        delta,
        parity,
    };

    let vf = scratch.vf.as_mut_slice();
    let vb = scratch.vb.as_mut_slice();

    for d in 0..=max_d {
        let found = forward_step(&ctx, d, vf, vb).or_else(|| reverse_step(&ctx, d, vf, vb));
        if found.is_some() {
            return found;
        }
    }

    None
}

fn forward_step(ctx: &SearchCtx<'_>, d: usize, vf: &mut [u32], vb: &[u32]) -> Option<MiddleSnake> {
    let old_len = ctx.old_ids.len();
    let start_idx = ctx.offset.saturating_sub(d);
    let end_idx = ctx.offset.saturating_add(d);
    let sum_base = usize::try_from(
        isize::try_from(ctx.offset.saturating_mul(2))
            .ok()?
            .checked_add(ctx.delta)?,
    )
    .ok();
    let check_overlap = ctx.parity == DeltaParity::Odd && d > 0;
    let prev_lo = ctx.offset.saturating_sub(d.saturating_sub(1));
    let prev_hi = ctx.offset.saturating_add(d.saturating_sub(1));

    for k_idx in (start_idx..=end_idx).step_by(2) {
        let down = k_idx == start_idx
            || (k_idx != end_idx
                && get_u32(vf, k_idx.saturating_sub(1)) < get_u32(vf, k_idx.saturating_add(1)));
        let x0 = if down {
            get_u32(vf, k_idx.saturating_add(1))
        } else {
            get_u32(vf, k_idx.saturating_sub(1)).saturating_add(1)
        };
        // y0 = x0 - k = x0 + offset - k_idx
        let Some(y0) = x0.saturating_add(ctx.offset).checked_sub(k_idx) else {
            continue;
        };

        let snake_len =
            if ctx.old_ids.get(x0).is_some() && ctx.old_ids.get(x0) == ctx.new_ids.get(y0) {
                match (ctx.old_ids.get(x0..), ctx.new_ids.get(y0..)) {
                    (Some(a), Some(b)) => common_prefix_len(a, b),
                    _ => 0,
                }
            } else {
                0
            };
        let x = x0.saturating_add(snake_len);
        let y = y0.saturating_add(snake_len);
        set_u32(vf, k_idx, x);

        if check_overlap
            && let Some(base) = sum_base
            && let Some(rev_idx) = base.checked_sub(k_idx)
            && rev_idx >= prev_lo
            && rev_idx <= prev_hi
            && x.saturating_add(get_u32(vb, rev_idx)) >= old_len
        {
            return Some(MiddleSnake {
                x_start: x0,
                y_start: y0,
                x_end: x,
                y_end: y,
            });
        }
    }

    None
}

fn reverse_step(ctx: &SearchCtx<'_>, d: usize, vf: &[u32], vb: &mut [u32]) -> Option<MiddleSnake> {
    let old_len = ctx.old_ids.len();
    let new_len = ctx.new_ids.len();
    let start_idx = ctx.offset.saturating_sub(d);
    let end_idx = ctx.offset.saturating_add(d);
    let sum_base = usize::try_from(
        isize::try_from(ctx.offset.saturating_mul(2))
            .ok()?
            .checked_add(ctx.delta)?,
    )
    .ok();
    let check_overlap = ctx.parity == DeltaParity::Even;

    for c_idx in (start_idx..=end_idx).step_by(2) {
        let up = c_idx == start_idx
            || (c_idx != end_idx
                && get_u32(vb, c_idx.saturating_sub(1)) < get_u32(vb, c_idx.saturating_add(1)));
        let u0 = if up {
            get_u32(vb, c_idx.saturating_add(1))
        } else {
            get_u32(vb, c_idx.saturating_sub(1)).saturating_add(1)
        };
        // v0 = u0 - c = u0 + offset - c_idx
        let Some(v0) = u0.saturating_add(ctx.offset).checked_sub(c_idx) else {
            continue;
        };

        let snake_len = match (
            old_len.checked_sub(u0.saturating_add(1)),
            new_len.checked_sub(v0.saturating_add(1)),
        ) {
            (Some(ai), Some(bi)) if ctx.old_ids.get(ai) == ctx.new_ids.get(bi) => match (
                old_len
                    .checked_sub(u0)
                    .and_then(|end| ctx.old_ids.get(..end)),
                new_len
                    .checked_sub(v0)
                    .and_then(|end| ctx.new_ids.get(..end)),
            ) {
                (Some(a), Some(b)) => common_suffix_len(a, b),
                _ => 0,
            },
            _ => 0,
        };
        let u = u0.saturating_add(snake_len);
        let v = v0.saturating_add(snake_len);
        set_u32(vb, c_idx, u);

        if check_overlap
            && let Some(base) = sum_base
            && let Some(fwd_idx) = base.checked_sub(c_idx)
            && fwd_idx >= start_idx
            && fwd_idx <= end_idx
            && get_u32(vf, fwd_idx).saturating_add(u) >= old_len
        {
            return Some(MiddleSnake {
                x_start: old_len.saturating_sub(u),
                y_start: new_len.saturating_sub(v),
                x_end: old_len.saturating_sub(u0),
                y_end: new_len.saturating_sub(v0),
            });
        }
    }

    None
}

#[inline]
pub(crate) fn common_prefix_len(lhs: &[u32], rhs: &[u32]) -> usize {
    lhs.iter()
        .zip(rhs.iter())
        .take_while(|(a, b)| a == b)
        .count()
}

#[inline]
pub(crate) fn common_suffix_len(lhs: &[u32], rhs: &[u32]) -> usize {
    lhs.iter()
        .rev()
        .zip(rhs.iter().rev())
        .take_while(|(a, b)| a == b)
        .count()
}

#[inline]
pub(crate) fn push_repeated(out: &mut Vec<EditOp>, op: EditOp, count: usize) {
    out.extend(iter::repeat_n(op, count));
}

#[inline]
fn token_idx(id: u32) -> usize {
    usize::try_from(id).unwrap_or(usize::MAX)
}

#[inline]
fn get_u32(buf: &[u32], idx: usize) -> usize {
    buf.get(idx)
        .copied()
        .and_then(|v| usize::try_from(v).ok())
        .unwrap_or(0)
}

#[inline]
fn set_u32(buf: &mut [u32], idx: usize, val: usize) {
    if let Some(slot) = buf.get_mut(idx) {
        *slot = u32::try_from(val).unwrap_or(u32::MAX);
    }
}
