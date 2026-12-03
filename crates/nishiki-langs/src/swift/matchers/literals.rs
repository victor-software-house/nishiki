//! Matchers: literals.

mod comments;
mod numbers;
mod strings;

use std::cell::Cell;

use super::super::engine::Lexer;
use crate::rules::Chars;

/// What the lookahead `\S((?!\\\().)*(?=""")` found for a run of the line.
#[derive(Clone, Copy, Debug)]
struct Stop {
    /// Where the search started.
    from: usize,
    /// The first interpolation at or after `from`, or the end of the line.
    end: usize,
    /// The last `"""` that starts in `from..=stop`.
    best: Option<usize>,
}

/// Where the last `"""` of a line starts.
#[derive(Clone, Copy, Debug, Default)]
enum Triple {
    #[default]
    Unknown,
    None,
    At(usize),
}

/// What the matchers of this file remember about a line.
#[derive(Debug, Default)]
pub(in crate::swift) struct Memo {
    /// Where the last `"""` of the line starts, once searched.
    triple: Cell<Triple>,
    /// The hash count searched for last, and the last quote that has at least
    /// that many hashes after it.
    quote: Cell<Option<(usize, Option<usize>)>>,
    /// The last search for text before `"""` that `\(` interrupts.
    plain: Cell<Option<Stop>>,
    /// The last search for text before `"""` that `\#(` interrupts.
    raw: Cell<Option<Stop>>,
}

impl Lexer<'_> {
    /// `\bnil\b`, for `LiteralsAt3`.
    pub(in crate::swift) fn rx_literals_at_3(&mut self, p: usize) -> Option<usize> {
        self.keyword(p, b"nil")
    }

    /// `\B#((?:color|image|file)Literal)\b`, for `LiteralsAt4`.
    pub(in crate::swift) fn rx_literals_at_4(&mut self, p: usize) -> Option<usize> {
        if self.boundary(p) {
            return None;
        }
        let name = self.lit(p, b"#")?;
        let end = self.word_end(name);
        let word = self.text(name, end);
        let object = word.strip_suffix(b"Literal")?;
        matches!(object, b"color" | b"image" | b"file").then_some(end)
    }

    /// `\B#externalMacro\b`, for `LiteralsAt5`.
    pub(in crate::swift) fn rx_literals_at_5(&mut self, p: usize) -> Option<usize> {
        if self.boundary(p) {
            return None;
        }
        let end = self.lit(p, b"#externalMacro")?;
        self.word_at(end).is_none().then_some(end)
    }

    /// `\B#keyPath\b`, for `LiteralsAt6`.
    pub(in crate::swift) fn rx_literals_at_6(&mut self, p: usize) -> Option<usize> {
        if self.boundary(p) {
            return None;
        }
        let end = self.lit(p, b"#keyPath")?;
        self.word_at(end).is_none().then_some(end)
    }

    /// `\B(#selector)(\()(?:\s*([gs]etter)\s*(:))?`, for `LiteralsAt7`.
    pub(in crate::swift) fn rx_literals_at_7(&mut self, p: usize) -> Option<usize> {
        if self.boundary(p) {
            return None;
        }
        let name = self.lit(p, b"#selector")?;
        let paren = self.lit(name, b"(")?;
        self.capture(1, p, name);
        self.capture(2, name, paren);
        let accessor = self.space_end(paren);
        let accessor_end = accessor + 6;
        let colon = self.space_end(accessor_end);
        let tail = self.text(accessor, accessor_end);
        if (tail == b"getter" || tail == b"setter") && self.at(colon) == b':' {
            self.capture(3, accessor, accessor_end);
            self.capture(4, colon, colon + 1);
            return Some(colon + 1);
        }
        Some(paren)
    }
}
