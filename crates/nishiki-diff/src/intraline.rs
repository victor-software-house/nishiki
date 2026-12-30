//! Word-level and char-level intraline diff highlighting.

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

use crate::{
    bitparallel::bitparallel_lcs,
    hunk::{ByteSpan, DiffLine, EditOp},
    intern::LineInterner,
    myers::{MyersScratch, diff_myers_with_scratch},
    options::{IntralineMode, WhitespaceMode},
    pairing::pair_block_lines,
};

const INTRALINE_MAX_EDIT_DISTANCE: usize = 512;

#[derive(Default)]
struct IntralineScratch {
    old_tokens: Vec<ByteSpan>,
    new_tokens: Vec<ByteSpan>,
    old_ids: Vec<u32>,
    new_ids: Vec<u32>,
    ops: Vec<EditOp>,
    myers: MyersScratch,
}

/// Computes exact changed byte spans for a paired deleted and inserted line.
#[must_use]
fn compute_intraline_spans(
    old_line: &str,
    new_line: &str,
    mode: IntralineMode,
    max_line_bytes: usize,
    scratch: &mut IntralineScratch,
) -> (Vec<ByteSpan>, Vec<ByteSpan>) {
    if mode == IntralineMode::Off
        || old_line.len() > max_line_bytes
        || new_line.len() > max_line_bytes
    {
        return (Vec::new(), Vec::new());
    }

    scratch.old_tokens.clear();
    scratch.new_tokens.clear();
    tokenize_into(old_line, mode, &mut scratch.old_tokens);
    tokenize_into(new_line, mode, &mut scratch.new_tokens);

    let (old_mid, new_mid) =
        trim_common_tokens(old_line, new_line, &scratch.old_tokens, &scratch.new_tokens);

    match (old_mid.is_empty(), new_mid.is_empty()) {
        (true, true) => return (Vec::new(), Vec::new()),
        (true, false) => return (Vec::new(), coalesce_all(new_mid)),
        (false, true) => return (coalesce_all(old_mid), Vec::new()),
        (false, false) => {}
    }

    let mut interner =
        LineInterner::with_capacity(WhitespaceMode::Exact, old_mid.len().max(new_mid.len()));
    scratch.old_ids.clear();
    for span in old_mid {
        scratch
            .old_ids
            .push(interner.intern(old_line.get(span.start..span.end).unwrap_or_default()));
    }
    scratch.new_ids.clear();
    for span in new_mid {
        scratch
            .new_ids
            .push(interner.intern(new_line.get(span.start..span.end).unwrap_or_default()));
    }

    scratch.ops.clear();
    if !bitparallel_lcs(&scratch.old_ids, &scratch.new_ids, &mut scratch.ops) {
        diff_myers_with_scratch(
            &scratch.old_ids,
            &scratch.new_ids,
            INTRALINE_MAX_EDIT_DISTANCE,
            &mut scratch.myers,
            &mut scratch.ops,
        );
    }

    collect_changed_spans(&scratch.ops, old_mid, new_mid)
}

fn trim_common_tokens<'a>(
    old_line: &str,
    new_line: &str,
    old_tokens: &'a [ByteSpan],
    new_tokens: &'a [ByteSpan],
) -> (&'a [ByteSpan], &'a [ByteSpan]) {
    let prefix = old_tokens
        .iter()
        .zip(new_tokens.iter())
        .take_while(|(a, b)| old_line.get(a.start..a.end) == new_line.get(b.start..b.end))
        .count();
    let old_rem = old_tokens.get(prefix..).unwrap_or_default();
    let new_rem = new_tokens.get(prefix..).unwrap_or_default();
    let suffix = old_rem
        .iter()
        .rev()
        .zip(new_rem.iter().rev())
        .take_while(|(a, b)| old_line.get(a.start..a.end) == new_line.get(b.start..b.end))
        .count();
    let old_mid = old_rem
        .get(..old_rem.len().saturating_sub(suffix))
        .unwrap_or_default();
    let new_mid = new_rem
        .get(..new_rem.len().saturating_sub(suffix))
        .unwrap_or_default();
    (old_mid, new_mid)
}

fn coalesce_all(tokens: &[ByteSpan]) -> Vec<ByteSpan> {
    let mut spans = Vec::new();
    for &span in tokens {
        push_coalesced(&mut spans, span);
    }
    spans
}

fn collect_changed_spans(
    ops: &[EditOp],
    old_mid: &[ByteSpan],
    new_mid: &[ByteSpan],
) -> (Vec<ByteSpan>, Vec<ByteSpan>) {
    let mut old_spans = Vec::new();
    let mut new_spans = Vec::new();
    let mut old_pos = 0;
    let mut new_pos = 0;

    for &op in ops {
        match op {
            EditOp::Equal => {
                old_pos += 1;
                new_pos += 1;
            }
            EditOp::Delete => {
                if let Some(&span) = old_mid.get(old_pos) {
                    push_coalesced(&mut old_spans, span);
                }
                old_pos += 1;
            }
            EditOp::Insert => {
                if let Some(&span) = new_mid.get(new_pos) {
                    push_coalesced(&mut new_spans, span);
                }
                new_pos += 1;
            }
        }
    }

    (old_spans, new_spans)
}

/// Populates `highlights` on paired delete/insert runs in `lines`, scanning
/// the compact `edits` slice to skip unchanged lines quickly.
pub(crate) fn apply_intraline_highlights(
    edits: &[EditOp],
    lines: &mut [DiffLine],
    mode: IntralineMode,
    max_line_bytes: usize,
) {
    if mode == IntralineMode::Off {
        return;
    }

    let mut scratch = IntralineScratch::default();
    let mut idx = 0;
    let len = edits.len().min(lines.len());
    while idx < len {
        let del_start = idx;
        while idx < len && edits.get(idx) == Some(&EditOp::Delete) {
            idx += 1;
        }
        let del_end = idx;
        let ins_start = idx;
        while idx < len && edits.get(idx) == Some(&EditOp::Insert) {
            idx += 1;
        }
        let ins_end = idx;

        let del_count = del_end.saturating_sub(del_start);
        let ins_count = ins_end.saturating_sub(ins_start);
        if del_count == 1 && ins_count == 1 {
            highlight_pair(
                lines,
                del_start,
                ins_start,
                mode,
                max_line_bytes,
                &mut scratch,
            );
        } else if del_count > 0 && ins_count > 0 {
            let removed: Vec<&str> = lines
                .get(del_start..del_end)
                .unwrap_or_default()
                .iter()
                .map(
                    |l| {
                        if l.text.len() > max_line_bytes { "" } else { l.text.as_str() }
                    },
                )
                .collect();
            let added: Vec<&str> = lines
                .get(ins_start..ins_end)
                .unwrap_or_default()
                .iter()
                .map(
                    |l| {
                        if l.text.len() > max_line_bytes { "" } else { l.text.as_str() }
                    },
                )
                .collect();
            for (rem_off, add_off) in pair_block_lines(&removed, &added) {
                highlight_pair(
                    lines,
                    del_start.saturating_add(rem_off),
                    ins_start.saturating_add(add_off),
                    mode,
                    max_line_bytes,
                    &mut scratch,
                );
            }
        }

        if del_start == ins_end {
            idx += 1;
        }
    }
}

fn highlight_pair(
    lines: &mut [DiffLine],
    del_idx: usize,
    ins_idx: usize,
    mode: IntralineMode,
    max_line_bytes: usize,
    scratch: &mut IntralineScratch,
) {
    let Some((old_text, new_text)) = lines
        .get(del_idx)
        .zip(lines.get(ins_idx))
        .map(|(d, i)| (d.text.as_str(), i.text.as_str()))
    else {
        return;
    };
    let (old_spans, new_spans) =
        compute_intraline_spans(old_text, new_text, mode, max_line_bytes, scratch);
    if let Some(del_line) = lines.get_mut(del_idx) {
        del_line.highlights = old_spans;
    }
    if let Some(ins_line) = lines.get_mut(ins_idx) {
        ins_line.highlights = new_spans;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TokenClass {
    Word,
    Space,
    Punct,
}

#[inline]
fn classify_char(ch: char) -> TokenClass {
    if ch.is_alphanumeric() || ch == '_' {
        TokenClass::Word
    } else if ch == ' ' || ch == '\t' {
        TokenClass::Space
    } else {
        TokenClass::Punct
    }
}

fn tokenize_into(line: &str, mode: IntralineMode, spans: &mut Vec<ByteSpan>) {
    match mode {
        IntralineMode::Off => {}
        IntralineMode::Char => {
            spans.extend(
                line.char_indices()
                    .map(|(start, ch)| ByteSpan::new(start, start.saturating_add(ch.len_utf8()))),
            );
        }
        IntralineMode::Word => tokenize_words_into(line, spans),
    }
}

fn tokenize_words_into(line: &str, spans: &mut Vec<ByteSpan>) {
    let mut current: Option<(usize, usize, TokenClass)> = None;

    for (start, ch) in line.char_indices() {
        let end = start.saturating_add(ch.len_utf8());
        let class = classify_char(ch);
        match current {
            Some((run_start, _, run_class)) if run_class == class && class != TokenClass::Punct => {
                current = Some((run_start, end, run_class));
            }
            Some((run_start, run_end, _)) => {
                spans.push(ByteSpan::new(run_start, run_end));
                current = Some((start, end, class));
            }
            None => {
                current = Some((start, end, class));
            }
        }
    }

    if let Some((run_start, run_end, _)) = current {
        spans.push(ByteSpan::new(run_start, run_end));
    }
}

#[inline]
fn push_coalesced(spans: &mut Vec<ByteSpan>, span: ByteSpan) {
    if !span.is_empty() {
        if let Some(last) = spans.last_mut()
            && last.end == span.start
        {
            last.end = span.end;
        } else {
            spans.push(span);
        }
    }
}
