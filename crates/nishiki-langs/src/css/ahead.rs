//! Where the characters that lookaheads search for are in a line.
//! The answers are kept from one search to the next.
//! `[^{]*;` and its kin, tried at each position of a run, then scan the line
//! once and allocate nothing.

use std::cell::Cell;

use memchr::memchr;

/// The last search for each byte the CSS lookaheads look for: where it
/// started and what it found.
#[derive(Debug)]
pub(crate) struct Ahead {
    open: Cell<(usize, Option<usize>)>,
    close: Cell<(usize, Option<usize>)>,
    semicolon: Cell<(usize, Option<usize>)>,
    quote: Cell<(usize, Option<usize>)>,
    colon: Cell<(usize, Option<usize>)>,
}

impl Default for Ahead {
    fn default() -> Self {
        let empty = || Cell::new((usize::MAX, None));
        Self {
            open: empty(),
            close: empty(),
            semicolon: empty(),
            quote: empty(),
            colon: empty(),
        }
    }
}

/// A byte a lookahead searches for.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Find {
    /// `{`
    Open,
    /// `}`
    Close,
    /// `;`
    Semicolon,
    /// `"`
    Quote,
    /// `:`
    Colon,
}

impl Find {
    /// The byte itself.
    fn byte(self) -> u8 {
        match self {
            Self::Open => b'{',
            Self::Close => b'}',
            Self::Semicolon => b';',
            Self::Quote => b'"',
            Self::Colon => b':',
        }
    }
}

impl Ahead {
    fn slot(&self, what: Find) -> &Cell<(usize, Option<usize>)> {
        match what {
            Find::Open => &self.open,
            Find::Close => &self.close,
            Find::Semicolon => &self.semicolon,
            Find::Quote => &self.quote,
            Find::Colon => &self.colon,
        }
    }

    /// The first `what` in `s` at or after `from`, and how many bytes the
    /// search read.
    /// A search that starts at or after the last one for the same byte, and
    /// not past what it found, has its answer already.
    /// It reads nothing.
    pub(crate) fn next(&self, s: &[u8], what: Find, from: usize) -> (Option<usize>, usize) {
        let slot = self.slot(what);
        let (start, found) = slot.get();
        if start <= from && found.is_none_or(|at| from <= at) {
            return (found, 0);
        }
        let rest = s.get(from..).unwrap_or(&[]);
        let hit = memchr(what.byte(), rest);
        slot.set((from, hit.map(|at| from + at)));
        (hit.map(|at| from + at), hit.map_or(rest.len(), |at| at + 1))
    }
}
