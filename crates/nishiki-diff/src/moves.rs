//! Opt-in exact block-move detector across deleted and inserted line runs.

use std::collections::HashMap;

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

/// Detects contiguous deleted and inserted runs with identical interned line
/// sequences of at least `min_lines` lines.
///
/// `old_ids` and `new_ids` cover the middle slices starting at 0-based line
/// index `prefix`.
#[must_use]
pub(crate) fn detect_moved_blocks(
    edits: &[EditOp],
    old_ids: &[u32],
    new_ids: &[u32],
    prefix: usize,
    mode: MoveDetection,
) -> Vec<MovedBlock> {
    let min_lines = match mode {
        MoveDetection::Exact { min_lines } if min_lines > 0 => min_lines,
        MoveDetection::Off | MoveDetection::Exact { min_lines: _ } => return Vec::new(),
    };

    let (deleted_runs, inserted_runs) = collect_runs(edits, old_ids, new_ids, prefix, min_lines);
    if deleted_runs.is_empty() || inserted_runs.is_empty() {
        return Vec::new();
    }

    let mut ins_by_hash: HashMap<u64, Vec<usize>> = HashMap::with_capacity(inserted_runs.len());
    for (idx, run) in inserted_runs.iter().enumerate() {
        ins_by_hash.entry(run.fingerprint).or_default().push(idx);
    }

    let mut matched_ins = vec![false; inserted_runs.len()];
    let mut moves = Vec::new();

    for del in &deleted_runs {
        let Some(candidates) = ins_by_hash.get(&del.fingerprint) else {
            continue;
        };
        let del_slice = old_ids
            .get(del.id_start..del.id_start.saturating_add(del.len))
            .unwrap_or_default();

        for &ins_idx in candidates {
            if matched_ins.get(ins_idx).copied().unwrap_or(true) {
                continue;
            }
            let Some(ins) = inserted_runs.get(ins_idx) else {
                continue;
            };
            let ins_slice = new_ids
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
    old_ids: &[u32],
    new_ids: &[u32],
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
                let len = old_pos.saturating_sub(start_idx);
                if len >= min_lines
                    && let Some(id_start) = start_idx.checked_sub(prefix)
                    && let Some(slice) = old_ids.get(id_start..id_start.saturating_add(len))
                {
                    deleted.push(LineRun {
                        start_line: start_idx.saturating_add(1),
                        id_start,
                        len,
                        fingerprint: fingerprint_ids(slice),
                    });
                }
            }
            Some(EditOp::Insert) => {
                let start_idx = new_pos;
                while edits.get(pos) == Some(&EditOp::Insert) {
                    new_pos += 1;
                    pos += 1;
                }
                let len = new_pos.saturating_sub(start_idx);
                if len >= min_lines
                    && let Some(id_start) = start_idx.checked_sub(prefix)
                    && let Some(slice) = new_ids.get(id_start..id_start.saturating_add(len))
                {
                    inserted.push(LineRun {
                        start_line: start_idx.saturating_add(1),
                        id_start,
                        len,
                        fingerprint: fingerprint_ids(slice),
                    });
                }
            }
            None => break,
        }
    }

    (deleted, inserted)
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
