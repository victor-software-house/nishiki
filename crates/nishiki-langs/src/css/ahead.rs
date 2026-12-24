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
    last: [Cell<(usize, Option<usize>)>; Find::COUNT],
}

impl Default for Ahead {
    fn default() -> Self {
        Self {
            last: [const { Cell::new((usize::MAX, None)) }; Find::COUNT],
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
    /// How many bytes there are to search for.
    const COUNT: usize = 5;

    /// Its slot in [`Ahead`].
    fn slot(self) -> usize {
        match self {
            Self::Open => 0,
            Self::Close => 1,
            Self::Semicolon => 2,
            Self::Quote => 3,
            Self::Colon => 4,
        }
    }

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
    /// The first `what` in `s` at or after `from`, and how many bytes the
    /// search read.
    /// A search that starts at or after the last one for the same byte, and
    /// not past what it found, has its answer already.
    /// It reads nothing.
    pub(crate) fn next(&self, s: &[u8], what: Find, from: usize) -> (Option<usize>, usize) {
        let slot = &self.last[what.slot()];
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
