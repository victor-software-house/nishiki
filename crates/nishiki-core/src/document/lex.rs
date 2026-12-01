//! Incremental lexing and token compaction for a [`Document`].

use super::{Document, DocumentBody, Lexed, Stream, keep_styles};
use crate::Syntax;

/// The garbage tokens below which [`Document`] never packs its token runs.
const COMPACT_FLOOR: usize = 4096;

/// When a long last line is lexed again as it grows.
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

impl DocumentBody {
    /// Packs the token runs once garbage outweighs the tokens in use.
    #[cold]
    #[inline(never)]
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
        keep_styles(
            &mut self.highlighter,
            &self.theme,
            self.body.tokens.get(first_token..).unwrap_or_default(),
        );
        if self
            .body
            .tail
            .lexed
            .is_some_and(|lexed| lexed.start == start)
        {
            self.body.tail.lexed = None;
            self.body.tail.tokens.clear();
        }
        self.body.garbage += entry.token_count;
        if let Some(line) = self.body.lines.get_mut(index) {
            line.first_token = first_token;
            line.token_count = self.body.tokens.len() - first_token;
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
        if let Some(lexed) = self
            .body
            .tail
            .lexed
            .filter(|lexed| lexed.start == start && lexed.from == from)
            && (lexed.len == len || self.body.defers(lexed.len, len))
        {
            if lexed.seen != len {
                self.body.tail.lexed = Some(Lexed { seen: len, ..lexed });
                self.body.mark(index, index + 1);
            }
            return;
        }
        self.body.tail.tokens.clear();
        let mut state = from;
        let text = self.body.text.get(start..start + len).unwrap_or_default();
        let report = self
            .highlighter
            .line(text, &mut state, &mut self.body.tail.tokens);
        keep_styles(&mut self.highlighter, &self.theme, &self.body.tail.tokens);
        #[cfg(feature = "_test-counts")]
        {
            self.body.counts.tail += 1;
            self.body.counts.tail_bytes += len;
        }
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
}
