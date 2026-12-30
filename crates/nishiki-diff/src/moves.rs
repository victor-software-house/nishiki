//! Opt-in exact block-move detector across deleted and inserted line runs.

use alloc::collections::BTreeMap;
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
use core::iter;

use crate::{
    hunk::{EditOp, MovedBlock},
    options::MoveDetection,
};

const FX_SEED: u64 = 0x517c_c1b7_2722_0a95;

#[derive(Clone, Copy, Debug)]
struct LineRun {
    start_line: usize,
    id_start: usize,
    len: usize,
    fingerprint: u64,
}

#[derive(Clone, Copy)]
pub(crate) struct SideLines<'a> {
    pub(crate) lines: &'a [&'a str],
    pub(crate) ids: &'a [u32],
}

/// Detects contiguous deleted and inserted runs with identical interned line
/// sequences of at least `min_lines` lines.
///
/// Leading and trailing blank lines are trimmed from each run before
/// fingerprinting so slider boundary shifts do not mask moved blocks.
///
/// `old.ids` and `new.ids` cover the middle slices starting at 0-based line
/// index `prefix`.
#[must_use]
pub(crate) fn detect_moved_blocks(
    edits: &[EditOp],
    old: SideLines<'_>,
    new: SideLines<'_>,
    prefix: usize,
    mode: MoveDetection,
) -> Vec<MovedBlock> {
    let min_lines = match mode {
        MoveDetection::Exact { min_lines } if min_lines > 0 => min_lines,
        MoveDetection::Off | MoveDetection::Exact { min_lines: _ } => return Vec::new(),
    };

    let (deleted_runs, inserted_runs) = collect_runs(edits, old, new, prefix, min_lines);
    if deleted_runs.is_empty() || inserted_runs.is_empty() {
        return Vec::new();
    }

    let mut ins_by_hash: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (idx, run) in inserted_runs.iter().enumerate() {
        ins_by_hash.entry(run.fingerprint).or_default().push(idx);
    }

    let mut matched_ins: Vec<bool> = iter::repeat_n(false, inserted_runs.len()).collect();
    let mut moves = Vec::new();

    for del in &deleted_runs {
        let Some(candidates) = ins_by_hash.get(&del.fingerprint) else {
            continue;
        };
        let del_slice = old
            .ids
            .get(del.id_start..del.id_start.saturating_add(del.len))
            .unwrap_or_default();

        for &ins_idx in candidates {
            if matched_ins.get(ins_idx).copied().unwrap_or(true) {
                continue;
            }
            let Some(ins) = inserted_runs.get(ins_idx) else {
                continue;
            };
            let ins_slice = new
                .ids
                .get(ins.id_start..ins.id_start.saturating_add(ins.len))
                .unwrap_or_default();
            if del.len == ins.len && del_slice == ins_slice {
                if let Some(flag) = matched_ins.get_mut(ins_idx) {
                    *flag = true;
                }
                moves.push(make_moved_block(del.start_line, ins.start_line, del.len));
                break;
            }
        }
    }

    moves
}

fn collect_runs(
    edits: &[EditOp],
    old: SideLines<'_>,
    new: SideLines<'_>,
    prefix: usize,
    min_lines: usize,
) -> (Vec<LineRun>, Vec<LineRun>) {
    let mut deleted = Vec::new();
    let mut inserted = Vec::new();
    let mut old_pos: usize = 0;
    let mut new_pos: usize = 0;
    let mut pos = 0;

    while pos < edits.len() {
        match edits.get(pos).copied() {
            Some(EditOp::Equal) => {
                old_pos += 1;
                new_pos += 1;
                pos += 1;
            }
            Some(EditOp::Delete) => {
                let start_idx = old_pos;
                while edits.get(pos) == Some(&EditOp::Delete) {
                    old_pos += 1;
                    pos += 1;
                }
                push_trimmed_run(&mut deleted, old, start_idx, old_pos, prefix, min_lines);
            }
            Some(EditOp::Insert) => {
                let start_idx = new_pos;
                while edits.get(pos) == Some(&EditOp::Insert) {
                    new_pos += 1;
                    pos += 1;
                }
                push_trimmed_run(&mut inserted, new, start_idx, new_pos, prefix, min_lines);
            }
            None => break,
        }
    }

    (deleted, inserted)
}

fn push_trimmed_run(
    out: &mut Vec<LineRun>,
    side: SideLines<'_>,
    start_idx: usize,
    end_idx: usize,
    prefix: usize,
    min_lines: usize,
) {
    let Some(text_slice) = side.lines.get(start_idx..end_idx) else {
        return;
    };
    let lead = text_slice
        .iter()
        .take_while(|line| line.trim().is_empty())
        .count();
    let trimmed_start = start_idx.saturating_add(lead);
    let rem = text_slice.get(lead..).unwrap_or_default();
    let trail = rem
        .iter()
        .rev()
        .take_while(|line| line.trim().is_empty())
        .count();
    let len = rem.len().saturating_sub(trail);

    if len >= min_lines
        && let Some(id_start) = trimmed_start.checked_sub(prefix)
        && let Some(slice) = side.ids.get(id_start..id_start.saturating_add(len))
    {
        out.push(LineRun {
            start_line: trimmed_start.saturating_add(1),
            id_start,
            len,
            fingerprint: fingerprint_ids(slice),
        });
    }
}

#[inline]
const fn make_moved_block(old_start: usize, new_start: usize, line_count: usize) -> MovedBlock {
    MovedBlock {
        old_start,
        new_start,
        line_count,
    }
}

#[inline]
fn fingerprint_ids(ids: &[u32]) -> u64 {
    let mut hash: u64 = 0;
    for &id in ids {
        hash = (hash.rotate_left(5) ^ u64::from(id)).wrapping_mul(FX_SEED);
    }
    hash ^ (hash >> 32)
}
