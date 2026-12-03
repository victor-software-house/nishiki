//! Matchers: declarations.

mod available;
mod functions;
mod imports;
mod operators;

use std::cell::Cell;

use super::super::engine::Lexer;
use super::names::{Dots, is_op_ascii, is_op_continue, is_op_head};
use crate::rules::Chars;

/// What the matchers of this file remember about a line: the last run of
/// white space, as `(from, to)`.
/// A scan that starts inside a run ends where the run ends.
/// A line of thousands of blanks is then walked once, not from every start
/// the engine tries.
#[derive(Debug, Default)]
pub(in crate::swift) struct Memo {
    blank: Cell<(usize, usize)>,
}

impl Lexer<'_> {
    /// The end of the `\s*` from `i`, remembering the run.
    pub(in crate::swift) fn blank_end(&self, i: usize) -> usize {
        let (lo, hi) = self.x.declarations.blank.get();
        if lo <= i && i < hi {
            return hi;
        }
        let mut end = i;
        loop {
            let width = self.space_at(end);
            if width == 0 {
                break;
            }
            end += width;
        }
        self.spend(end - i);
        self.x.declarations.blank.set((i, end));
        end
    }

    /// The width of the operator head character at `i`.
    pub(in crate::swift) fn op_head_at(&self, i: usize) -> Option<usize> {
        let (c, end) = self.char_at(i)?;
        is_op_head(c).then_some(end - i)
    }

    /// The width of the operator head, continuation or dot character at `i`.
    pub(in crate::swift) fn op_elem_at(&self, i: usize) -> Option<usize> {
        let (c, end) = self.char_at(i)?;
        (is_op_head(c) || is_op_continue(c) || c == '.').then_some(end - i)
    }

    /// The end of the run of operator head and continuation characters from
    /// `i`, with dots too when `dots` takes them.
    pub(in crate::swift) fn op_run_end(&self, from: usize, dots: Dots) -> usize {
        let mut i = from;
        while let Some((c, end)) = self.char_at(i)
            && (is_op_head(c) || is_op_continue(c) || (dots == Dots::Taken && c == '.'))
        {
            i = end;
        }
        self.spend(i - from);
        i
    }

    /// The start of the character before `i`.
    fn prev_boundary(&self, i: usize) -> usize {
        let mut k = i.saturating_sub(1);
        while k > 0 && self.s.get(k).is_some_and(|b| b & 0xc0 == 0x80) {
            k -= 1;
        }
        k
    }

    /// An operator run `(head (head|continue)*)` or `(. (head|continue|.)+)`
    /// that ends where `after` accepts.
    /// The run is greedy and gives back one character at a time, down to
    /// `min`, the end of its first element.
    /// It returns where the operator ends and what `after` made of that end.
    fn operator_then(
        &self,
        min: usize,
        max: usize,
        after: impl Fn(&Self, usize) -> Option<usize>,
    ) -> Option<(usize, usize)> {
        let mut end = max;
        loop {
            if let Some(done) = after(self, end) {
                return Some((end, done));
            }
            if end <= min {
                return None;
            }
            end = self.prev_boundary(end);
            self.spend(1);
        }
    }

    /// `;|$|//|/\*`.
    fn at_statement_end(&self, i: usize) -> bool {
        self.at(i) == b';'
            || self.at_eol(i)
            || (self.at(i) == b'/' && matches!(self.at(i + 1), b'/' | b'*'))
    }

    /// `(?<![-!%\&*+./<=>^|~])` before `p`.
    fn not_after_op_ascii(&self, p: usize) -> bool {
        !p.checked_sub(1)
            .and_then(|k| self.s.get(k))
            .is_some_and(|&b| is_op_ascii(b))
    }

    /// `(?![-!%\&*+./<=>^|~])` at `p`.
    fn not_before_op_ascii(&self, p: usize) -> bool {
        !is_op_ascii(self.at(p))
    }
}
