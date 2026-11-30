//! Incremental lexing and token compaction for a [`Document`].
//!
//! Completed lines are lexed once from their entry state until a line's state
//! matches what it was last lexed from.
//! [`Tail`] bounds how often a long open last line is lexed again.

use super::{Document, Lexed, Stream, keep_styles};

/// The garbage tokens below which [`Document`] never packs its token runs.
/// Past it, a pack runs once garbage outweighs the tokens in use, so packing
/// costs at most one copy of each token it keeps.
const COMPACT_FLOOR: usize = 4096;

/// When a long last line is lexed again as it grows.
///
/// Lexing the last line on every delta costs the square of its length.
/// For a line of 100 KiB written four bytes at a time, that is over a
/// gigabyte of lexing.
///
/// Past `short` bytes, [`Tail::Amortized`] lexes it again only once it has
/// grown by `1 / growth` since its last lexing.
/// Past its first `short` bytes, a line then costs at most `growth + 1`
/// times its length.
///
/// The bytes past the last lexing have no tokens until the next one.
/// Both numbers count bytes, never time, so the same input gives the same
/// tokens on every machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    fn default() -> Tail {
        Tail::Amortized {
            short: 1024,
            growth: 8,
        }
    }
}

/// How far [`Document::lex`] lexes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Until {
    /// Through the line of this index.
    Line(usize),
    /// Through the last line.
    End,
}

impl Document {
    /// Lexes every stale line, in order, through the line `until` names.
    ///
    /// A line last lexed as the last line may then be completed by the
    /// stream.
    /// If its text did not change, it keeps those tokens and is not lexed
    /// again.
    pub fn lex(&mut self, until: Until) {
        let last = match until {
            Until::Line(index) => index,
            Until::End => usize::MAX,
        };
        while self.lexed < self.lines.len() && self.lexed <= last {
            let index = self.lexed;
            let before = self.state_before(index);
            if self
                .lines
                .get(index)
                .is_some_and(|line| line.from == Some(before))
            {
                self.lexed = index + 1;
                continue;
            }
            self.lex_completed(index);
        }
        if self.lexed == self.lines.len() && last >= self.lines.len() {
            self.lex_tail();
        }
        self.compact();
    }

    /// Packs the token runs once garbage outweighs the tokens in use.
    fn compact(&mut self) {
        if self.garbage < COMPACT_FLOOR || self.garbage * 2 < self.tokens.len() {
            return;
        }
        let mut packed = Vec::with_capacity(self.tokens.len() - self.garbage);
        for line in &mut self.lines {
            let run = self
                .tokens
                .get(line.first_token..line.first_token + line.token_count)
                .unwrap_or_default();
            line.first_token = packed.len();
            packed.extend_from_slice(run);
        }
        self.tokens = packed;
        self.garbage = 0;
    }

    /// Lexes the completed line of `index`, the first stale one.
    fn lex_completed(&mut self, index: usize) {
        let Some(&entry) = self.lines.get(index) else {
            return;
        };
        let first_token = self.tokens.len();
        let start = self.start_of(index);
        let from = self.state_before(index);
        let len = entry.end.saturating_sub(start);
        let (state, report) = match self.tail.lexed {
            Some(lexed) if lexed.start == start && lexed.len == len && lexed.from == from => {
                self.tokens.extend_from_slice(&self.tail.tokens);
                (lexed.to, lexed.report)
            }
            Some(_) | None => {
                let mut state = from;
                let text = self.text.get(start..entry.end).unwrap_or_default();
                let report = self.highlighter.line(text, &mut state, &mut self.tokens);
                #[cfg(test)]
                {
                    self.counts.completed += 1;
                }
                (state, report)
            }
        };
        keep_styles(
            &mut self.highlighter,
            &self.theme,
            self.tokens.get(first_token..).unwrap_or_default(),
        );
        if self.tail.lexed.is_some_and(|lexed| lexed.start == start) {
            self.tail.lexed = None;
            self.tail.tokens.clear();
        }
        self.garbage += entry.token_count;
        if let Some(line) = self.lines.get_mut(index) {
            line.first_token = first_token;
            line.token_count = self.tokens.len() - first_token;
            line.from = Some(from);
            line.state = state;
            line.report = report;
        }
        self.lexed = index + 1;
        self.mark(index, index + 1);
    }

    /// Lexes the last line, unless its tokens already match its text.
    fn lex_tail(&mut self) {
        let index = self.lines.len();
        let start = self.start_of(index);
        let len = self.tail_len();
        let from = self.state_before(index);
        if let Some(lexed) = self
            .tail
            .lexed
            .filter(|lexed| lexed.start == start && lexed.from == from)
            && (lexed.len == len || self.defers(lexed.len, len))
        {
            if lexed.seen != len {
                self.tail.lexed = Some(Lexed { seen: len, ..lexed });
                self.mark(index, index + 1);
            }
            return;
        }
        self.tail.tokens.clear();
        let mut state = from;
        let text = self.text.get(start..start + len).unwrap_or_default();
        let report = self
            .highlighter
            .line(text, &mut state, &mut self.tail.tokens);
        keep_styles(&mut self.highlighter, &self.theme, &self.tail.tokens);
        #[cfg(test)]
        {
            self.counts.tail += 1;
            self.counts.tail_bytes += len;
        }
        self.tail.lexed = Some(Lexed {
            start,
            len,
            seen: len,
            from,
            to: state,
            report,
        });
        self.mark(index, index + 1);
    }

    /// Whether the last line, lexed through `lexed` bytes and now `len`
    /// bytes long, waits for more text before it is lexed again.
    fn defers(&self, lexed: usize, len: usize) -> bool {
        match (self.stream, self.tail_rule) {
            (Stream::Finished, Tail::EveryDelta | Tail::Amortized { .. })
            | (Stream::Open, Tail::EveryDelta) => false,
            (Stream::Open, Tail::Amortized { short, growth }) => {
                len > short && lexed < len && (len - lexed).saturating_mul(growth) < lexed
            }
        }
    }
}
