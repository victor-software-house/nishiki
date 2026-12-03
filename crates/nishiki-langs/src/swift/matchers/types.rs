//! Matchers: types.

mod enums;
mod generics;
mod nominal;

use std::cell::Cell;

use super::super::engine::Lexer;
use super::names::{Ident, is_op_ascii};
use crate::rules::Chars;

/// What the matchers of this file remember about a line.
#[derive(Debug, Default)]
pub(in crate::swift) struct Memo {
    /// The last run of blanks that a lookahead scanned: where it starts and
    /// where it ends.
    /// A search that starts inside the run ends at the same place.
    /// A long run of blanks is then read once.
    blanks: Cell<Option<(usize, usize)>>,
}

/// The blanks between a declaration's keyword and its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gap {
    /// `\s*`.
    Optional,
    /// `\s+`.
    Required,
}

/// Whether a declaration head takes the blanks after its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tail {
    /// The match ends at the name.
    Bare,
    /// `\s*` after the name.
    Blanks,
}

impl Lexer<'_> {
    /// Whether the character at `p` is one of `set`, with the line feed at
    /// the end of the line.
    fn at_in(&self, p: usize, set: &[u8]) -> bool {
        p <= self.lim() && set.contains(&self.at(p))
    }

    /// `//|/\*`: a comment starts at `p`.
    fn comment_at(&self, p: usize) -> bool {
        self.starts(p, b"//") || self.starts(p, b"/*")
    }

    /// `(?!\G)\bwhere\b`.
    fn where_ahead(&self, p: usize) -> bool {
        !self.at_g(p) && self.keyword(p, b"where").is_some()
    }

    /// `(?=[={}]|(?!\G)\bwhere\b)`.
    /// Several clauses end on it.
    fn clause_stop(&self, p: usize) -> bool {
        self.at_in(p, b"={}") || self.where_ahead(p)
    }

    /// The end of the `\s*` from `p`.
    /// A lookahead calls it at every position in a blank run.
    /// The run is therefore read once.
    fn blanks_end(&self, p: usize) -> usize {
        let memo = &self.x.types.blanks;
        if let Some((from, to)) = memo.get()
            && from <= p
            && p <= to
            && to <= self.lim() + 1
        {
            return to;
        }
        let end = self.space_end(p);
        memo.set(Some((p, end)));
        end
    }

    /// `(?=\s*[SET])` where the set contains the line feed.
    /// `\s*` gives back the line feed it took.
    /// A run of blanks that takes the line feed therefore always matches.
    /// Past the line feed, or where none follows the text, the run must end
    /// at a character of the set.
    fn blanks_then(&self, p: usize, set: &[u8]) -> bool {
        let end = self.blanks_end(p);
        (p..end).contains(&self.lim()) || self.at_in(end, set)
    }

    /// Records the groups of an identifier that starts at `p`.
    /// The groups in `whole` each get its text.
    /// `ticks` is the pair of groups that hold the opening and the closing
    /// backtick, empty when there are none.
    pub(in crate::swift) fn capture_ident(
        &mut self,
        p: usize,
        id: Ident,
        whole: &[usize],
        ticks: Option<(usize, usize)>,
    ) {
        for &group in whole {
            self.capture(group, p, id.end);
        }
        if let Some((open, close)) = ticks {
            let width = id.quote();
            self.capture(open, p, p + width);
            self.capture(close, id.end - width, id.end);
        }
    }

    /// `\b(KEYWORD)SEP(name)BLANKS`, the shape of a declaration head, once the
    /// keyword is known to end at `keyword_end`.
    /// Group 1 is the keyword, group 2 the name, and groups 3 and 4 its
    /// backticks.
    fn declaration(&mut self, p: usize, keyword_end: usize, gap: Gap, tail: Tail) -> Option<usize> {
        let name = self.space_end(keyword_end);
        if gap == Gap::Required && name == keyword_end {
            return None;
        }
        let id = self.ident_at(name)?;
        self.capture(1, p, keyword_end);
        self.capture_ident(name, id, &[2], Some((3, 4)));
        Some(match tail {
            Tail::Blanks => self.space_end(id.end),
            Tail::Bare => id.end,
        })
    }

    /// `\b(KEYWORD)\b\s*(name)` for struct and actor.
    fn word_declaration(&mut self, p: usize, keyword: &[u8]) -> Option<usize> {
        let end = self.keyword(p, keyword)?;
        self.declaration(p, end, Gap::Optional, Tail::Bare)
    }

    /// `\b(KEYWORD)\s+(name)\s*`.
    fn spaced_declaration(&mut self, p: usize, keyword: &[u8], tail: Tail) -> Option<usize> {
        let end = self.lit(p, keyword).filter(|_| self.boundary(p))?;
        self.declaration(p, end, Gap::Required, tail)
    }

    /// The end of `text` at `i` when no word character follows it: the `\b`
    /// after a keyword whose start has already been checked.
    fn keyword_here(&self, i: usize, text: &[u8]) -> Option<usize> {
        let end = self.lit(i, text)?;
        self.word_at(end).is_none().then_some(end)
    }

    /// `(?<![OPS])(TEXT)(?![OPS])` with the groups 1: the operator `text`
    /// stands alone.
    fn lone_operator(&mut self, p: usize, text: &[u8]) -> Option<usize> {
        let end = self.lit(p, text)?;
        let before = p.checked_sub(1).and_then(|i| self.s.get(i));
        if before.is_some_and(|&b| is_op_ascii(b)) || is_op_ascii(self.at(end)) {
            return None;
        }
        self.capture(1, p, end);
        Some(end)
    }
}
