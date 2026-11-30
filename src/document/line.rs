//! Read-only line views and token freshness for a [`Document`].
//!
//! [`Document::line`] returns a [`DocumentLine`] with the line's text, tokens,
//! [`Freshness`], limit report and cached styles.

use super::{Document, Stream};
use crate::{Highlighter, LineReport, Style, Theme, Token};

/// How final a line's tokens are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Freshness {
    /// Lexed from the exact state before it: final unless an edit reaches it.
    Exact,
    /// The last line of an open document, lexed as if it ended there.
    /// Its last token may still change as text arrives, so a renderer can
    /// show the bytes from `stable` in the default colour.
    /// Under [`Tail::Amortized`](crate::Tail::Amortized), the tokens of a long
    /// line may cover only part of it.
    Provisional {
        /// The byte where the line's last token starts.
        stable: usize,
    },
    /// Not lexed since its text changed.
    /// Its tokens, if any, are the ones it had and may cover only part of it.
    Stale,
}

/// One line of a [`Document`]: its text, its tokens and how final they are.
#[derive(Clone, Copy, Debug)]
pub struct DocumentLine<'a> {
    text: &'a str,
    tokens: &'a [Token],
    freshness: Freshness,
    report: LineReport,
    highlighter: &'a Highlighter,
    theme: &'a Theme,
}

impl<'a> DocumentLine<'a> {
    /// The line's text, without its line ending.
    #[must_use]
    pub fn text(&self) -> &'a str {
        self.text
    }

    /// The line's tokens, whose ends are byte offsets in
    /// [`DocumentLine::text`].
    #[must_use]
    pub fn tokens(&self) -> &'a [Token] {
        self.tokens
    }

    /// How final the tokens are.
    #[must_use]
    pub fn freshness(&self) -> Freshness {
        self.freshness
    }

    /// The limits lexing the line reached.
    pub fn report(&self) -> LineReport {
        self.report
    }

    /// Each token's end, a byte offset in [`DocumentLine::text`], and the
    /// style the document's theme gives it.
    ///
    /// [`Document::lex`] keeps the style of each stack it lexes, so a token
    /// costs one lookup.
    /// A token it has not styled, such as one a stale line kept, is styled from
    /// its scopes.
    /// Either way the style equals [`Theme::style`]'s.
    pub fn styled(&self) -> impl Iterator<Item = (usize, Style)> + '_ {
        let highlighter = self.highlighter;
        let theme = self.theme;
        self.tokens.iter().map(move |token| {
            let style = highlighter
                .cached_style(theme, token.stack())
                .unwrap_or_else(|| theme.style(highlighter.scopes(token.stack())));
            (token.end(), style)
        })
    }
}

impl Document {
    /// The line of `index`, or `None` past the last line.
    #[must_use]
    pub fn line(&self, index: usize) -> Option<DocumentLine<'_>> {
        if index < self.lines.len() {
            return self.completed_line(index);
        }
        if index == self.lines.len() {
            return Some(self.tail_line());
        }
        None
    }

    /// The completed line of `index`.
    fn completed_line(&self, index: usize) -> Option<DocumentLine<'_>> {
        let entry = self.lines.get(index)?;
        let text = self.text.get(self.start_of(index)..entry.end)?;
        let tokens = self
            .tokens
            .get(entry.first_token..entry.first_token + entry.token_count)
            .unwrap_or_default();
        if index < self.lexed {
            return Some(DocumentLine {
                text,
                tokens,
                freshness: Freshness::Exact,
                report: entry.report,
                highlighter: &self.highlighter,
                theme: &self.theme,
            });
        }
        Some(DocumentLine {
            text,
            tokens,
            freshness: Freshness::Stale,
            report: LineReport::default(),
            highlighter: &self.highlighter,
            theme: &self.theme,
        })
    }

    /// The last line.
    fn tail_line(&self) -> DocumentLine<'_> {
        let index = self.lines.len();
        let start = self.start_of(index);
        let len = self.tail_len();
        let text = self.text.get(start..start + len).unwrap_or_default();
        let from = self.state_before(index);
        let Some(lexed) = self.tail.lexed.filter(|lexed| lexed.start == start) else {
            return DocumentLine {
                text,
                tokens: &[],
                freshness: Freshness::Stale,
                report: LineReport::default(),
                highlighter: &self.highlighter,
                theme: &self.theme,
            };
        };
        let current = lexed.seen == len && lexed.from == from && self.lexed == index;
        let whole = lexed.len == len;
        let tokens = self.tail.tokens.as_slice();
        let freshness = match (current, self.stream, whole) {
            (false, Stream::Open | Stream::Finished, _) | (true, Stream::Finished, false) => {
                Freshness::Stale
            }
            (true, Stream::Finished, true) => Freshness::Exact,
            (true, Stream::Open, _) => Freshness::Provisional {
                stable: tokens
                    .len()
                    .checked_sub(2)
                    .and_then(|before| tokens.get(before))
                    .map_or(0, |token| token.end()),
            },
        };
        DocumentLine {
            text,
            tokens,
            freshness,
            report: lexed.report,
            highlighter: &self.highlighter,
            theme: &self.theme,
        }
    }
}
