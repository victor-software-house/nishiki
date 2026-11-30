//! Appending streamed deltas and replacing ranges in a [`Document`].
//!
//! Streamed bytes may split a UTF-8 character across deltas.
//! Unfinished bytes wait in [`Carry`] until more bytes arrive.
//! In-place edits update line offsets and mark affected lines stale.

use std::ops::Range;
use std::{error, fmt, str};

use super::{Carry, Document, Entry, Lexed, Stream};
use crate::{LineReport, State};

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

impl Document {
    /// Appends bytes that may end inside a UTF-8 character.
    ///
    /// The bytes of an unfinished character wait for the next delta.
    /// A byte sequence that is not UTF-8 becomes U+FFFD, as
    /// [`String::from_utf8_lossy`] reads it.
    /// Pushing after [`Document::finish`] opens the document again.
    pub fn push(&mut self, delta: &[u8]) {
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

    /// Appends text.
    /// Pushing after [`Document::finish`] opens the document again.
    pub fn push_str(&mut self, delta: &str) {
        self.reopen();
        if self.carry.len > 0 {
            self.push(delta.as_bytes());
        } else {
            self.append(delta);
        }
    }

    /// Ends the stream: the last line stops being provisional.
    ///
    /// The bytes of an unfinished UTF-8 character become U+FFFD.
    pub fn finish(&mut self) {
        if self.carry.len > 0 {
            self.carry = Carry::default();
            self.append("\u{FFFD}");
        }
        self.stream = Stream::Finished;
        self.mark(self.lines.len(), self.line_count());
    }

    /// Replaces the bytes of `range` with `text`.
    ///
    /// The lines from the one `range` starts in become stale.
    /// [`Document::lex`] lexes the changed lines, then lexes on until a
    /// line's state before it equals the state it was last lexed from.
    /// That line and every unchanged line after it keep their tokens.
    ///
    /// # Errors
    ///
    /// [`EditError::OutOfBounds`] when `range` ends past the text or starts
    /// after it ends, and [`EditError::NotCharBoundary`] when either end
    /// falls inside a character.
    /// The document is unchanged then.
    pub fn replace(&mut self, range: Range<usize>, text: &str) -> Result<(), EditError> {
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
            self.garbage += line.token_count;
        }
        self.text.replace_range(range.clone(), text);
        let grew = text.len() >= range.len();
        let by = text.len().abs_diff(range.len());
        let region_end = match self.lines.get(last) {
            Some(line) if grew => line.next + by,
            Some(line) => line.next - by,
            None => self.text.len(),
        };
        let added = self.split(first, removed, region_start, region_end);
        for line in self.lines.get_mut(first + added..).unwrap_or_default() {
            if grew {
                line.end += by;
                line.next += by;
            } else {
                line.end -= by;
                line.next -= by;
            }
        }
        let end = first + added;
        self.lexed = self.lexed.min(first);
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

    /// The index of the line that contains byte `offset`; the last line for the
    /// text's end.
    fn line_of(&self, offset: usize) -> usize {
        self.lines.partition_point(|line| line.next <= offset)
    }

    /// Replaces `removed` entries from `first` with one entry for each line
    /// feed in the text from `start` to `end`, and gives the number added.
    fn split(&mut self, first: usize, removed: usize, start: usize, end: usize) -> usize {
        let bytes = self.text.as_bytes();
        let region = bytes.get(start..end).unwrap_or_default();
        let mut line_start = start;
        let entries = memchr::memchr_iter(b'\n', region).map(|at| {
            let feed = start + at;
            let end = if feed > line_start && bytes.get(feed - 1) == Some(&b'\r') {
                feed - 1
            } else {
                feed
            };
            line_start = feed + 1;
            Entry {
                end,
                next: feed + 1,
                first_token: 0,
                token_count: 0,
                from: None,
                state: State::default(),
                report: LineReport::default(),
            }
        });
        let before = self.lines.len();
        self.lines.splice(first..first + removed, entries);
        self.lines.len() + removed - before
    }

    /// Opens a finished document again, for a push.
    /// The last line stops being exact, so it counts as changed.
    fn reopen(&mut self) {
        match self.stream {
            Stream::Open => {}
            Stream::Finished => {
                self.stream = Stream::Open;
                self.mark(self.lines.len(), self.line_count());
            }
        }
    }

    /// Appends text that contains no unfinished character.
    fn append(&mut self, delta: &str) {
        if delta.is_empty() {
            return;
        }
        let first = self.lines.len();
        let from = self.text.len();
        self.text.push_str(delta);
        for at in memchr::memchr_iter(b'\n', delta.as_bytes()) {
            let feed = from + at;
            let start = self.lines.last().map_or(0, |line| line.next);
            let end = if feed > start && self.text.as_bytes().get(feed - 1) == Some(&b'\r') {
                feed - 1
            } else {
                feed
            };
            self.lines.push(Entry {
                end,
                next: feed + 1,
                first_token: 0,
                token_count: 0,
                from: None,
                state: State::default(),
                report: LineReport::default(),
            });
        }
        self.mark(first, self.line_count());
    }

    /// Appends `bytes` as text, U+FFFD for each sequence that is not UTF-8,
    /// and gives back the bytes of a character they leave unfinished.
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

    /// Keeps the bytes of an unfinished character for the next delta.
    /// `str::from_utf8` leaves at most three.
    fn keep_unfinished(&mut self, unfinished: &[u8]) {
        let mut carry = Carry::default();
        if let Some(slots) = carry.bytes.get_mut(..unfinished.len()) {
            slots.copy_from_slice(unfinished);
            carry.len = unfinished.len();
        }
        self.carry = carry;
    }
}
