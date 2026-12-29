//! Incremental lexing and token compaction for a [`Document`].

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::{Checkpoint, Document, DocumentBody, Lexed, Stream, record_styles};
use crate::{LineReport, State, Syntax, Token, highlighter::Store};

/// The garbage tokens below which [`Document`] never packs its token runs.
const COMPACT_FLOOR: usize = 4096;

/// Provisional line length in bytes at which mid-line safe checkpoints enable.
const CHECKPOINT_THRESHOLD: usize = 512;

/// Minimum bytes past the current checkpoint before sealing a newer one when
/// the safe separator is not at the very end of the line.
const CHECKPOINT_STRIDE: usize = 16;

/// Bounds for sealing a mid-line checkpoint on the tail line.
#[derive(Clone, Copy)]
struct CheckpointSpan {
    start: usize,
    from: State,
    base_state: State,
    base_offset: usize,
    base_tokens: usize,
    len: usize,
}

/// When a long last line is lexed again as it grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum Tail {
    /// Lex the last line again on every delta.
    EveryDelta,
    /// Lex it again on every delta while it is at most `short` bytes, then
    /// only once it has grown by `1 / growth`.
    /// A `growth` of zero lexes it again only when it ends.
    Amortized {
        /// The length up to which every delta lexes the line again.
        short: usize,
        /// The share of its length a line grows by before it is lexed again.
        growth: usize,
    },
}

impl Default for Tail {
    /// `Tail::Amortized { short: 1024, growth: 8 }`.
    fn default() -> Self {
        Self::Amortized {
            short: 1024,
            growth: 8,
        }
    }
}

/// How far [`Document::lex`] lexes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum Until {
    /// Through the line of this index.
    Line(usize),
    /// Through the last line.
    End,
}

impl DocumentBody {
    /// Copies every live line's token slice into a dense vector and resets
    /// `garbage`.
    pub(super) fn repack_tokens(&mut self) {
        let mut packed = Vec::with_capacity(self.tokens.len().saturating_sub(self.garbage));
        for line in &mut self.lines {
            let run = self
                .tokens
                .get(line.first_token..line.first_token + line.token_count())
                .unwrap_or_default();
            line.first_token = packed.len();
            packed.extend_from_slice(run);
        }
        self.tokens = packed;
        self.garbage = 0;
    }

    /// Packs the token runs once garbage outweighs the tokens in use.
    #[cold]
    #[inline(never)]
    fn compact(&mut self) {
        if self.garbage < COMPACT_FLOOR || self.garbage * 2 < self.tokens.len() {
            return;
        }
        self.repack_tokens();
    }

    fn defers(&self, lexed: usize, len: usize) -> bool {
        match (self.stream, self.tail_rule) {
            (
                Stream::Finished,
                Tail::EveryDelta
                | Tail::Amortized {
                    short: _,
                    growth: _,
                },
            )
            | (Stream::Open, Tail::EveryDelta) => false,
            (Stream::Open, Tail::Amortized { short, growth }) => {
                len > short && lexed < len && (len - lexed).saturating_mul(growth) < lexed
            }
        }
    }
}

impl<S: Syntax> Document<S> {
    /// Lexes every stale line, in order, through the line `until` names.
    pub fn lex(&mut self, until: Until) {
        let last = match until {
            Until::Line(index) => index,
            Until::End => usize::MAX,
        };
        while self.body.lexed < self.body.lines.len() && self.body.lexed <= last {
            let index = self.body.lexed;
            let before = self.body.state_before(index);
            if self
                .body
                .lines
                .get(index)
                .is_some_and(|line| line.lexed_from(before))
            {
                self.body.lexed = index + 1;
                continue;
            }
            self.lex_completed(index);
        }
        if self.body.lexed == self.body.lines.len() && last >= self.body.lines.len() {
            self.lex_tail();
        }
        if self.body.garbage >= COMPACT_FLOOR && self.body.garbage * 2 >= self.body.tokens.len() {
            self.body.compact();
        }
    }

    fn lex_completed(&mut self, index: usize) {
        let Some(&entry) = self.body.lines.get(index) else {
            return;
        };
        let first_token = self.body.tokens.len();
        let start = self.body.start_of(index);
        let from = self.body.state_before(index);
        let len = entry.end.saturating_sub(start);
        let (state, report) = match self.body.tail.lexed {
            Some(lexed) if lexed.start == start && lexed.len == len && lexed.from == from => {
                self.body.tokens.extend_from_slice(&self.body.tail.tokens);
                (lexed.to, lexed.report)
            }
            Some(_) | None => {
                let mut state = from;
                let text = self.body.text.get(start..entry.end).unwrap_or_default();
                let report = self
                    .highlighter
                    .line(text, &mut state, &mut self.body.tokens);
                #[cfg(feature = "_test-counts")]
                {
                    self.body.counts.completed += 1;
                }
                (state, report)
            }
        };
        record_styles(
            &mut self.highlighter,
            &self.theme,
            &mut self.body.emitted_styles,
            &mut self.body.pending_styles,
            self.body.tokens.get(first_token..).unwrap_or_default(),
        );
        if self
            .body
            .tail
            .lexed
            .is_some_and(|lexed| lexed.start == start)
        {
            self.body.tail.lexed = None;
            self.body.tail.checkpoint = None;
            self.body.tail.tokens.clear();
        }
        self.body.garbage += entry.token_count();
        if let Some(line) = self.body.lines.get_mut(index) {
            line.first_token = first_token;
            line.set_token_count(self.body.tokens.len() - first_token);
            line.from = from.0;
            line.state = state;
            line.report = report;
        }
        self.body.lexed = index + 1;
        self.body.mark(index, index + 1);
    }

    fn lex_tail(&mut self) {
        let index = self.body.lines.len();
        let start = self.body.start_of(index);
        let len = self.body.tail_len();
        let from = self.body.state_before(index);
        let over_line_bytes = self
            .highlighter
            .limits()
            .line_bytes
            .is_some_and(|max| len > max);
        let cp = if over_line_bytes {
            None
        } else {
            self.body
                .tail
                .checkpoint
                .filter(|cp| cp.start == start && cp.from == from && cp.offset <= len)
        };
        let cp_offset = cp.map_or(0, |cp| cp.offset);
        if let Some(lexed) = self
            .body
            .tail
            .lexed
            .filter(|lexed| lexed.start == start && lexed.from == from)
            && (lexed.len == len
                || self.body.defers(
                    lexed.len.saturating_sub(cp_offset),
                    len.saturating_sub(cp_offset),
                ))
        {
            if lexed.seen != len {
                self.body.tail.lexed = Some(Lexed { seen: len, ..lexed });
                self.body.mark(index, index + 1);
            }
            return;
        }
        let (base_state, base_offset, base_tokens) = if let Some(cp) = cp {
            (cp.state, cp.offset, cp.token_count)
        } else {
            self.body.tail.checkpoint = None;
            (from, 0, 0)
        };
        self.body.tail.tokens.truncate(base_tokens);
        let mut state = base_state;
        let suffix = self
            .body
            .text
            .get(start + base_offset..start + len)
            .unwrap_or_default();
        let mut report = self
            .highlighter
            .line(suffix, &mut state, &mut self.body.tail.tokens);
        shift_ends(&mut self.body.tail.tokens, base_tokens, base_offset);
        #[cfg(feature = "_test-counts")]
        {
            self.body.counts.tail += 1;
            self.body.counts.tail_bytes += suffix.len();
        }
        if self.body.stream == Stream::Open
            && !over_line_bytes
            && report.is_complete()
            && len >= CHECKPOINT_THRESHOLD
        {
            let span = CheckpointSpan {
                start,
                from,
                base_state,
                base_offset,
                base_tokens,
                len,
            };
            self.maybe_checkpoint(span, &mut state, &mut report);
        }
        record_styles(
            &mut self.highlighter,
            &self.theme,
            &mut self.body.emitted_styles,
            &mut self.body.pending_styles,
            self.body.tail.tokens.get(base_tokens..).unwrap_or_default(),
        );
        self.body.tail.lexed = Some(Lexed {
            start,
            len,
            seen: len,
            from,
            to: state,
            report,
        });
        self.body.mark(index, index + 1);
    }

    fn maybe_checkpoint(
        &mut self,
        span: CheckpointSpan,
        state: &mut State,
        report: &mut LineReport,
    ) {
        let CheckpointSpan {
            start,
            from,
            base_state,
            base_offset,
            base_tokens,
            len,
        } = span;
        match last_safe_checkpoint_offset(
            &self.body.tail.tokens,
            base_tokens,
            self.highlighter.store(),
        ) {
            Some(split_at) if split_at == len && split_at > base_offset => {
                self.body.tail.checkpoint = Some(Checkpoint {
                    start,
                    from,
                    offset: len,
                    state: *state,
                    token_count: self.body.tail.tokens.len(),
                });
            }
            Some(split_at)
                if split_at > base_offset && split_at - base_offset >= CHECKPOINT_STRIDE =>
            {
                self.body.tail.tokens.truncate(base_tokens);
                let mut cp_state = base_state;
                let cp_text = self
                    .body
                    .text
                    .get(start + base_offset..start + split_at)
                    .unwrap_or_default();
                let cp_report =
                    self.highlighter
                        .line(cp_text, &mut cp_state, &mut self.body.tail.tokens);
                shift_ends(&mut self.body.tail.tokens, base_tokens, base_offset);
                let cp_tokens = self.body.tail.tokens.len();
                if cp_report.is_complete() {
                    self.body.tail.checkpoint = Some(Checkpoint {
                        start,
                        from,
                        offset: split_at,
                        state: cp_state,
                        token_count: cp_tokens,
                    });
                }
                let mut tail_state = cp_state;
                let rem_text = self
                    .body
                    .text
                    .get(start + split_at..start + len)
                    .unwrap_or_default();
                let rem_report =
                    self.highlighter
                        .line(rem_text, &mut tail_state, &mut self.body.tail.tokens);
                shift_ends(&mut self.body.tail.tokens, cp_tokens, split_at);
                #[cfg(feature = "_test-counts")]
                {
                    self.body.counts.tail_bytes += cp_text.len() + rem_text.len();
                }
                *state = tail_state;
                report.merge(cp_report);
                report.merge(rem_report);
            }
            _ => {}
        }
    }
}

/// Shifts token end offsets from `from_index` onward by `offset`.
#[inline]
fn shift_ends(tokens: &mut [Token], from_index: usize, offset: usize) {
    if offset == 0 {
        return;
    }
    for token in tokens.get_mut(from_index..).unwrap_or_default() {
        token.set_end(token.end() + offset);
    }
}

/// Returns the end byte of the last lookbehind-free JSON separator token at or
/// after `base_tokens`, if this line belongs to a standalone JSON syntax.
fn last_safe_checkpoint_offset(
    all_tokens: &[Token],
    base_tokens: usize,
    store: &Store,
) -> Option<usize> {
    let first = all_tokens.first()?;
    let root = store.scopes(first.stack()).last()?;
    if !matches!(
        root,
        "source.json" | "source.json.comments" | "source.json.lines"
    ) {
        return None;
    }
    for token in all_tokens.get(base_tokens..)?.iter().rev() {
        let Some(innermost) = store.scopes(token.stack()).next() else {
            continue;
        };
        if matches!(
            innermost,
            "punctuation.separator.array.json"
                | "punctuation.separator.array.json.comments"
                | "punctuation.separator.array.json.lines"
                | "punctuation.separator.dictionary.pair.json"
                | "punctuation.separator.dictionary.pair.json.comments"
                | "punctuation.separator.dictionary.pair.json.lines"
        ) {
            return Some(token.end());
        }
    }
    None
}
