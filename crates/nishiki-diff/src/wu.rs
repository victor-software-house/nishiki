//! Sun Wu, Udi Manber, Gene Myers, and Webb Miller (1990) `O(NP)` shortest
//! edit script algorithm on interned `u32` IDs.

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
use core::iter;

use crate::{
    hunk::EditOp,
    myers::{
        MyersScratch, common_prefix_len, common_suffix_len, diff_myers_with_scratch, push_repeated,
    },
};

const ROOT_NODE: u32 = u32::MAX;
const MAX_ARENA_NODES: usize = 262_144;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SideOrder {
    Normal,
    Swapped,
}

#[derive(Clone, Copy, Debug)]
struct PathNode {
    prev: u32,
    snake_len: u32,
    op: EditOp,
}

/// Reusable flat scratch buffers for Wu's `O(NP)` algorithm.
#[derive(Default)]
pub(crate) struct WuScratch {
    fp: Vec<u32>,
    fp_node: Vec<u32>,
    arena: Vec<PathNode>,
    trace: Vec<PathNode>,
    myers: MyersScratch,
}

/// Computes an optimal edit script from `old_ids` to `new_ids`.
///
/// Uses Wu's `O(NP)` search, bounded by `max_edit_distance`.
/// Tokens absent on the other side are filtered out before the search and
/// re-inserted afterward in linear time.
pub(crate) fn diff_wu(
    old_ids: &[u32],
    new_ids: &[u32],
    num_tokens: usize,
    max_edit_distance: usize,
    out: &mut Vec<EditOp>,
) {
    let mut scratch = WuScratch::default();
    if num_tokens == 0 || old_ids.len().min(new_ids.len()) < 8 {
        diff_wu_with_scratch(old_ids, new_ids, max_edit_distance, &mut scratch, out);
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
        diff_wu_with_scratch(old_ids, new_ids, max_edit_distance, &mut scratch, out);
    } else if comp_old.is_empty() || comp_new.is_empty() {
        push_repeated(out, EditOp::Delete, old_ids.len());
        push_repeated(out, EditOp::Insert, new_ids.len());
    } else {
        let remaining_budget =
            max_edit_distance.saturating_sub(filtered_old.saturating_add(filtered_new));
        let mut comp_edits = Vec::with_capacity(comp_old.len().saturating_add(comp_new.len()));
        diff_wu_with_scratch(
            &comp_old,
            &comp_new,
            remaining_budget,
            &mut scratch,
            &mut comp_edits,
        );
        expand_filtered_edits(old_ids, new_ids, &presence, &comp_edits, out);
    }
}

/// Computes a Wu `O(NP)` edit script reusing flat scratch buffers.
pub(crate) fn diff_wu_with_scratch(
    old_ids: &[u32],
    new_ids: &[u32],
    max_edit_distance: usize,
    scratch: &mut WuScratch,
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
        (true, true) => {}
        (true, false) => push_repeated(out, EditOp::Insert, new_mid.len()),
        (false, true) => push_repeated(out, EditOp::Delete, old_mid.len()),
        (false, false) if old_mid.len() <= new_mid.len() => {
            run_wu_ordered(
                old_mid,
                new_mid,
                SideOrder::Normal,
                max_edit_distance,
                scratch,
                out,
            );
        }
        (false, false) => {
            run_wu_ordered(
                new_mid,
                old_mid,
                SideOrder::Swapped,
                max_edit_distance,
                scratch,
                out,
            );
        }
    }

    push_repeated(out, EditOp::Equal, suffix);
}

struct WuEnv<'a> {
    a: &'a [u32],
    b: &'a [u32],
    offset: usize,
}

enum WuOutcome {
    Solved(u32),
    ArenaFull,
    ExceededBudget,
}

/// Runs Wu `O(NP)` assuming `a.len() <= b.len()` and `a[0] != b[0]`.
fn run_wu_ordered(
    a: &[u32],
    b: &[u32],
    order: SideOrder,
    max_edit_distance: usize,
    scratch: &mut WuScratch,
    out: &mut Vec<EditOp>,
) {
    let m = a.len();
    let n = b.len();
    let delta = n.saturating_sub(m);

    if delta > max_edit_distance {
        emit_replace(m, n, order, out);
    } else if u32::try_from(n.saturating_add(1)).is_err() {
        fallback_myers(a, b, order, max_edit_distance, &mut scratch.myers, out);
    } else {
        let max_p = (max_edit_distance.saturating_sub(delta) / 2).min(m);
        let offset = max_p.saturating_add(1);
        let buf_len = delta
            .saturating_add(max_p.saturating_mul(2))
            .saturating_add(3);
        if scratch.fp.len() < buf_len {
            scratch.fp.resize(buf_len, 0);
        }
        if scratch.fp_node.len() < buf_len {
            scratch.fp_node.resize(buf_len, ROOT_NODE);
        }
        scratch.arena.clear();

        // Initialize only the diagonals touched at p = 0 and their sentinels.
        let init_lo = offset.saturating_sub(1);
        let init_hi = offset.saturating_add(delta).saturating_add(1);
        if let Some(slice) = scratch.fp.get_mut(init_lo..=init_hi) {
            slice.fill(0);
        }

        let env = WuEnv { a, b, offset };
        match search_wu(&env, delta, max_p, scratch) {
            WuOutcome::Solved(goal_node) => emit_trace(goal_node, order, scratch, out),
            WuOutcome::ArenaFull => {
                fallback_myers(a, b, order, max_edit_distance, &mut scratch.myers, out);
            }
            WuOutcome::ExceededBudget => emit_replace(m, n, order, out),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WaveStatus {
    Continue,
    ArenaFull,
}

fn search_wu(env: &WuEnv<'_>, delta: usize, max_p: usize, scratch: &mut WuScratch) -> WuOutcome {
    let target = env.b.len().saturating_add(1);
    let delta_idx = env.offset.saturating_add(delta);

    for p in 0..=max_p {
        match run_wu_wave(env, p, delta_idx, scratch) {
            WaveStatus::ArenaFull => return WuOutcome::ArenaFull,
            WaveStatus::Continue => {}
        }
        if get_u32(&scratch.fp, delta_idx) == target {
            let goal_node = scratch.fp_node.get(delta_idx).copied().unwrap_or(ROOT_NODE);
            return WuOutcome::Solved(goal_node);
        }
    }

    WuOutcome::ExceededBudget
}

fn run_wu_wave(env: &WuEnv<'_>, p: usize, delta_idx: usize, scratch: &mut WuScratch) -> WaveStatus {
    if p == 0 {
        // Common prefix was already stripped, so diagonal 0 starts at (0, 0).
        set_u32(&mut scratch.fp, env.offset, 1);
        set_raw_u32(&mut scratch.fp_node, env.offset, ROOT_NODE);
        return advance_diagonals(env, env.offset.saturating_add(1)..=delta_idx, scratch);
    }

    // Zero the two new outer sentinel slots for this wave.
    set_u32(
        &mut scratch.fp,
        env.offset.saturating_sub(p.saturating_add(1)),
        0,
    );
    set_u32(
        &mut scratch.fp,
        delta_idx.saturating_add(p).saturating_add(1),
        0,
    );

    let left_lo = env.offset.saturating_sub(p);
    let right_hi = delta_idx.saturating_add(p);

    match advance_diagonals(env, left_lo..delta_idx, scratch) {
        WaveStatus::ArenaFull => return WaveStatus::ArenaFull,
        WaveStatus::Continue => {}
    }
    match advance_diagonals(env, (delta_idx.saturating_add(1)..=right_hi).rev(), scratch) {
        WaveStatus::ArenaFull => return WaveStatus::ArenaFull,
        WaveStatus::Continue => {}
    }
    advance_diagonal(env, delta_idx, scratch)
}

fn advance_diagonals<I>(env: &WuEnv<'_>, diagonals: I, scratch: &mut WuScratch) -> WaveStatus
where
    I: IntoIterator<Item = usize>,
{
    for k_idx in diagonals {
        match advance_diagonal(env, k_idx, scratch) {
            WaveStatus::ArenaFull => return WaveStatus::ArenaFull,
            WaveStatus::Continue => {}
        }
    }
    WaveStatus::Continue
}

fn select_step(
    env: &WuEnv<'_>,
    k_idx: usize,
    scratch: &WuScratch,
) -> Option<(EditOp, u32, usize, usize)> {
    let m = env.a.len();
    let n = env.b.len();
    let left = get_u32(&scratch.fp, k_idx.saturating_sub(1));
    let right = get_u32(&scratch.fp, k_idx.saturating_add(1));

    let can_left = left > 0
        && left <= n
        && left.saturating_add(env.offset) >= k_idx
        && left.saturating_add(env.offset) <= m.saturating_add(k_idx);
    let can_right = right > 0
        && right.saturating_sub(1).saturating_add(env.offset) >= k_idx
        && right.saturating_sub(1).saturating_add(env.offset) <= m.saturating_add(k_idx);

    let (op, prev, y0) = if can_left && (!can_right || left >= right) {
        let prev_node = scratch
            .fp_node
            .get(k_idx.saturating_sub(1))
            .copied()
            .unwrap_or(ROOT_NODE);
        (EditOp::Insert, prev_node, left)
    } else if can_right {
        let prev_node = scratch
            .fp_node
            .get(k_idx.saturating_add(1))
            .copied()
            .unwrap_or(ROOT_NODE);
        (EditOp::Delete, prev_node, right.saturating_sub(1))
    } else {
        return None;
    };

    let x0 = y0.saturating_add(env.offset).checked_sub(k_idx)?;
    Some((op, prev, x0, y0))
}

fn advance_diagonal(env: &WuEnv<'_>, k_idx: usize, scratch: &mut WuScratch) -> WaveStatus {
    let Some((op, prev, x0, y0)) = select_step(env, k_idx, scratch) else {
        set_u32(&mut scratch.fp, k_idx, 0);
        return WaveStatus::Continue;
    };

    let snake_len = match (env.a.get(x0..), env.b.get(y0..)) {
        (Some(rem_a), Some(rem_b)) => common_prefix_len(rem_a, rem_b),
        _ => 0,
    };

    let y_end = y0.saturating_add(snake_len);
    match push_path_node(&mut scratch.arena, prev, snake_len, op) {
        Some(node_idx) => {
            set_u32(&mut scratch.fp, k_idx, y_end.saturating_add(1));
            set_raw_u32(&mut scratch.fp_node, k_idx, node_idx);
            WaveStatus::Continue
        }
        None => WaveStatus::ArenaFull,
    }
}

fn push_path_node(
    arena: &mut Vec<PathNode>,
    prev: u32,
    snake_len: usize,
    op: EditOp,
) -> Option<u32> {
    if arena.len() >= MAX_ARENA_NODES {
        return None;
    }
    let node_idx = u32::try_from(arena.len()).ok()?;
    arena.push(PathNode {
        prev,
        snake_len: u32::try_from(snake_len).unwrap_or(u32::MAX),
        op,
    });
    Some(node_idx)
}

fn emit_trace(goal_node: u32, order: SideOrder, scratch: &mut WuScratch, out: &mut Vec<EditOp>) {
    scratch.trace.clear();
    let mut cursor = goal_node;
    while cursor != ROOT_NODE {
        let Some(&node) = scratch.arena.get(token_idx(cursor)) else {
            break;
        };
        scratch.trace.push(node);
        cursor = node.prev;
    }
    for node in scratch.trace.iter().rev() {
        let op = match order {
            SideOrder::Normal => node.op,
            SideOrder::Swapped => flip_op(node.op),
        };
        out.push(op);
        push_repeated(out, EditOp::Equal, token_idx(node.snake_len));
    }
}

fn fallback_myers(
    a: &[u32],
    b: &[u32],
    order: SideOrder,
    max_edit_distance: usize,
    myers: &mut MyersScratch,
    out: &mut Vec<EditOp>,
) {
    match order {
        SideOrder::Normal => diff_myers_with_scratch(a, b, max_edit_distance, myers, out),
        SideOrder::Swapped => diff_myers_with_scratch(b, a, max_edit_distance, myers, out),
    }
}

fn emit_replace(m: usize, n: usize, order: SideOrder, out: &mut Vec<EditOp>) {
    match order {
        SideOrder::Normal => {
            push_repeated(out, EditOp::Delete, m);
            push_repeated(out, EditOp::Insert, n);
        }
        SideOrder::Swapped => {
            push_repeated(out, EditOp::Delete, n);
            push_repeated(out, EditOp::Insert, m);
        }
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
            EditOp::Delete => old_pos += 1,
            EditOp::Insert => new_pos += 1,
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

#[inline]
const fn flip_op(op: EditOp) -> EditOp {
    match op {
        EditOp::Equal => EditOp::Equal,
        EditOp::Delete => EditOp::Insert,
        EditOp::Insert => EditOp::Delete,
    }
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

#[inline]
fn set_raw_u32(buf: &mut [u32], idx: usize, val: u32) {
    if let Some(slot) = buf.get_mut(idx) {
        *slot = val;
    }
}
