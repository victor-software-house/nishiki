//! Deterministic BDiff-style / Git `color-moved` block detection across
//! unified [`Hunk`]s.

use alloc::collections::BinaryHeap;
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
use core::{cmp::Ordering, iter};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{
    hunk::{DiffLine, EditOp, Hunk},
    intern::LineInterner,
    options::WhitespaceMode,
};

/// Upper bound on indexed occurrences per distinct normalized line token to
/// keep worst-case candidate generation bounded on pathological inputs.
const MAX_POSITIONS_PER_TOKEN: usize = 256;

/// Upper bound on token comparisons per deleted run so a repetitive run
/// cannot stall scanning or starve later unique runs.
const MAX_MATCH_COMPARISONS_PER_RUN: usize = 65_536;

/// A contiguous block of deleted lines matched to an inserted block across
/// unified [`Hunk`]s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MovedBlock {
    /// 0-based hunk index containing the deleted run.
    pub delete_hunk: usize,
    /// 0-based index within `hunks[delete_hunk].lines`.
    pub delete_line_offset: usize,
    /// 0-based hunk index containing the inserted run.
    pub insert_hunk: usize,
    /// 0-based index within `hunks[insert_hunk].lines`.
    pub insert_line_offset: usize,
    /// Number of consecutive moved lines.
    pub line_count: usize,
    /// 1-based old line number of the first deleted line (`0` if absent).
    pub old_start_line: usize,
    /// 1-based new line number of the first inserted line (`0` if absent).
    pub new_start_line: usize,
}

/// Configuration for [`detect_moved_blocks`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MovedBlockOptions {
    /// Minimum number of consecutive lines required to report a moved block
    /// (default `2`).
    pub min_lines: usize,
    /// Minimum total non-whitespace characters across the block (default `20`).
    pub min_non_ws_chars: usize,
    /// Whitespace normalization applied when matching lines (default
    /// [`WhitespaceMode::Exact`]).
    pub whitespace: WhitespaceMode,
}

impl Default for MovedBlockOptions {
    fn default() -> Self {
        Self {
            min_lines: 2,
            min_non_ws_chars: 20,
            whitespace: WhitespaceMode::Exact,
        }
    }
}

struct LineRun {
    hunk_idx: usize,
    line_offset: usize,
    ids: Vec<u32>,
    non_ws_prefix: Vec<usize>,
    line_numbers: Vec<usize>,
}

impl LineRun {
    fn non_ws_range(&self, start: usize, len: usize) -> usize {
        let end = start.saturating_add(len);
        let hi = self.non_ws_prefix.get(end).copied().unwrap_or(0);
        let lo = self.non_ws_prefix.get(start).copied().unwrap_or(0);
        hi.saturating_sub(lo)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Candidate {
    del_run: usize,
    del_pos: usize,
    ins_run: usize,
    ins_pos: usize,
    block: MovedBlock,
}

impl Candidate {
    #[inline]
    const fn sort_key(self) -> (usize, usize, usize, usize) {
        (
            self.block.delete_hunk,
            self.block.delete_line_offset,
            self.block.insert_hunk,
            self.block.insert_line_offset,
        )
    }
}

impl Ord for Candidate {
    fn cmp(&self, other: &Self) -> Ordering {
        self.block
            .line_count
            .cmp(&other.block.line_count)
            .then_with(|| other.sort_key().cmp(&self.sort_key()))
    }
}

impl PartialOrd for Candidate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Detects non-overlapping moved line blocks between deleted and inserted runs
/// across `hunks`.
///
/// Matches are selected greedily longest-first with deterministic tie-breaking
/// by `(delete_hunk, delete_line_offset, insert_hunk, insert_line_offset)`.
/// Candidate blocks with fewer than `options.min_lines` lines or fewer than
/// `options.min_non_ws_chars` non-whitespace characters are skipped.
#[must_use]
pub fn detect_moved_blocks(hunks: &[Hunk], options: MovedBlockOptions) -> Vec<MovedBlock> {
    let min_lines = options.min_lines.max(1);
    let total_lines: usize = hunks.iter().map(|h| h.lines.len()).sum();
    if total_lines == 0 {
        return Vec::new();
    }

    let mut interner = LineInterner::with_capacity(options.whitespace, total_lines);
    let (deleted_runs, inserted_runs) = collect_hunk_runs(hunks, &mut interner, min_lines);
    if deleted_runs.is_empty() || inserted_runs.is_empty() {
        return Vec::new();
    }

    let ins_positions = index_inserted_positions(&inserted_runs, interner.num_tokens());
    let ctx = MatchContext {
        inserted_runs: &inserted_runs,
        ins_positions: &ins_positions,
        min_lines,
        min_non_ws_chars: options.min_non_ws_chars,
    };
    let mut heap = collect_initial_candidates(&deleted_runs, &ctx);

    let mut del_used: Vec<Vec<bool>> = deleted_runs
        .iter()
        .map(|run| iter::repeat_n(false, run.ids.len()).collect())
        .collect();
    let mut ins_used: Vec<Vec<bool>> = inserted_runs
        .iter()
        .map(|run| iter::repeat_n(false, run.ids.len()).collect())
        .collect();

    let mut results = Vec::new();
    while let Some(cand) = heap.pop() {
        if range_is_unused(&del_used, &ins_used, cand) {
            mark_range_used(&mut del_used, &mut ins_used, cand);
            results.push(cand.block);
        } else {
            requeue_unused_segments(&mut heap, &deleted_runs, (&del_used, &ins_used), cand, &ctx);
        }
    }

    results.sort_unstable_by_key(|block| {
        (
            block.delete_hunk,
            block.delete_line_offset,
            block.insert_hunk,
            block.insert_line_offset,
        )
    });
    results
}

#[derive(Clone, Copy)]
enum RunSide {
    Deleted,
    Inserted,
}

#[inline]
const fn run_side(op: EditOp) -> Option<RunSide> {
    match op {
        EditOp::Delete => Some(RunSide::Deleted),
        EditOp::Insert => Some(RunSide::Inserted),
        EditOp::Equal => None,
    }
}

fn collect_hunk_runs<'a>(
    hunks: &'a [Hunk],
    interner: &mut LineInterner<'a>,
    min_lines: usize,
) -> (Vec<LineRun>, Vec<LineRun>) {
    let mut deleted = Vec::new();
    let mut inserted = Vec::new();
    for (hunk_idx, hunk) in hunks.iter().enumerate() {
        collect_runs_in_hunk(
            hunk_idx,
            &hunk.lines,
            interner,
            min_lines,
            &mut deleted,
            &mut inserted,
        );
    }
    (deleted, inserted)
}

fn collect_runs_in_hunk<'a>(
    hunk_idx: usize,
    lines: &'a [DiffLine],
    interner: &mut LineInterner<'a>,
    min_lines: usize,
    deleted: &mut Vec<LineRun>,
    inserted: &mut Vec<LineRun>,
) {
    let mut idx = 0;
    while let Some(line) = lines.get(idx) {
        let Some(side) = run_side(line.op) else {
            idx += 1;
            continue;
        };
        let target_op = line.op;
        let start = idx;
        while lines.get(idx).is_some_and(|l| l.op == target_op) {
            idx += 1;
        }
        let slice = lines.get(start..idx).unwrap_or_default();
        if slice.len() >= min_lines {
            let run = build_line_run(hunk_idx, start, slice, interner);
            match side {
                RunSide::Deleted => deleted.push(run),
                RunSide::Inserted => inserted.push(run),
            }
        }
    }
}

fn build_line_run<'a>(
    hunk_idx: usize,
    line_offset: usize,
    slice: &'a [DiffLine],
    interner: &mut LineInterner<'a>,
) -> LineRun {
    let mut ids = Vec::with_capacity(slice.len());
    let mut non_ws_prefix = Vec::with_capacity(slice.len().saturating_add(1));
    let mut line_numbers = Vec::with_capacity(slice.len());
    let mut running_non_ws = 0_usize;
    non_ws_prefix.push(0);

    for line in slice {
        ids.push(interner.intern(line.text.as_str()));
        running_non_ws = running_non_ws.saturating_add(count_non_ws_chars(&line.text));
        non_ws_prefix.push(running_non_ws);
        let line_no = match line.op {
            EditOp::Delete => line.old_line.unwrap_or(0),
            EditOp::Insert => line.new_line.unwrap_or(0),
            EditOp::Equal => line.old_line.or(line.new_line).unwrap_or(0),
        };
        line_numbers.push(line_no);
    }

    LineRun {
        hunk_idx,
        line_offset,
        ids,
        non_ws_prefix,
        line_numbers,
    }
}

#[inline]
fn count_non_ws_chars(line: &str) -> usize {
    line.chars().filter(|ch| !ch.is_whitespace()).count()
}

fn index_inserted_positions(
    inserted_runs: &[LineRun],
    num_tokens: usize,
) -> Vec<Vec<(usize, usize)>> {
    let mut positions: Vec<Vec<(usize, usize)>> = (0..num_tokens).map(|_| Vec::new()).collect();
    for (run_idx, run) in inserted_runs.iter().enumerate() {
        index_run_positions(run_idx, &run.ids, &mut positions);
    }
    positions
}

fn index_run_positions(run_idx: usize, ids: &[u32], positions: &mut [Vec<(usize, usize)>]) {
    for (pos, &id) in ids.iter().enumerate() {
        if let Some(bucket) = usize::try_from(id)
            .ok()
            .and_then(|idx| positions.get_mut(idx))
            && bucket.len() < MAX_POSITIONS_PER_TOKEN
        {
            bucket.push((run_idx, pos));
        }
    }
}

struct MatchContext<'a> {
    inserted_runs: &'a [LineRun],
    ins_positions: &'a [Vec<(usize, usize)>],
    min_lines: usize,
    min_non_ws_chars: usize,
}

fn collect_initial_candidates(
    deleted_runs: &[LineRun],
    ctx: &MatchContext<'_>,
) -> BinaryHeap<Candidate> {
    let mut heap = BinaryHeap::new();
    for (del_run_idx, del_run) in deleted_runs.iter().enumerate() {
        collect_run_candidates(del_run_idx, del_run, ctx, &mut heap);
    }
    heap
}

fn collect_run_candidates(
    del_run_idx: usize,
    del_run: &LineRun,
    ctx: &MatchContext<'_>,
    heap: &mut BinaryHeap<Candidate>,
) {
    let mut budget = del_run
        .ids
        .len()
        .saturating_mul(MAX_POSITIONS_PER_TOKEN)
        .saturating_mul(4)
        .max(MAX_MATCH_COMPARISONS_PER_RUN);
    for (del_pos, &id) in del_run.ids.iter().enumerate() {
        if budget == 0 {
            break;
        }
        let matches = usize::try_from(id)
            .ok()
            .and_then(|idx| ctx.ins_positions.get(idx))
            .map_or(&[][..], Vec::as_slice);
        push_pos_candidates(
            del_run_idx,
            del_run,
            del_pos,
            matches,
            ctx,
            &mut budget,
            heap,
        );
    }
}

fn push_pos_candidates(
    del_run_idx: usize,
    del_run: &LineRun,
    del_pos: usize,
    matches: &[(usize, usize)],
    ctx: &MatchContext<'_>,
    budget: &mut usize,
    heap: &mut BinaryHeap<Candidate>,
) {
    for &(ins_run_idx, ins_pos) in matches {
        if *budget == 0 {
            break;
        }
        heap.extend(try_make_candidate(
            del_run_idx,
            del_run,
            del_pos,
            ins_run_idx,
            ins_pos,
            ctx,
            budget,
        ));
    }
}

fn try_make_candidate(
    del_run_idx: usize,
    del_run: &LineRun,
    del_pos: usize,
    ins_run_idx: usize,
    ins_pos: usize,
    ctx: &MatchContext<'_>,
    budget: &mut usize,
) -> Option<Candidate> {
    let ins_run = ctx.inserted_runs.get(ins_run_idx)?;
    let (start_del, start_ins) = extend_backward_start(
        del_run,
        del_pos,
        ins_run,
        ins_run_idx,
        ins_pos,
        ctx.ins_positions,
        budget,
    )?;
    let len = match_length(del_run, start_del, ins_run, start_ins, budget);
    let meets_min =
        len >= ctx.min_lines && del_run.non_ws_range(start_del, len) >= ctx.min_non_ws_chars;
    meets_min.then(|| {
        make_candidate(
            del_run_idx,
            del_run,
            start_del,
            ins_run_idx,
            ins_run,
            start_ins,
            len,
        )
    })
}

/// Walks `(del_pos, ins_pos)` backward over equal predecessors that were not
/// indexed due to `MAX_POSITIONS_PER_TOKEN`.
/// Returns `None` if an equal predecessor was indexed (already covered).
fn extend_backward_start(
    del_run: &LineRun,
    mut del_pos: usize,
    ins_run: &LineRun,
    ins_run_idx: usize,
    mut ins_pos: usize,
    ins_positions: &[Vec<(usize, usize)>],
    budget: &mut usize,
) -> Option<(usize, usize)> {
    while is_diagonal_continuation(del_run, del_pos, ins_run, ins_pos) {
        if previous_pos_was_indexed(ins_run, ins_run_idx, ins_pos, ins_positions) {
            return None;
        }
        *budget = budget.saturating_sub(1);
        del_pos = del_pos.saturating_sub(1);
        ins_pos = ins_pos.saturating_sub(1);
    }
    Some((del_pos, ins_pos))
}

#[inline]
fn previous_pos_was_indexed(
    ins_run: &LineRun,
    ins_run_idx: usize,
    ins_pos: usize,
    ins_positions: &[Vec<(usize, usize)>],
) -> bool {
    ins_pos
        .checked_sub(1)
        .and_then(|prev| {
            let prev_id = *ins_run.ids.get(prev)?;
            let idx = usize::try_from(prev_id).ok()?;
            ins_positions
                .get(idx)?
                .binary_search(&(ins_run_idx, prev))
                .ok()
        })
        .is_some()
}

#[inline]
fn is_diagonal_continuation(
    del_run: &LineRun,
    del_pos: usize,
    ins_run: &LineRun,
    ins_pos: usize,
) -> bool {
    del_pos
        .checked_sub(1)
        .zip(ins_pos.checked_sub(1))
        .is_some_and(|(prev_del, prev_ins)| del_run.ids.get(prev_del) == ins_run.ids.get(prev_ins))
}

#[inline]
fn match_length(
    del_run: &LineRun,
    del_pos: usize,
    ins_run: &LineRun,
    ins_pos: usize,
    budget: &mut usize,
) -> usize {
    let del_tail = del_run.ids.get(del_pos..).unwrap_or_default();
    let ins_tail = ins_run.ids.get(ins_pos..).unwrap_or_default();
    let mut matched = 0;
    for (a, b) in del_tail.iter().zip(ins_tail.iter()) {
        *budget = budget.saturating_sub(1);
        if a != b {
            break;
        }
        matched += 1;
    }
    matched
}

#[inline]
fn make_candidate(
    del_run_idx: usize,
    del_run: &LineRun,
    del_pos: usize,
    ins_run_idx: usize,
    ins_run: &LineRun,
    ins_pos: usize,
    len: usize,
) -> Candidate {
    let old_start_line = del_run.line_numbers.get(del_pos).copied().unwrap_or(0);
    let new_start_line = ins_run.line_numbers.get(ins_pos).copied().unwrap_or(0);
    Candidate {
        del_run: del_run_idx,
        del_pos,
        ins_run: ins_run_idx,
        ins_pos,
        block: MovedBlock {
            delete_hunk: del_run.hunk_idx,
            delete_line_offset: del_run.line_offset.saturating_add(del_pos),
            insert_hunk: ins_run.hunk_idx,
            insert_line_offset: ins_run.line_offset.saturating_add(ins_pos),
            line_count: len,
            old_start_line,
            new_start_line,
        },
    }
}

fn range_is_unused(del_used: &[Vec<bool>], ins_used: &[Vec<bool>], cand: Candidate) -> bool {
    let len = cand.block.line_count;
    let del_slice = del_used
        .get(cand.del_run)
        .and_then(|run| run.get(cand.del_pos..cand.del_pos.saturating_add(len)));
    let ins_slice = ins_used
        .get(cand.ins_run)
        .and_then(|run| run.get(cand.ins_pos..cand.ins_pos.saturating_add(len)));
    matches!(
        (del_slice, ins_slice),
        (Some(d), Some(i)) if d.iter().all(|&used| !used) && i.iter().all(|&used| !used)
    )
}

fn mark_range_used(del_used: &mut [Vec<bool>], ins_used: &mut [Vec<bool>], cand: Candidate) {
    let len = cand.block.line_count;
    if let Some(slice) = del_used
        .get_mut(cand.del_run)
        .and_then(|run| run.get_mut(cand.del_pos..cand.del_pos.saturating_add(len)))
    {
        slice.fill(true);
    }
    if let Some(slice) = ins_used
        .get_mut(cand.ins_run)
        .and_then(|run| run.get_mut(cand.ins_pos..cand.ins_pos.saturating_add(len)))
    {
        slice.fill(true);
    }
}

fn requeue_unused_segments(
    heap: &mut BinaryHeap<Candidate>,
    deleted_runs: &[LineRun],
    used: (&[Vec<bool>], &[Vec<bool>]),
    cand: Candidate,
    ctx: &MatchContext<'_>,
) {
    let (del_used, ins_used) = used;
    let len = cand.block.line_count;
    let del_end = cand.del_pos.saturating_add(len);
    let ins_end = cand.ins_pos.saturating_add(len);
    let Some(((del_run, ins_run), (del_flags, ins_flags))) = deleted_runs
        .get(cand.del_run)
        .zip(ctx.inserted_runs.get(cand.ins_run))
        .zip(
            del_used
                .get(cand.del_run)
                .and_then(|r| r.get(cand.del_pos..del_end))
                .zip(
                    ins_used
                        .get(cand.ins_run)
                        .and_then(|r| r.get(cand.ins_pos..ins_end)),
                ),
        )
    else {
        return;
    };

    let mut offset = 0;
    while offset < len {
        let is_free = |i: usize| {
            !del_flags.get(i).copied().unwrap_or(true) && !ins_flags.get(i).copied().unwrap_or(true)
        };
        while offset < len && !is_free(offset) {
            offset += 1;
        }
        let seg_start = offset;
        while offset < len && is_free(offset) {
            offset += 1;
        }
        let seg_len = offset.saturating_sub(seg_start);
        let new_del_pos = cand.del_pos.saturating_add(seg_start);
        let new_ins_pos = cand.ins_pos.saturating_add(seg_start);
        if seg_len >= ctx.min_lines
            && del_run.non_ws_range(new_del_pos, seg_len) >= ctx.min_non_ws_chars
        {
            heap.push(make_candidate(
                cand.del_run,
                del_run,
                new_del_pos,
                cand.ins_run,
                ins_run,
                new_ins_pos,
                seg_len,
            ));
        }
    }
}
