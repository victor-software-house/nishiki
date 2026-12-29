//! Linear-space Myers `O(ND)` divide-and-conquer diff on interned `u32` IDs.

use std::iter;

use crate::hunk::EditOp;

/// Computes an edit script transforming `old_ids` into `new_ids` using
/// linear-space Myers divide-and-conquer, bounded by `max_edit_distance`.
pub(crate) fn diff_myers(
    old_ids: &[u32],
    new_ids: &[u32],
    max_edit_distance: usize,
    out: &mut Vec<EditOp>,
) {
    let mut vf = Vec::new();
    let mut vb = Vec::new();
    diff_range(old_ids, new_ids, max_edit_distance, &mut vf, &mut vb, out);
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

fn diff_range(
    old_ids: &[u32],
    new_ids: &[u32],
    max_edit_distance: usize,
    vf: &mut Vec<usize>,
    vb: &mut Vec<usize>,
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

    match (old_mid.is_empty(), new_mid.is_empty()) {
        (true, _) => push_repeated(out, EditOp::Insert, new_mid.len()),
        (false, true) => push_repeated(out, EditOp::Delete, old_mid.len()),
        (false, false) => {
            if let Some(snake) = find_middle_snake(old_mid, new_mid, max_edit_distance, vf, vb) {
                let old_left = old_mid.get(..snake.x_start).unwrap_or_default();
                let new_left = new_mid.get(..snake.y_start).unwrap_or_default();
                let old_right = old_mid.get(snake.x_end..).unwrap_or_default();
                let new_right = new_mid.get(snake.y_end..).unwrap_or_default();

                let made_progress = snake.x_start > 0
                    || snake.y_start > 0
                    || snake.x_end < old_mid.len()
                    || snake.y_end < new_mid.len();
                if made_progress {
                    diff_range(old_left, new_left, max_edit_distance, vf, vb, out);
                    push_repeated(
                        out,
                        EditOp::Equal,
                        snake.x_end.saturating_sub(snake.x_start),
                    );
                    diff_range(old_right, new_right, max_edit_distance, vf, vb, out);
                } else {
                    push_repeated(out, EditOp::Delete, old_mid.len());
                    push_repeated(out, EditOp::Insert, new_mid.len());
                }
            } else {
                push_repeated(out, EditOp::Delete, old_mid.len());
                push_repeated(out, EditOp::Insert, new_mid.len());
            }
        }
    }

    push_repeated(out, EditOp::Equal, suffix);
}

fn find_middle_snake(
    old_ids: &[u32],
    new_ids: &[u32],
    max_edit_distance: usize,
    vf: &mut Vec<usize>,
    vb: &mut Vec<usize>,
) -> Option<MiddleSnake> {
    let n = old_ids.len();
    let m = new_ids.len();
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

    vf.clear();
    vf.resize(buf_len, 0);
    vb.clear();
    vb.resize(buf_len, 0);

    let ctx = SearchCtx {
        old_ids,
        new_ids,
        offset,
        delta,
        parity,
    };

    for d in 0..=max_d {
        let found = forward_step(&ctx, d, vf, vb).or_else(|| reverse_step(&ctx, d, vf, vb));
        if found.is_some() {
            return found;
        }
    }

    None
}

fn forward_step(
    ctx: &SearchCtx<'_>,
    d: usize,
    vf: &mut [usize],
    vb: &[usize],
) -> Option<MiddleSnake> {
    let old_len = ctx.old_ids.len();
    let new_len = ctx.new_ids.len();
    let d_isize = isize::try_from(d).ok()?;
    for k in (-d_isize..=d_isize).step_by(2) {
        let down = k == -d_isize
            || (k != d_isize && diag_get(vf, ctx.offset, k - 1) < diag_get(vf, ctx.offset, k + 1));
        let x0 = if down {
            diag_get(vf, ctx.offset, k + 1)
        } else {
            diag_get(vf, ctx.offset, k - 1).saturating_add(1)
        };
        let Some(y0) = sub_isize_to_usize(x0, k) else {
            continue;
        };

        let mut x = x0;
        let mut y = y0;
        while x < old_len && y < new_len && ctx.old_ids.get(x) == ctx.new_ids.get(y) {
            x += 1;
            y += 1;
        }
        diag_set(vf, ctx.offset, k, x);

        if ctx.parity == DeltaParity::Odd && d > 0 {
            let rev_c = ctx.delta.saturating_sub(k);
            let prev_d = d_isize - 1;
            if rev_c >= -prev_d
                && rev_c <= prev_d
                && x.saturating_add(diag_get(vb, ctx.offset, rev_c)) >= old_len
            {
                return Some(MiddleSnake {
                    x_start: x0,
                    y_start: y0,
                    x_end: x,
                    y_end: y,
                });
            }
        }
    }

    None
}

fn reverse_step(
    ctx: &SearchCtx<'_>,
    d: usize,
    vf: &[usize],
    vb: &mut [usize],
) -> Option<MiddleSnake> {
    let old_len = ctx.old_ids.len();
    let new_len = ctx.new_ids.len();
    let d_isize = isize::try_from(d).ok()?;
    for c in (-d_isize..=d_isize).step_by(2) {
        let up = c == -d_isize
            || (c != d_isize && diag_get(vb, ctx.offset, c - 1) < diag_get(vb, ctx.offset, c + 1));
        let u0 = if up {
            diag_get(vb, ctx.offset, c + 1)
        } else {
            diag_get(vb, ctx.offset, c - 1).saturating_add(1)
        };
        let Some(v0) = sub_isize_to_usize(u0, c) else {
            continue;
        };

        let mut u = u0;
        let mut v = v0;
        while u < old_len
            && v < new_len
            && ctx.old_ids.get(old_len.saturating_sub(1).saturating_sub(u))
                == ctx.new_ids.get(new_len.saturating_sub(1).saturating_sub(v))
        {
            u += 1;
            v += 1;
        }
        diag_set(vb, ctx.offset, c, u);

        if ctx.parity == DeltaParity::Even {
            let fwd_k = ctx.delta.saturating_sub(c);
            if fwd_k >= -d_isize
                && fwd_k <= d_isize
                && diag_get(vf, ctx.offset, fwd_k).saturating_add(u) >= old_len
            {
                return Some(MiddleSnake {
                    x_start: old_len.saturating_sub(u),
                    y_start: new_len.saturating_sub(v),
                    x_end: old_len.saturating_sub(u0),
                    y_end: new_len.saturating_sub(v0),
                });
            }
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
fn diag_index(offset: usize, diag: isize) -> Option<usize> {
    let off = isize::try_from(offset).ok()?;
    usize::try_from(off.checked_add(diag)?).ok()
}

#[inline]
fn diag_get(buf: &[usize], offset: usize, diag: isize) -> usize {
    diag_index(offset, diag)
        .and_then(|idx| buf.get(idx).copied())
        .unwrap_or(0)
}

#[inline]
fn diag_set(buf: &mut [usize], offset: usize, diag: isize, value: usize) {
    if let Some(slot) = diag_index(offset, diag).and_then(|idx| buf.get_mut(idx)) {
        *slot = value;
    }
}

#[inline]
fn sub_isize_to_usize(lhs: usize, rhs: isize) -> Option<usize> {
    let lhs_isize = isize::try_from(lhs).ok()?;
    usize::try_from(lhs_isize.checked_sub(rhs)?).ok()
}
