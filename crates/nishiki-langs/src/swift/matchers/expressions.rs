//! Matchers: expressions.

mod attributes;
mod calls;
mod compiler_control;
mod operators;

use std::cell::Cell;

use super::super::engine::Lexer;
use super::names::Ident;
use crate::rules::Chars;

/// What the matchers of this file remember about a line.
///
/// Each field is the last run of a scan that the matchers repeat from many
/// starts inside one run.
/// A hostile line therefore stays linear.
#[derive(Debug, Default)]
pub(in crate::swift) struct Memo {
    /// A run of `\w` characters, `from..end`.
    word: Cell<Option<(usize, usize)>>,
    /// A run of `\s` characters, `from..end`.
    spaces: Cell<Option<(usize, usize)>>,
    /// A run of `[^),\s]`, `from..end`.
    plain: Cell<Option<(usize, usize)>>,
    /// The first `)` or `,` from `from` on, or the end of the line: `(from,
    /// at)`.
    close: Cell<Option<(usize, usize)>>,
    /// A chain `[0-9]+(?:\.[0-9]+)*`: its start, its end and its last `.`.
    version: Cell<Option<(usize, usize, Option<usize>)>>,
}

/// A platform name an availability condition takes, with or without
/// `ApplicationExtension`.
fn is_platform(word: &[u8]) -> bool {
    let base = word.strip_suffix(b"ApplicationExtension").unwrap_or(word);
    [
        b"iOS".as_slice(),
        b"macOS",
        b"OSX",
        b"watchOS",
        b"tvOS",
        b"visionOS",
        b"UIKitForMac",
    ]
    .contains(&base)
}

impl Lexer<'_> {
    /// The end of the `\s*` from `i`, kept for the run it ends.
    pub(in crate::swift) fn spaces(&self, i: usize) -> usize {
        let memo = &self.x.expressions.spaces;
        if let Some((from, end)) = memo.get()
            && from <= i
            && i < end
        {
            return end;
        }
        let end = self.space_end(i);
        if end > i {
            memo.set(Some((i, end)));
        }
        end
    }

    /// The end of the `\w*` from `i`, kept for the run it ends.
    fn word_run(&self, i: usize) -> usize {
        let memo = &self.x.expressions.word;
        if let Some((from, end)) = memo.get()
            && from <= i
            && i < end
        {
            return end;
        }
        let end = self.word_end(i);
        if end > i {
            memo.set(Some((i, end)));
        }
        end
    }

    /// The first `)` or `,` at or after `i` on the line.
    /// That is where `.*?(?=[),])` stops.
    ///
    /// `.` stops at the line feed.
    /// A line without `)` or `,` therefore has no answer.
    fn close_from(&self, i: usize) -> Option<usize> {
        let memo = &self.x.expressions.close;
        let at = match memo.get() {
            Some((from, at)) if from <= i && i <= at => at,
            _ => {
                let at = self.skip(i, |b| !matches!(b, b')' | b','));
                memo.set(Some((i, at)));
                at
            }
        };
        (at < self.lim()).then_some(at)
    }

    /// The end of `[0-9]+(?:\.[0-9]+)*\b` at `i`, after the give-back the
    /// backtracking does.
    ///
    /// The chain ends in a digit.
    /// `\b` therefore holds when no word character follows.
    /// When one does, the only shorter end that helps is before the last
    /// `.[0-9]+`, where a `.` follows.
    pub(in crate::swift) fn version_end(&self, i: usize) -> Option<usize> {
        let memo = &self.x.expressions.version;
        let (full, last_dot) = match memo.get() {
            Some((from, end, dot)) if from < i && i < end && self.prev_is(i, b'.') => {
                (end, dot.filter(|&d| d > i))
            }
            _ => {
                let mut end = self.skip(i, |b| b.is_ascii_digit());
                if end == i {
                    return None;
                }
                let mut dot = None;
                while self.at(end) == b'.' && self.at(end + 1).is_ascii_digit() {
                    dot = Some(end);
                    end = self.skip(end + 1, |b| b.is_ascii_digit());
                }
                memo.set(Some((i, end, dot)));
                (end, dot)
            }
        };
        if self.word_at(full).is_none() {
            Some(full)
        } else {
            last_dot
        }
    }

    /// Records the groups of an identifier's opening and closing backtick.
    fn capture_expr_quotes(&mut self, open: usize, id: Ident, quote: usize, close: usize) {
        self.capture(quote, open, id.body);
        self.capture(close, id.tail, id.end);
    }
}
