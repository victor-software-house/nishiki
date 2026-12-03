//! Matchers: `regex_literals`.
//!
//! The regex literals of Swift: `/…/` and `#/…/#`, and the regex syntax inside
//! them.
//! The two literal matchers, `At1` and `At2`, read a whole literal on one
//! line.
//! They carry the memos that keep a hostile line linear.

mod backreferences;
mod callouts;
mod escapes;
mod groups;
mod scan;

use std::cell::{Cell, RefCell};

use super::super::engine::Lexer;
use crate::rules::Chars;

/// A scan for the first position at or after `from` that satisfies a test:
/// `(key, from, found)`.
/// It records that no position in `from..found` satisfies the test.
/// The key separates queries whose test differs, such as the `#` count.
type Found = Cell<Option<(usize, usize, usize)>>;

/// What the matchers of this file remember about a line.
#[derive(Debug, Default)]
pub(in crate::swift) struct Memo {
    /// The first `)`.
    paren: Found,
    /// The first `}`.
    brace: Found,
    /// The first `,,`.
    comma2: Found,
    /// The first end of a `\Q` quote.
    quote: Found,
    /// The first run of `}` as long as the key.
    braces: Found,
    /// The last run of `#` that a matcher scanned: where it starts and ends.
    /// A search that starts inside it ends where it does.
    hashes: Cell<(usize, usize)>,
    /// The last long scan of a literal's contents.
    scan: Cell<Option<Scan>>,
    /// The states that scan passed through, in order.
    /// Swift keeps its buffer from line to line.
    /// It is therefore allocated once.
    path: RefCell<Vec<(usize, usize)>>,
}

impl Memo {
    /// A memo for a new line whose path reuses the buffer `path`.
    pub(in crate::swift) fn with_path(mut path: Vec<(usize, usize)>) -> Memo {
        path.clear();
        Memo {
            path: RefCell::new(path),
            ..Memo::default()
        }
    }

    /// The path's buffer, for the next line.
    pub(in crate::swift) fn into_path(self) -> Vec<(usize, usize)> {
        self.path.into_inner()
    }
}

/// The outcome of the last scan of a literal's contents that was long enough
/// to remember.
/// It contains the key, where the scan started, and what it found.
/// The key is the `#` count plus one.
#[derive(Clone, Copy, Debug)]
struct Scan {
    key: usize,
    start: usize,
    end: Option<usize>,
}

/// The capture groups of a match, kept until the match is known to succeed.
#[derive(Clone, Copy, Debug, Default)]
struct Spans {
    list: [(usize, usize, usize); 14],
    len: usize,
}

impl Spans {
    /// Notes group `group` as `start..end`.
    fn push(&mut self, group: usize, start: usize, end: usize) {
        if let Some(slot) = self.list.get_mut(self.len) {
            *slot = (group, start, end);
            self.len += 1;
        }
    }
}

impl Lexer<'_> {
    /// The end of the run of `#` from `p`.
    /// Every start inside a run looks it up.
    /// The last run is therefore kept.
    fn hash_run_end(&self, p: usize) -> usize {
        let (start, end) = self.x.regex_literals.hashes.get();
        if start <= p && p < end {
            return end;
        }
        let end = self.skip(p, |b| b == b'#');
        if end > p {
            self.x.regex_literals.hashes.set((p, end));
        }
        end
    }

    /// Records the groups of a match.
    fn record(&mut self, spans: &Spans) {
        for &(group, start, end) in spans.list.iter().take(spans.len) {
            self.capture(group, start, end);
        }
    }

    /// The first `i` at or after `from` where `hit` holds, or the end of the
    /// line when none does.
    /// `memo` keeps the answer.
    /// A line of many starts that all look for the same stop then scans it
    /// once.
    fn find_from(
        &self,
        memo: &Found,
        key: usize,
        from: usize,
        hit: impl Fn(usize) -> bool,
    ) -> usize {
        if let Some((k, start, found)) = memo.get()
            && k == key
            && start <= from
            && from <= found
        {
            return found;
        }
        let mut i = from;
        while i < self.lim() && !hit(i) {
            i += 1;
        }
        self.spend(i.saturating_sub(from) + 1);
        memo.set(Some((key, from, i)));
        i
    }

    /// The first `)` at or after `from`, or the end of the line.
    fn paren_from(&self, from: usize) -> usize {
        let memo = &self.x.regex_literals.paren;
        self.find_from(memo, 0, from, |i| self.at(i) == b')')
    }

    /// The start of the first run of `need` `}` at or after `from`, or the
    /// end of the line.
    fn braces_from(&self, from: usize, need: usize) -> usize {
        let memo = &self.x.regex_literals.braces;
        if let Some((k, start, found)) = memo.get()
            && k == need
            && start <= from
            && from <= found
        {
            return found;
        }
        let mut i = from;
        loop {
            while i < self.lim() && self.at(i) != b'}' {
                i += 1;
            }
            if i >= self.lim() {
                break;
            }
            let run_end = self.skip(i, |b| b == b'}');
            if run_end - i >= need {
                break;
            }
            i = run_end;
        }
        self.spend(i.saturating_sub(from) + 1);
        memo.set(Some((need, from, i)));
        i
    }

    /// Whether a digit stands at `i`.
    fn digit_at(&self, i: usize) -> bool {
        i < self.lim() && self.digit_end(i) > i
    }

    /// The end of `(?!\d)\w+` at `i`.
    fn name_end(&self, i: usize) -> Option<usize> {
        if self.digit_at(i) {
            return None;
        }
        self.word_at(i)?;
        Some(self.word_end(i))
    }

    /// The end of `[-+]?\d+` at `i`.
    fn number_end(&self, i: usize) -> Option<usize> {
        let digits = if matches!(self.at(i), b'+' | b'-') {
            i + 1
        } else {
            i
        };
        let end = self.digit_end(digits);
        (end > digits).then_some(end)
    }

    /// `(?:([-+])(\d+))?` at `i`.
    /// It notes the sign as group `group` and the digits as the next group.
    /// It returns the end, which is `i` for no match.
    fn offset(&self, i: usize, group: usize, spans: &mut Spans) -> usize {
        match self.offset_end(i) {
            Some(end) => {
                spans.push(group, i, i + 1);
                spans.push(group + 1, i + 1, end);
                end
            }
            None => i,
        }
    }

    /// The end of `([-+])(\d+)` at `i`.
    fn offset_end(&self, i: usize) -> Option<usize> {
        if !matches!(self.at(i), b'+' | b'-') {
            return None;
        }
        let end = self.digit_end(i + 1);
        (end > i + 1).then_some(end)
    }

    /// `(?:\[(?<tag>(?!\d)\w+)])?` at `i`: the end and the tag's span.
    fn tag_end(&self, i: usize) -> (usize, Option<(usize, usize)>) {
        if self.at(i) == b'['
            && let Some(name) = self.name_end(i + 1)
            && self.at(name) == b']'
        {
            return (name + 1, Some((i + 1, name)));
        }
        (i, None)
    }
}
