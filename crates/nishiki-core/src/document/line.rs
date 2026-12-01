//! Read-only line views and token freshness for a [`Document`].

use super::{Document, DocumentBody, Stream};
use crate::highlighter::Store;
use crate::{LineReport, Style, Syntax, Theme, Token};

/// How final a line's tokens are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Freshness {
    /// Lexed from the exact state before it: final unless an edit reaches it.
    Exact,
    /// The last line of an open document, lexed as if it ended there.
    Provisional {
        /// The byte where the line's last token starts.
        stable: usize,
    },
    /// Not lexed since its text changed.
    Stale,
}

/// One line of a [`Document`]: its text, its tokens and how final they are.
#[derive(Clone, Copy, Debug)]
pub struct DocumentLine<'a> {
    text: &'a str,
    tokens: &'a [Token],
    freshness: Freshness,
    report: LineReport,
    store: &'a Store,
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
    pub fn styled(&self) -> impl Iterator<Item = (usize, Style)> + '_ {
        let store = self.store;
        let theme = self.theme;
        self.tokens.iter().map(move |token| {
            let style = store
                .cached_style(theme, token.stack())
                .unwrap_or_else(|| theme.style(store.scopes(token.stack())));
            (token.end(), style)
        })
    }
}

impl<S: Syntax> Document<S> {
    /// The line of `index`, or `None` past the last line.
    #[inline]
    #[must_use]
    pub fn line(&self, index: usize) -> Option<DocumentLine<'_>> {
        self.body.line(index, self.highlighter.store(), &self.theme)
    }
}

impl DocumentBody {
    fn line<'a>(
        &'a self,
        index: usize,
        store: &'a Store,
        theme: &'a Theme,
    ) -> Option<DocumentLine<'a>> {
        if index < self.lines.len() {
            return self.completed_line(index, store, theme);
        }
        if index == self.lines.len() {
            return Some(self.tail_line(store, theme));
        }
        None
    }

    fn completed_line<'a>(
        &'a self,
        index: usize,
        store: &'a Store,
        theme: &'a Theme,
    ) -> Option<DocumentLine<'a>> {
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
                store,
                theme,
            });
        }
        Some(DocumentLine {
            text,
            tokens,
            freshness: Freshness::Stale,
            report: LineReport::default(),
            store,
            theme,
        })
    }

    fn tail_line<'a>(&'a self, store: &'a Store, theme: &'a Theme) -> DocumentLine<'a> {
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
                store,
                theme,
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
            store,
            theme,
        }
    }
}
