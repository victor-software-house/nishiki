//! Git `xdiff`-style indent-aware hunk slider heuristic.

use crate::{
    hunk::EditOp,
    intern::{TrailingNewline, lines_equal},
    options::WhitespaceMode,
};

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

struct SlideSide<'a> {
    target: EditOp,
    lines: &'a [&'a str],
    eof: TrailingNewline,
    whitespace: WhitespaceMode,
}

/// Shifts pure delete and pure insert groups across identical neighbouring
/// lines toward blank or lower-indentation boundaries.
///
/// Returns `true` if any group changed position.
pub(crate) fn slide_edits(
    edits: &mut [EditOp],
    old_lines: &[&str],
    new_lines: &[&str],
    old_eof: TrailingNewline,
    new_eof: TrailingNewline,
    whitespace: WhitespaceMode,
) -> bool {
    let moved_del = slide_side(
        edits,
        &SlideSide {
            target: EditOp::Delete,
            lines: old_lines,
            eof: old_eof,
            whitespace,
        },
    );
    let moved_ins = slide_side(
        edits,
        &SlideSide {
            target: EditOp::Insert,
            lines: new_lines,
            eof: new_eof,
            whitespace,
        },
    );
    moved_del || moved_ins
}

fn slide_side(edits: &mut [EditOp], side: &SlideSide<'_>) -> bool {
    let mut cursor = 0;
    let mut line_idx = 0;
    let mut moved = false;

    while let Some(&op) = edits.get(cursor) {
        if op != side.target {
            if op == EditOp::Equal {
                line_idx += 1;
            }
            cursor += 1;
            continue;
        }
        let group_start = cursor;
        let group_line_start = line_idx;
        while edits.get(cursor) == Some(&side.target) {
            cursor += 1;
            line_idx += 1;
        }
        let group_end = cursor;

        if is_adjacent_to_other_change(edits, group_start, group_end, side.target) {
            continue;
        }

        if let Some((best_start, new_end)) =
            relocate_group(edits, side, group_start, group_end, group_line_start)
        {
            if best_start != group_start {
                moved = true;
            }
            let next_cursor = new_end.max(best_start.saturating_add(1));
            if next_cursor > cursor {
                for &skipped in edits.get(cursor..next_cursor).unwrap_or_default() {
                    if skipped == EditOp::Equal || skipped == side.target {
                        line_idx += 1;
                    }
                }
                cursor = next_cursor;
            }
        }
    }

    moved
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
    side: &SlideSide<'_>,
    group_start: usize,
    group_end: usize,
    group_line_start: usize,
) -> Option<(usize, usize)> {
    let len = group_end.saturating_sub(group_start);

    // Every edit in `[earliest..latest + len]` is either `Equal` or
    // `side.target`, so edit index `p` corresponds directly to line
    // `group_line_start + p - group_start`.
    let mut earliest = group_start;
    let mut earliest_line = group_line_start;
    while earliest > 0 && earliest_line > 0 {
        let prev = earliest - 1;
        if edits.get(prev) != Some(&EditOp::Equal) {
            break;
        }
        let prev_line = earliest_line - 1;
        let tail_line = earliest_line.saturating_add(len).saturating_sub(1);
        let crosses_missing_eof = side.whitespace == WhitespaceMode::Exact
            && side.eof == TrailingNewline::Missing
            && tail_line.saturating_add(1) == side.lines.len();
        let same = !crosses_missing_eof
            && side
                .lines
                .get(prev_line)
                .zip(side.lines.get(tail_line))
                .is_some_and(|(&a, &b)| lines_equal(a, b, side.whitespace));
        if !same {
            break;
        }
        earliest = prev;
        earliest_line = prev_line;
    }

    let mut latest = group_start;
    let mut latest_line = group_line_start;
    while latest.saturating_add(len) < edits.len() {
        let next = latest.saturating_add(len);
        if edits.get(next) != Some(&EditOp::Equal) {
            break;
        }
        let head_line = latest_line;
        let next_line = latest_line.saturating_add(len);
        let crosses_missing_eof = side.whitespace == WhitespaceMode::Exact
            && side.eof == TrailingNewline::Missing
            && next_line.saturating_add(1) == side.lines.len();
        let same = !crosses_missing_eof
            && side
                .lines
                .get(head_line)
                .zip(side.lines.get(next_line))
                .is_some_and(|(&a, &b)| lines_equal(a, b, side.whitespace));
        if !same {
            break;
        }
        latest += 1;
        latest_line += 1;
    }

    if earliest == latest {
        return None;
    }

    let scan_start = earliest.max(latest.saturating_sub(MAX_SLIDING));
    let mut best_start = latest;
    let mut best_score = split_score(side.lines, latest_line, len);
    for cand in scan_start..latest {
        let cand_line = earliest_line.saturating_add(cand.saturating_sub(earliest));
        let score = split_score(side.lines, cand_line, len);
        if score.is_better_than(best_score) {
            best_score = score;
            best_start = cand;
        }
    }

    if best_start == group_start {
        Some((group_start, group_end))
    } else {
        if let Some(old_run) = edits.get_mut(group_start..group_end) {
            old_run.fill(EditOp::Equal);
        }
        let best_end = best_start.saturating_add(len);
        if let Some(new_run) = edits.get_mut(best_start..best_end) {
            new_run.fill(side.target);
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

fn split_score(lines: &[&str], top_line: usize, len: usize) -> SplitScore {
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
