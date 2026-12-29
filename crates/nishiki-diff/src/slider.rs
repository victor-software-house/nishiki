//! Git `xdiff`-style indent-aware hunk slider heuristic.

use crate::hunk::EditOp;

const MAX_INDENT: i32 = 200;
const MAX_BLANKS: i32 = 20;
const MAX_SLIDING: usize = 100;
const START_OF_FILE_PENALTY: i32 = 1;
const END_OF_FILE_PENALTY: i32 = 21;
const TOTAL_BLANK_WEIGHT: i32 = -30;
const POST_BLANK_WEIGHT: i32 = 6;
const RELATIVE_INDENT_PENALTY: i32 = -4;
const RELATIVE_INDENT_WITH_BLANK_PENALTY: i32 = 10;
const RELATIVE_OUTDENT_PENALTY: i32 = 24;
const RELATIVE_OUTDENT_WITH_BLANK_PENALTY: i32 = 17;
const RELATIVE_DEDENT_PENALTY: i32 = 23;
const RELATIVE_DEDENT_WITH_BLANK_PENALTY: i32 = 17;
const INDENT_WEIGHT: i32 = 60;

/// Shifts pure delete and pure insert groups across identical neighbouring
/// lines toward blank or lower-indentation boundaries.
pub(crate) fn slide_edits(
    edits: &mut [EditOp],
    old_ids: &[u32],
    new_ids: &[u32],
    old_lines: &[&str],
    new_lines: &[&str],
) {
    slide_side(edits, EditOp::Delete, old_ids, old_lines);
    slide_side(edits, EditOp::Insert, new_ids, new_lines);
}

fn slide_side(edits: &mut [EditOp], target: EditOp, ids: &[u32], lines: &[&str]) {
    let mut positions = build_side_positions(edits, target);
    let mut cursor = 0;

    while cursor < edits.len() {
        if edits.get(cursor) != Some(&target) {
            cursor += 1;
            continue;
        }
        let group_start = cursor;
        while edits.get(cursor) == Some(&target) {
            cursor += 1;
        }
        let group_end = cursor;

        if is_adjacent_to_other_change(edits, group_start, group_end, target) {
            continue;
        }

        let Some((best_start, new_end)) = relocate_group(
            edits,
            &mut positions,
            target,
            ids,
            lines,
            group_start,
            group_end,
        ) else {
            continue;
        };
        cursor = new_end.max(best_start.saturating_add(1));
    }
}

fn build_side_positions(edits: &[EditOp], target: EditOp) -> Vec<usize> {
    let mut positions = Vec::with_capacity(edits.len());
    let mut line_idx = 0;
    for &op in edits {
        positions.push(line_idx);
        if op == EditOp::Equal || op == target {
            line_idx += 1;
        }
    }
    positions
}

fn is_adjacent_to_other_change(edits: &[EditOp], start: usize, end: usize, target: EditOp) -> bool {
    let other = match target {
        EditOp::Delete => EditOp::Insert,
        EditOp::Insert | EditOp::Equal => EditOp::Delete,
    };
    let prev_is_other = start > 0 && edits.get(start - 1) == Some(&other);
    let next_is_other = edits.get(end) == Some(&other);
    prev_is_other || next_is_other
}

fn relocate_group(
    edits: &mut [EditOp],
    positions: &mut [usize],
    target: EditOp,
    ids: &[u32],
    lines: &[&str],
    group_start: usize,
    group_end: usize,
) -> Option<(usize, usize)> {
    let len = group_end.saturating_sub(group_start);
    let mut earliest = group_start;
    while earliest > 0 {
        let prev = earliest - 1;
        let tail = earliest.saturating_add(len).saturating_sub(1);
        if edits.get(prev) != Some(&EditOp::Equal) {
            break;
        }
        let prev_id = positions.get(prev).and_then(|&i| ids.get(i));
        let tail_id = positions.get(tail).and_then(|&i| ids.get(i));
        if prev_id != tail_id {
            break;
        }
        earliest = prev;
    }

    let mut latest = group_start;
    while latest.saturating_add(len) < edits.len() {
        let next = latest.saturating_add(len);
        if edits.get(next) != Some(&EditOp::Equal) {
            break;
        }
        let head_id = positions.get(latest).and_then(|&i| ids.get(i));
        let next_id = positions.get(next).and_then(|&i| ids.get(i));
        if head_id != next_id {
            break;
        }
        latest += 1;
    }

    if earliest == latest {
        return None;
    }

    let scan_start = earliest.max(latest.saturating_sub(MAX_SLIDING));
    let mut best_start = latest;
    let mut best_score = split_score(lines, positions, latest, len);
    for cand in scan_start..latest {
        let score = split_score(lines, positions, cand, len);
        if score.is_better_than(best_score) {
            best_score = score;
            best_start = cand;
        }
    }

    if best_start == group_start {
        Some((group_start, group_end))
    } else {
        for idx in group_start..group_end {
            if let Some(slot) = edits.get_mut(idx) {
                *slot = EditOp::Equal;
            }
        }
        let best_end = best_start.saturating_add(len);
        for idx in best_start..best_end {
            if let Some(slot) = edits.get_mut(idx) {
                *slot = target;
            }
        }

        let mut line_idx = positions.get(earliest).copied().unwrap_or(0);
        for idx in earliest
            ..=latest
                .saturating_add(len)
                .min(edits.len().saturating_sub(1))
        {
            if let Some(pos_slot) = positions.get_mut(idx) {
                *pos_slot = line_idx;
            }
            if edits
                .get(idx)
                .is_some_and(|&op| op == EditOp::Equal || op == target)
            {
                line_idx += 1;
            }
        }

        Some((best_start, best_end))
    }
}

#[derive(Clone, Copy, Debug)]
struct SplitScore {
    indent: i32,
    penalty: i32,
}

impl SplitScore {
    #[inline]
    const fn is_better_than(self, other: Self) -> bool {
        let indent_term =
            INDENT_WEIGHT.saturating_mul(self.indent.saturating_sub(other.indent).signum());
        let penalty_term = self.penalty.saturating_sub(other.penalty);
        indent_term.saturating_add(penalty_term) < 0
    }
}

fn split_score(lines: &[&str], positions: &[usize], start: usize, len: usize) -> SplitScore {
    let top_line = positions.get(start).copied().unwrap_or(0);
    let bottom_line = top_line.saturating_add(len);
    let top = score_measurement(measure_split(lines, top_line));
    let bottom = score_measurement(measure_split(lines, bottom_line));
    SplitScore {
        indent: top.indent.saturating_add(bottom.indent),
        penalty: top.penalty.saturating_add(bottom.penalty),
    }
}

#[derive(Clone, Copy, Debug)]
struct SplitMeasure {
    end_of_file: bool,
    indent: i32,
    pre_blank: i32,
    pre_indent: i32,
    post_blank: i32,
    post_indent: i32,
}

fn measure_split(lines: &[&str], split: usize) -> SplitMeasure {
    let mut pre_blank: i32 = 0;
    let mut pre_indent: i32 = -1;
    let mut idx = split;
    while idx > 0 && pre_blank < MAX_BLANKS {
        idx -= 1;
        let Some(&line) = lines.get(idx) else {
            break;
        };
        let ind = line_indent(line);
        if ind >= 0 {
            pre_indent = ind;
            break;
        }
        pre_blank = pre_blank.saturating_add(1);
    }

    let mut post_blank: i32 = 0;
    let mut post_indent: i32 = -1;
    let mut end_of_file = true;
    let mut indent: i32 = -1;

    for (offset, &line) in lines.get(split..).unwrap_or_default().iter().enumerate() {
        let ind = line_indent(line);
        if offset == 0 {
            end_of_file = false;
            indent = ind;
        }
        if ind >= 0 {
            post_indent = ind;
            break;
        }
        post_blank = post_blank.saturating_add(1);
        if post_blank >= MAX_BLANKS {
            break;
        }
    }

    SplitMeasure {
        end_of_file,
        indent,
        pre_blank,
        pre_indent,
        post_blank,
        post_indent,
    }
}

fn score_measurement(m: SplitMeasure) -> SplitScore {
    let mut penalty = 0;
    if m.pre_indent == -1 && m.pre_blank == 0 {
        penalty += START_OF_FILE_PENALTY;
    }
    if m.end_of_file {
        penalty += END_OF_FILE_PENALTY;
    }

    let total_blank = m.pre_blank.saturating_add(m.post_blank);
    let any_blank = total_blank > 0;
    penalty += TOTAL_BLANK_WEIGHT.saturating_mul(total_blank);
    penalty += POST_BLANK_WEIGHT.saturating_mul(m.post_blank);

    let effective_indent = if m.indent >= 0 {
        m.indent
    } else if m.post_indent >= 0 {
        m.post_indent
    } else {
        0
    };

    if m.pre_indent >= 0 && m.post_indent >= 0 {
        if m.post_indent > m.pre_indent {
            penalty += if any_blank {
                RELATIVE_INDENT_WITH_BLANK_PENALTY
            } else {
                RELATIVE_INDENT_PENALTY
            };
        } else if m.post_indent < m.pre_indent {
            penalty += if any_blank {
                RELATIVE_OUTDENT_WITH_BLANK_PENALTY
            } else {
                RELATIVE_OUTDENT_PENALTY
            };
        }
    } else if m.pre_indent >= 0 && effective_indent < m.pre_indent {
        penalty += if any_blank {
            RELATIVE_DEDENT_WITH_BLANK_PENALTY
        } else {
            RELATIVE_DEDENT_PENALTY
        };
    }

    SplitScore {
        indent: effective_indent,
        penalty,
    }
}

fn line_indent(line: &str) -> i32 {
    let mut indent: i32 = 0;
    for byte in line.bytes() {
        match byte {
            b' ' => indent = indent.saturating_add(1),
            b'\t' => indent = indent.saturating_add(8 - (indent % 8)),
            b'\r' => {}
            _ => return indent.min(MAX_INDENT),
        }
    }
    -1
}
