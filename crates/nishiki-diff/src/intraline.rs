//! Word-level and char-level intraline diff highlighting.

use crate::{
    hunk::{ByteSpan, DiffLine, EditOp},
    intern::LineInterner,
    myers::diff_myers,
    options::{IntralineMode, WhitespaceMode},
};

const INTRALINE_MAX_EDIT_DISTANCE: usize = 512;

/// Computes exact changed byte spans for a paired deleted and inserted line.
#[must_use]
pub(crate) fn compute_intraline_spans(
    old_line: &str,
    new_line: &str,
    mode: IntralineMode,
    max_line_bytes: usize,
) -> (Vec<ByteSpan>, Vec<ByteSpan>) {
    if mode == IntralineMode::Off
        || old_line.len() > max_line_bytes
        || new_line.len() > max_line_bytes
    {
        return (Vec::new(), Vec::new());
    }

    let old_tokens = tokenize(old_line, mode);
    let new_tokens = tokenize(new_line, mode);

    let mut interner = LineInterner::with_capacity(
        WhitespaceMode::Exact,
        old_tokens.len().saturating_add(new_tokens.len()),
    );
    let old_ids: Vec<u32> = old_tokens
        .iter()
        .map(|span| interner.intern(old_line.get(span.start..span.end).unwrap_or_default()))
        .collect();
    let new_ids: Vec<u32> = new_tokens
        .iter()
        .map(|span| interner.intern(new_line.get(span.start..span.end).unwrap_or_default()))
        .collect();

    let mut ops = Vec::with_capacity(old_ids.len().saturating_add(new_ids.len()));
    diff_myers(&old_ids, &new_ids, INTRALINE_MAX_EDIT_DISTANCE, &mut ops);

    let mut old_spans = Vec::new();
    let mut new_spans = Vec::new();
    let mut old_pos = 0;
    let mut new_pos = 0;

    for op in ops {
        match op {
            EditOp::Equal => {
                old_pos += 1;
                new_pos += 1;
            }
            EditOp::Delete => {
                if let Some(&span) = old_tokens.get(old_pos) {
                    push_coalesced(&mut old_spans, span);
                }
                old_pos += 1;
            }
            EditOp::Insert => {
                if let Some(&span) = new_tokens.get(new_pos) {
                    push_coalesced(&mut new_spans, span);
                }
                new_pos += 1;
            }
        }
    }

    (old_spans, new_spans)
}

/// Populates `highlights` on paired delete/insert runs in `lines`.
pub(crate) fn apply_intraline_highlights(
    lines: &mut [DiffLine],
    mode: IntralineMode,
    max_line_bytes: usize,
) {
    if mode == IntralineMode::Off {
        return;
    }

    let mut idx = 0;
    while idx < lines.len() {
        let del_start = idx;
        while lines.get(idx).is_some_and(|l| l.op == EditOp::Delete) {
            idx += 1;
        }
        let del_end = idx;
        let ins_start = idx;
        while lines.get(idx).is_some_and(|l| l.op == EditOp::Insert) {
            idx += 1;
        }
        let ins_end = idx;

        let pair_count = del_end
            .saturating_sub(del_start)
            .min(ins_end.saturating_sub(ins_start));
        for offset in 0..pair_count {
            let del_idx = del_start.saturating_add(offset);
            let ins_idx = ins_start.saturating_add(offset);
            let Some((old_text, new_text)) = lines
                .get(del_idx)
                .zip(lines.get(ins_idx))
                .map(|(d, i)| (d.text.as_str(), i.text.as_str()))
            else {
                continue;
            };
            let (old_spans, new_spans) =
                compute_intraline_spans(old_text, new_text, mode, max_line_bytes);
            if let Some(del_line) = lines.get_mut(del_idx) {
                del_line.highlights = old_spans;
            }
            if let Some(ins_line) = lines.get_mut(ins_idx) {
                ins_line.highlights = new_spans;
            }
        }

        if del_start == ins_end {
            idx += 1;
        }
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

fn tokenize(line: &str, mode: IntralineMode) -> Vec<ByteSpan> {
    match mode {
        IntralineMode::Off => Vec::new(),
        IntralineMode::Char => line
            .char_indices()
            .map(|(start, ch)| ByteSpan::new(start, start.saturating_add(ch.len_utf8())))
            .collect(),
        IntralineMode::Word => tokenize_words(line),
    }
}

fn tokenize_words(line: &str) -> Vec<ByteSpan> {
    let mut spans = Vec::new();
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

    spans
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
