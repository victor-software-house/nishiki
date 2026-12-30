//! Packed line diffing, intraline spans, moved blocks, and unified diff
//! formatting.

use nishiki::diff::{
    DiffAlgorithm, DiffLine, DiffOptions, DiffResult, EditOp, HunkSlider, IntralineMode,
    MoveDetection, WhitespaceMode, diff_lines as compute_diff_lines,
};
#[cfg(feature = "highlight")]
use nishiki::{
    Highlighter, Limit, State, Syntax, Token,
    diff::{ByteSpan, apply_intraline_with_tokens},
};

use crate::{DIFF_LINE_STRIDE, state::SdkEngine};
#[cfg(feature = "highlight")]
use crate::{NOT_FOUND, state::CachedHighlighter};

/// Bitmask for diff algorithm bits (`0..2`).
pub const DIFF_FLAG_ALGORITHM_MASK: u32 = 0b11;

/// Flag value selecting [`DiffAlgorithm::Patience`].
pub const DIFF_FLAG_ALGORITHM_PATIENCE: u32 = 1;

/// Flag value selecting [`DiffAlgorithm::Myers`].
pub const DIFF_FLAG_ALGORITHM_MYERS: u32 = 2;

/// Flag value selecting [`DiffAlgorithm::Wu`].
pub const DIFF_FLAG_ALGORITHM_WU: u32 = 3;

/// Bitmask for intraline highlight bits (`2..4`).
pub const DIFF_FLAG_INTRALINE_MASK: u32 = 0b11 << 2;

/// Flag value selecting [`IntralineMode::Char`].
pub const DIFF_FLAG_INTRALINE_CHAR: u32 = 1 << 2;

/// Flag value selecting [`IntralineMode::Off`].
pub const DIFF_FLAG_INTRALINE_OFF: u32 = 2 << 2;

/// Bitmask for whitespace handling bits (`4..6`).
pub const DIFF_FLAG_WHITESPACE_MASK: u32 = 0b11 << 4;

/// Flag value selecting [`WhitespaceMode::IgnoreTrailing`].
pub const DIFF_FLAG_WHITESPACE_TRAILING: u32 = 1 << 4;

/// Flag value selecting [`WhitespaceMode::IgnoreAll`].
pub const DIFF_FLAG_WHITESPACE_ALL: u32 = 2 << 4;

/// Flag bit disabling the indent-aware hunk slider (`1 << 6`).
pub const DIFF_FLAG_DISABLE_SLIDER: u32 = 1 << 6;

/// Flag bit enabling exact block-move detection with `min_lines = 3`
/// (`1 << 7`).
pub const DIFF_FLAG_ENABLE_MOVES: u32 = 1 << 7;

/// Flag bit opting into packed per-side EOF missing-newline flags in word 0
/// (`DIFF_LINE_FLAG_OLD_MISSING_NEWLINE` and
/// `DIFF_LINE_FLAG_NEW_MISSING_NEWLINE`, `1 << 8`).
///
/// When unset, word 0 stores only the bare `EditOp` code (`0..=2`), keeping
/// callers that decode word 0 without [`DIFF_LINE_OP_MASK`] compatible.
pub const DIFF_FLAG_INCLUDE_EOF_FLAGS: u32 = 1 << 8;

/// Bitmask extracting the `EditOp` code (`0` = Equal, `1` = Delete,
/// `2` = Insert) from word 0 of each packed diff line record.
pub const DIFF_LINE_OP_MASK: u32 = 0b11;

/// Flag bit in word 0 of a packed diff line record indicating the final line
/// lacked a trailing `\n` in the old input (`1 << 2`).
pub const DIFF_LINE_FLAG_OLD_MISSING_NEWLINE: u32 = 1 << 2;

/// Flag bit in word 0 of a packed diff line record indicating the final line
/// lacked a trailing `\n` in the new input (`1 << 3`).
pub const DIFF_LINE_FLAG_NEW_MISSING_NEWLINE: u32 = 1 << 3;

#[inline]
fn to_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn decode_options(flags: u32, context_lines: u32) -> DiffOptions {
    let algorithm = match flags & DIFF_FLAG_ALGORITHM_MASK {
        DIFF_FLAG_ALGORITHM_PATIENCE => DiffAlgorithm::Patience,
        DIFF_FLAG_ALGORITHM_MYERS => DiffAlgorithm::Myers,
        DIFF_FLAG_ALGORITHM_WU => DiffAlgorithm::Wu,
        _ => DiffAlgorithm::Histogram,
    };
    let intraline = match flags & DIFF_FLAG_INTRALINE_MASK {
        DIFF_FLAG_INTRALINE_CHAR => IntralineMode::Char,
        DIFF_FLAG_INTRALINE_OFF => IntralineMode::Off,
        _ => IntralineMode::Word,
    };
    let whitespace = match flags & DIFF_FLAG_WHITESPACE_MASK {
        DIFF_FLAG_WHITESPACE_TRAILING => WhitespaceMode::IgnoreTrailing,
        DIFF_FLAG_WHITESPACE_ALL => WhitespaceMode::IgnoreAll,
        _ => WhitespaceMode::Exact,
    };
    let slider = if flags & DIFF_FLAG_DISABLE_SLIDER != 0 {
        HunkSlider::Disabled
    } else {
        HunkSlider::Enabled
    };
    let move_detection = if flags & DIFF_FLAG_ENABLE_MOVES != 0 {
        MoveDetection::Exact { min_lines: 3 }
    } else {
        MoveDetection::Off
    };
    let context = usize::try_from(context_lines).unwrap_or(3);
    DiffOptions::new()
        .with_algorithm(algorithm)
        .with_intraline(intraline)
        .with_whitespace(whitespace)
        .with_slider(slider)
        .with_move_detection(move_detection)
        .with_context_lines(context)
}

/// Collects `(byte_start, byte_len)` for each line of `text`, matching
/// `nishiki-diff`'s line splitting (stripping only `\n` and preserving `\r`).
fn collect_line_spans(text: &str) -> Vec<(u32, u32)> {
    if text.is_empty() {
        return Vec::new();
    }
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut start = 0_usize;

    for (idx, &byte) in bytes.iter().enumerate() {
        if byte == b'\n' {
            spans.push((to_u32(start), to_u32(idx.saturating_sub(start))));
            start = idx + 1;
        }
    }

    if start < bytes.len() {
        spans.push((to_u32(start), to_u32(bytes.len().saturating_sub(start))));
    }

    spans
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EofFlags {
    Omit,
    Include,
}

impl EofFlags {
    const fn from_flags(flags: u32) -> Self {
        if flags & DIFF_FLAG_INCLUDE_EOF_FLAGS != 0 {
            Self::Include
        } else {
            Self::Omit
        }
    }
}

const fn encode_op_word(line: &DiffLine, eof_flags: EofFlags) -> u32 {
    let op_code = match line.op {
        EditOp::Equal => 0,
        EditOp::Delete => 1,
        EditOp::Insert | _ => 2,
    };
    match eof_flags {
        EofFlags::Omit => op_code,
        EofFlags::Include => {
            let old_flag =
                if line.old_missing_newline { DIFF_LINE_FLAG_OLD_MISSING_NEWLINE } else { 0 };
            let new_flag =
                if line.new_missing_newline { DIFF_LINE_FLAG_NEW_MISSING_NEWLINE } else { 0 };
            op_code | old_flag | new_flag
        }
    }
}

#[cfg(feature = "highlight")]
fn push_trimmed_token_spans(
    line_text: &str,
    tok_start: usize,
    tok_end: usize,
    out: &mut Vec<ByteSpan>,
) {
    let tok_text = line_text.get(tok_start..tok_end).unwrap_or_default();
    let bytes = tok_text.as_bytes();
    let lead_ws = bytes
        .iter()
        .take_while(|&&b| b == b' ' || b == b'\t')
        .count();
    if lead_ws == bytes.len() {
        out.push(ByteSpan::new(tok_start, tok_end));
        return;
    }
    let trail_ws = bytes
        .iter()
        .rev()
        .take_while(|&&b| b == b' ' || b == b'\t')
        .count();
    if lead_ws > 0 {
        out.push(ByteSpan::new(tok_start, tok_start.saturating_add(lead_ws)));
    }
    let core_start = tok_start.saturating_add(lead_ws);
    let core_end = tok_end.saturating_sub(trail_ws);
    if core_start < core_end {
        out.push(ByteSpan::new(core_start, core_end));
    }
    if trail_ws > 0 {
        out.push(ByteSpan::new(core_end, tok_end));
    }
}

#[cfg(feature = "highlight")]
fn collect_syntax_spans<S: Syntax>(
    highlighter: &mut Highlighter<S>,
    text: &str,
    line_spans: &[(u32, u32)],
    line_tokens: &mut Vec<Token>,
) -> Vec<Vec<ByteSpan>> {
    let mut per_line = Vec::with_capacity(line_spans.len());
    let mut state = State::default();
    let mut arena_exhausted = false;

    for &(start_u32, len_u32) in line_spans {
        let start = usize::try_from(start_u32).unwrap_or(0);
        let len = usize::try_from(len_u32).unwrap_or(0);
        let line_text = text
            .get(start..start.saturating_add(len))
            .unwrap_or_default();
        line_tokens.clear();
        let report = highlighter.line(line_text, &mut state, line_tokens);
        arena_exhausted |= report.reached(Limit::Nodes) || report.reached(Limit::EndPatterns);

        let mut spans = Vec::with_capacity(line_tokens.len());
        let mut tok_start = 0_usize;
        for token in line_tokens.iter() {
            let tok_end = token.end().min(line_text.len());
            if tok_end > tok_start {
                push_trimmed_token_spans(line_text, tok_start, tok_end, &mut spans);
            }
            tok_start = tok_end;
        }
        per_line.push(spans);
    }

    if arena_exhausted {
        *highlighter = Highlighter::with_lexer(highlighter.lexer(), highlighter.limits());
    }

    per_line
}

#[cfg(feature = "highlight")]
fn sync_hunk_highlights(result: &mut DiffResult) {
    let mut search_from = 0_usize;
    for hunk in &result.hunks {
        if let Some(first) = hunk.lines.first() {
            let mut idx = search_from;
            while let Some(candidate) = result.lines.get(idx) {
                if candidate.op == first.op
                    && candidate.old_line == first.old_line
                    && candidate.new_line == first.new_line
                {
                    break;
                }
                idx += 1;
            }
            for (offset, hunk_line) in hunk.lines.iter().enumerate() {
                if let Some(dst) = result.lines.get_mut(idx.saturating_add(offset))
                    && !hunk_line.highlights.is_empty()
                {
                    dst.highlights.clone_from(&hunk_line.highlights);
                }
            }
            search_from = idx.saturating_add(hunk.lines.len());
        }
    }
}

impl SdkEngine {
    /// Computes a packed line diff between `old` and `new`.
    ///
    /// Populates `diff_lines_buf`, `diff_hunks_buf`, `diff_spans_buf`,
    /// `diff_moves_buf`, and `diff_stats`, returning the total line count.
    pub fn diff_lines(&mut self, old: &str, new: &str, flags: u32, context_lines: u32) -> usize {
        let options = decode_options(flags, context_lines);
        let result = compute_diff_lines(old, new, &options);
        self.pack_diff_result(old, new, &result, EofFlags::from_flags(flags))
    }

    /// Computes a packed line diff between `old` and `new`, snapping intraline
    /// highlights to syntax token boundaries produced by `lang_id`.
    ///
    /// Falls back to standard intraline highlighting when `lang_id` is
    /// [`NOT_FOUND`] or cannot be loaded, or when `DIFF_FLAG_INTRALINE_OFF` is
    /// set in `flags`.
    #[cfg(feature = "highlight")]
    pub fn diff_lines_with_lang(
        &mut self,
        old: &str,
        new: &str,
        lang_id: u32,
        flags: u32,
        context_lines: u32,
    ) -> usize {
        let eof_flags = EofFlags::from_flags(flags);
        let options = decode_options(flags, context_lines);
        if options.intraline == IntralineMode::Off
            || lang_id == NOT_FOUND
            || !self.ensure_highlighter(lang_id)
        {
            let result = compute_diff_lines(old, new, &options);
            return self.pack_diff_result(old, new, &result, eof_flags);
        }

        let max_line_bytes = options.max_intraline_line_bytes;
        let base_options = options.with_intraline(IntralineMode::Off);
        let mut result = compute_diff_lines(old, new, &base_options);
        let old_tokens = self.lex_line_token_spans(lang_id, old);
        let new_tokens = self.lex_line_token_spans(lang_id, new);

        apply_intraline_with_tokens(
            &mut result.hunks,
            max_line_bytes,
            |line_no, _| {
                line_no
                    .checked_sub(1)
                    .and_then(|idx| old_tokens.get(idx))
                    .cloned()
                    .unwrap_or_default()
            },
            |line_no, _| {
                line_no
                    .checked_sub(1)
                    .and_then(|idx| new_tokens.get(idx))
                    .cloned()
                    .unwrap_or_default()
            },
        );
        sync_hunk_highlights(&mut result);
        self.pack_diff_result(old, new, &result, eof_flags)
    }

    #[cfg(feature = "highlight")]
    fn lex_line_token_spans(&mut self, lang_id: u32, text: &str) -> Vec<Vec<ByteSpan>> {
        let line_spans = collect_line_spans(text);
        match self.highlight.highlighters.get_mut(&lang_id) {
            Some(CachedHighlighter::Compiled(hl)) => {
                collect_syntax_spans(hl, text, &line_spans, &mut self.highlight.line_tokens)
            }
            Some(CachedHighlighter::Grammar(hl)) => {
                collect_syntax_spans(hl, text, &line_spans, &mut self.highlight.line_tokens)
            }
            None => Vec::new(),
        }
    }

    fn pack_diff_result(
        &mut self,
        old: &str,
        new: &str,
        result: &DiffResult,
        eof_flags: EofFlags,
    ) -> usize {
        let old_spans = collect_line_spans(old);
        let new_spans = collect_line_spans(new);

        self.diff.lines.clear();
        self.diff.hunks.clear();
        self.diff.spans.clear();
        self.diff.moves.clear();

        self.diff
            .lines
            .reserve(result.lines.len().saturating_mul(DIFF_LINE_STRIDE));

        for line in &result.lines {
            let op_word = encode_op_word(line, eof_flags);
            let old_line = line.old_line.map_or(0, to_u32);
            let new_line = line.new_line.map_or(0, to_u32);
            let (byte_start, byte_len, old_byte_start, old_byte_len) = match line.op {
                EditOp::Delete => {
                    let (start, len) = line
                        .old_line
                        .and_then(|n| n.checked_sub(1))
                        .and_then(|idx| old_spans.get(idx).copied())
                        .unwrap_or_else(|| (0, to_u32(line.text.len())));
                    (start, len, 0, 0)
                }
                EditOp::Equal => {
                    let (new_start, new_len) = line
                        .new_line
                        .and_then(|n| n.checked_sub(1))
                        .and_then(|idx| new_spans.get(idx).copied())
                        .unwrap_or_else(|| (0, to_u32(line.text.len())));
                    let (old_start, old_len) = line
                        .old_line
                        .and_then(|n| n.checked_sub(1))
                        .and_then(|idx| old_spans.get(idx).copied())
                        .unwrap_or((new_start, new_len));
                    (new_start, new_len, old_start, old_len)
                }
                EditOp::Insert | _ => {
                    let (start, len) = line
                        .new_line
                        .and_then(|n| n.checked_sub(1))
                        .and_then(|idx| new_spans.get(idx).copied())
                        .unwrap_or_else(|| (0, to_u32(line.text.len())));
                    (start, len, 0, 0)
                }
            };
            let span_start_idx = to_u32(self.diff.spans.len() / 2);
            let span_count = to_u32(line.highlights.len());
            for span in &line.highlights {
                self.diff.spans.push(to_u32(span.start));
                self.diff.spans.push(to_u32(span.end));
            }
            self.diff.lines.extend([
                op_word,
                old_line,
                new_line,
                byte_start,
                byte_len,
                span_start_idx,
                span_count,
                old_byte_start,
                old_byte_len,
            ]);
        }

        let mut search_from = 0_usize;
        for hunk in &result.hunks {
            let mut line_start_idx = search_from;
            if let Some(first) = hunk.lines.first() {
                while let Some(candidate) = result.lines.get(line_start_idx) {
                    if candidate.op == first.op
                        && candidate.old_line == first.old_line
                        && candidate.new_line == first.new_line
                    {
                        break;
                    }
                    line_start_idx += 1;
                }
                search_from = line_start_idx.saturating_add(hunk.lines.len());
            }
            self.diff.hunks.extend([
                to_u32(hunk.old_start),
                to_u32(hunk.old_count),
                to_u32(hunk.new_start),
                to_u32(hunk.new_count),
                to_u32(line_start_idx),
                to_u32(hunk.lines.len()),
            ]);
        }

        for moved in &result.moves {
            self.diff.moves.push(to_u32(moved.old_start));
            self.diff.moves.push(to_u32(moved.new_start));
            self.diff.moves.push(to_u32(moved.line_count));
        }

        self.diff.stats = [
            to_u32(result.stats.additions),
            to_u32(result.stats.deletions),
            to_u32(result.stats.unchanged),
            to_u32(result.hunks.len()),
        ];

        result.lines.len()
    }

    /// Computes a unified diff between `old` and `new` and writes UTF-8 output
    /// into [`Self::output_bytes`].
    ///
    /// Returns the UTF-8 byte length written.
    pub fn diff_unified(&mut self, old: &str, new: &str, flags: u32, context_lines: u32) -> usize {
        let options = decode_options(flags, context_lines);
        let result = compute_diff_lines(old, new, &options);
        let unified = result.to_unified_string("a", "b");
        self.output_bytes.clear();
        self.output_bytes.extend_from_slice(unified.as_bytes());
        self.output_bytes.len()
    }
}
