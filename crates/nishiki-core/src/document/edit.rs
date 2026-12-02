//! Appending streamed deltas and replacing ranges in a [`Document`].
//!
//! Streamed bytes may split a UTF-8 character across deltas.
//! Unfinished bytes wait in `Carry` until more bytes arrive.
//! In-place edits update line offsets and mark affected lines stale.

use std::ops::{Bound, Range, RangeBounds};
use std::{error, fmt, str};

use super::{Carry, Document, DocumentBody, Entry, Lexed, Stream, UNLEXED};
use crate::{LineReport, State, Syntax};

/// Why [`Document::replace`] refused an edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EditError {
    /// The range ends past the text, or starts after it ends.
    OutOfBounds,
    /// An end of the range falls inside a character.
    NotCharBoundary,
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::OutOfBounds => f.write_str("the range is outside the text"),
            EditError::NotCharBoundary => f.write_str("the range cuts a character"),
        }
    }
}

impl error::Error for EditError {}

impl<S: Syntax> Document<S> {
    /// Appends bytes that may end inside a UTF-8 character.
    ///
    /// The bytes of an unfinished character wait for the next delta.
    /// A byte sequence that is not UTF-8 becomes U+FFFD, as
    /// [`String::from_utf8_lossy`] reads it.
    /// Pushing after [`Document::finish`] opens the document again.
    #[inline]
    pub fn push(&mut self, delta: &[u8]) {
        self.body.push(delta);
    }

    /// Appends text.
    /// Pushing after [`Document::finish`] opens the document again.
    #[inline]
    pub fn push_str(&mut self, delta: &str) {
        self.body.push_str(delta);
    }

    /// Ends the stream: the last line stops being provisional.
    ///
    /// The bytes of an unfinished UTF-8 character become U+FFFD.
    #[inline]
    pub fn finish(&mut self) {
        self.body.finish();
    }

    /// Replaces the bytes of `range` with `text`.
    ///
    /// # Errors
    ///
    /// [`EditError::OutOfBounds`] when `range` ends past the text or starts
    /// after it ends, and [`EditError::NotCharBoundary`] when either end
    /// falls inside a character.
    /// The document is unchanged then.
    #[inline]
    pub fn replace(&mut self, range: impl RangeBounds<usize>, text: &str) -> Result<(), EditError> {
        let range = resolve_range(self.body.text.len(), range)?;
        self.body.replace(range, text)
    }
}

/// Resolves any [`RangeBounds<usize>`] against a buffer of `len` bytes.
fn resolve_range(len: usize, range: impl RangeBounds<usize>) -> Result<Range<usize>, EditError> {
    let start = match range.start_bound() {
        Bound::Included(&n) => n,
        Bound::Excluded(&n) => n.checked_add(1).ok_or(EditError::OutOfBounds)?,
        Bound::Unbounded => 0,
    };
    let end = match range.end_bound() {
        Bound::Included(&n) => n.checked_add(1).ok_or(EditError::OutOfBounds)?,
        Bound::Excluded(&n) => n,
        Bound::Unbounded => len,
    };
    if start > end || end > len {
        return Err(EditError::OutOfBounds);
    }
    Ok(start..end)
}

impl DocumentBody {
    pub(super) fn push(&mut self, delta: &[u8]) {
        self.reopen();
        let mut rest = delta;
        while self.carry.len > 0 {
            let Some((&byte, after)) = rest.split_first() else {
                return;
            };
            rest = after;
            if let Some(slot) = self.carry.bytes.get_mut(self.carry.len) {
                *slot = byte;
                self.carry.len += 1;
            }
            let carried = self.carry;
            let pending = carried.bytes.get(..carried.len).unwrap_or_default();
            let unfinished = self.append_lossy(pending);
            self.carry = Carry::default();
            self.keep_unfinished(unfinished);
        }
        let unfinished = self.append_lossy(rest);
        self.keep_unfinished(unfinished);
    }

    pub(super) fn push_str(&mut self, delta: &str) {
        self.reopen();
        if self.carry.len > 0 {
            self.push(delta.as_bytes());
        } else {
            self.append(delta);
        }
    }

    pub(super) fn finish(&mut self) {
        if self.carry.len > 0 {
            self.carry = Carry::default();
            self.append("\u{FFFD}");
        }
        self.stream = Stream::Finishing;
        self.mark(self.lines.len(), self.line_count());
    }

    pub(super) fn replace(&mut self, range: Range<usize>, text: &str) -> Result<(), EditError> {
        if range.start > range.end || range.end > self.text.len() {
            return Err(EditError::OutOfBounds);
        }
        if !self.text.is_char_boundary(range.start) || !self.text.is_char_boundary(range.end) {
            return Err(EditError::NotCharBoundary);
        }
        let count = self.lines.len();
        let first = self.line_of(range.start);
        let last = self.line_of(range.end);
        let region_start = self.start_of(first);
        let removed = (last + 1).min(count) - first;
        for line in self.lines.get(first..first + removed).unwrap_or_default() {
            self.garbage += line.token_count();
        }
        self.text.replace_range(range.clone(), text);
        let grew = text.len() >= range.len();
        let by = text.len().abs_diff(range.len());
        let region_end = match self.lines.get(last) {
            Some(line) if grew => line.next() + by,
            Some(line) => line.next() - by,
            None => self.text.len(),
        };
        let added = self.split(first, removed, region_start, region_end);
        for line in self.lines.get_mut(first + added..).unwrap_or_default() {
            if grew {
                line.end += by;
            } else {
                line.end -= by;
            }
        }
        let end = first + added;
        self.lexed = self.lexed.min(first);
        self.tail.checkpoint = None;
        if last >= count {
            self.tail.lexed = None;
            self.tail.tokens.clear();
            self.mark(first, self.line_count());
        } else {
            match self.tail.lexed {
                Some(lexed) if lexed.start >= range.end => {
                    let start = if grew {
                        lexed.start + by
                    } else {
                        lexed.start - by
                    };
                    self.tail.lexed = Some(Lexed { start, ..lexed });
                }
                Some(lexed) if lexed.start >= region_start => {
                    self.tail.lexed = None;
                    self.tail.tokens.clear();
                }
                Some(_) | None => {}
            }
            self.mark(first, end);
        }
        Ok(())
    }

    fn line_of(&self, offset: usize) -> usize {
        self.lines.partition_point(|line| line.next() <= offset)
    }

    fn split(&mut self, first: usize, removed: usize, start: usize, end: usize) -> usize {
        let bytes = self.text.as_bytes();
        let region = bytes.get(start..end).unwrap_or_default();
        let mut line_start = start;
        let entries = memchr::memchr_iter(b'\n', region).map(|at| {
            let feed = start + at;
            let (end, eol_len) = if feed > line_start && bytes.get(feed - 1) == Some(&b'\r') {
                (feed - 1, 2_u8)
            } else {
                (feed, 1_u8)
            };
            line_start = feed + 1;
            Entry {
                end,
                first_token: 0,
                token_count: 0,
                from: UNLEXED,
                state: State::default(),
                report: LineReport::default(),
                eol_len,
            }
        });
        let before = self.lines.len();
        self.lines.splice(first..first + removed, entries);
        self.lines.len() + removed - before
    }

    fn reopen(&mut self) {
        match self.stream {
            Stream::Open => {}
            Stream::Finishing | Stream::Finished => {
                self.stream = Stream::Open;
                self.mark(self.lines.len(), self.line_count());
            }
        }
    }

    fn append(&mut self, delta: &str) {
        if delta.is_empty() {
            return;
        }
        let first = self.lines.len();
        let from = self.text.len();
        self.text.push_str(delta);
        for at in memchr::memchr_iter(b'\n', delta.as_bytes()) {
            let feed = from + at;
            let start = self.lines.last().map_or(0, |line| line.next());
            let (end, eol_len) =
                if feed > start && self.text.as_bytes().get(feed - 1) == Some(&b'\r') {
                    (feed - 1, 2_u8)
                } else {
                    (feed, 1_u8)
                };
            self.lines.push(Entry {
                end,
                first_token: 0,
                token_count: 0,
                from: UNLEXED,
                state: State::default(),
                report: LineReport::default(),
                eol_len,
            });
        }
        self.mark(first, self.line_count());
    }

    fn append_lossy<'b>(&mut self, mut bytes: &'b [u8]) -> &'b [u8] {
        loop {
            match str::from_utf8(bytes) {
                Ok(text) => {
                    self.append(text);
                    return &[];
                }
                Err(error) => {
                    let (valid, rest) = bytes.split_at(error.valid_up_to());
                    if let Ok(text) = str::from_utf8(valid) {
                        self.append(text);
                    }
                    let Some(bad) = error.error_len() else {
                        return rest;
                    };
                    self.append("\u{FFFD}");
                    bytes = rest.get(bad..).unwrap_or_default();
                }
            }
        }
    }

    fn keep_unfinished(&mut self, unfinished: &[u8]) {
        let mut carry = Carry::default();
        if let Some(slots) = carry.bytes.get_mut(..unfinished.len()) {
            slots.copy_from_slice(unfinished);
            carry.len = unfinished.len();
        }
        self.carry = carry;
    }
}
