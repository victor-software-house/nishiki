//! Matchers for MATLAB blocks, sections, classes, functions and comments.

use super::super::engine::Lexer;
use crate::rules::Chars;

impl Lexer<'_> {
    /// `^(\s*)(word)\b` at `p`: where the word starts and ends.
    pub(super) fn line_word(&self, p: usize, word: &[u8]) -> Option<(usize, usize)> {
        if p != 0 {
            return None;
        }
        let start = self.blanks(0);
        let end = self.lit(start, word)?;
        self.boundary(end).then_some((start, end))
    }

    /// `\s*(?:^|[,;\s])(word)\b` at `p`, for one of `words`, recording the word
    /// as group 1: where it ends.
    /// `\s*` gives back its last blank for `[,;\s]`, so the word stands right
    /// after the blanks, or after a `,` or `;` that follows them.
    pub(super) fn block_word(&mut self, p: usize, words: &[&[u8]]) -> Option<usize> {
        let (start, end) = self.word_after_separator(p, words)?;
        self.capture(1, start, end);
        Some(end)
    }

    /// The word of [`Lexer::block_word`]: where it starts and ends.
    fn word_after_separator(&self, p: usize, words: &[&[u8]]) -> Option<(usize, usize)> {
        let blanks = self.space_end(p);
        let word_at = |at: usize| {
            words
                .iter()
                .find_map(|word| self.lit(at, word))
                .filter(|&end| self.boundary(end))
                .map(|end| (at, end))
        };
        if blanks == 0
            && let Some(found) = word_at(0)
        {
            return Some(found);
        }
        if matches!(self.at(blanks), b',' | b';')
            && blanks < self.lim()
            && let Some(found) = word_at(blanks + 1)
        {
            return Some(found);
        }
        if blanks > p {
            return word_at(blanks);
        }
        None
    }

    /// `(\s*)(?:^|[,;\s])(word)\b(.*)$\n?` at `p`, recording the word as group
    /// 2 and the rest of the line as group 3.
    pub(super) fn clause(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        let (start, end) = self.word_after_separator(p, &[word])?;
        self.capture(2, start, end);
        self.capture(3, end, self.lim());
        Some(self.line_end_with_feed())
    }

    /// `^(\s*)(word)\b([^%]*)\s*(\([^)]*\))?\s*($|(?=%))` at `p`, recording
    /// the word as group 2 and the rest up to a `%` as group 3.
    /// `[^%]*` takes the attributes in parentheses and the line feed, so the
    /// tail always matches where it stops.
    pub(super) fn section(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        let (start, end) = self.line_word(p, word)?;
        let rest = self.not_run(end, b"%");
        self.capture(2, start, end);
        self.capture(3, end, rest);
        Some(rest)
    }

    /// `(^[\t ]+)?(?=mark\s)` at `p`, recording the indentation as group 1.
    pub(super) fn comment_ahead(&mut self, p: usize, mark: &[u8]) -> Option<usize> {
        let followed = |at: usize| {
            self.lit(at, mark)
                .is_some_and(|end| mark.len() == 1 || self.space_at(end) > 0)
        };
        if p == 0 {
            let indent = self.skip(0, |b| b == b'\t' || b == b' ');
            if indent > 0 && followed(indent) {
                self.capture(1, 0, indent);
                return Some(indent);
            }
        }
        followed(p).then_some(p)
    }

    /// `(\)|(?<!\.\.\.).\n)` with `close` for `)`: the closing byte, or the
    /// last character of a line that does not end in `...`, with its line
    /// feed.
    pub(super) fn close_or_feed(&self, p: usize, close: u8) -> Option<usize> {
        if self.at(p) == close && p < self.lim() {
            return Some(p + 1);
        }
        let continued = p >= 3 && self.text(p - 3, p) == b"...";
        (p < self.lim() && self.char_end(p) == self.lim() && self.nl && !continued)
            .then(|| self.lim() + 1)
    }

    /// `ClassdefAt0Capture3At0`, the text after `classdef`:
    /// `(\([^)]*\))?\s*(([A-Za-z][0-9A-Z_a-z]*)(?:\s*(<)\s*([^%]*))?)\s*
    /// ($|(?=(%|...)).*)`.
    /// The lookahead's `...` takes any three characters.
    pub(super) fn class_head(&mut self, p: usize) -> Option<usize> {
        let mut name = p;
        let mut attributes = None;
        if self.at(p) == b'(' && p < self.lim() {
            let close = self.not_run(p + 1, b")");
            if close < self.lim() && self.at(close) == b')' {
                attributes = Some(close + 1);
                name = close + 1;
            }
        }
        let start = self.space_end(name);
        let ident = self.ascii_ident(start)?;
        let less = self.space_end(ident);
        if self.at(less) == b'<' && less < self.lim() {
            let supers = self.space_end(less + 1);
            let supers_end = self.not_run(supers, b"%");
            let tail = self.space_end(supers_end);
            let end = self.class_tail(tail)?;
            self.class_groups(p, attributes, (start, supers_end, ident));
            self.capture(4, less, less + 1);
            self.capture(5, supers, supers_end);
            return Some(end);
        }
        let mut at = less;
        loop {
            if let Some(end) = self.class_tail(at) {
                let ident_end = ident.min(at);
                self.class_groups(p, attributes, (start, ident_end, ident_end));
                return Some(end);
            }
            if at <= start + 1 {
                return None;
            }
            at = self.char_start_before(at);
        }
    }

    /// The groups of a class head.
    /// Group 1 is the attributes.
    /// Groups 2 and 3 are the name with its superclasses and the name alone.
    fn class_groups(
        &mut self,
        p: usize,
        attributes: Option<usize>,
        (start, end, ident): (usize, usize, usize),
    ) {
        if let Some(close) = attributes {
            self.capture(1, p, close);
        }
        self.capture(2, start, end);
        self.capture(3, start, ident);
    }

    /// `($|(?=(%|...)).*)` at `at`, recorded as group 6: where the match ends.
    fn class_tail(&mut self, at: usize) -> Option<usize> {
        if self.at_eol(at) {
            self.capture(6, at, at);
            return Some(at);
        }
        let mut chars = 0;
        let mut i = at;
        while chars < 3 && i < self.lim() {
            i = self.char_end(i);
            chars += 1;
        }
        let ahead = (at < self.lim() && self.at(at) == b'%') || chars == 3;
        ahead.then(|| {
            self.capture(6, at, self.lim());
            self.lim()
        })
    }

    /// `FunctionAt0`: `^(\s*)(function)\s+(?:(?:(\[)([^]]*)(])|(name))\s*=\s*)?
    /// (dotted name)\s*`.
    pub(super) fn function_head(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.blanks(0);
        let word = self.lit(start, b"function")?;
        let outputs = self.space_end(word);
        if outputs == word || outputs > self.lim() {
            return None;
        }
        let assigned = |lexer: &Self, from: usize| {
            let equals = lexer.space_end(from);
            if lexer.at(equals) != b'=' || equals >= lexer.lim() {
                return None;
            }
            let name = lexer.space_end(equals + 1);
            lexer.dotted_name(name).map(|end| (name, end))
        };
        if self.at(outputs) == b'[' {
            let close = self.not_run(outputs + 1, b"]");
            if close < self.lim()
                && self.at(close) == b']'
                && let Some((name, end)) = assigned(self, close + 1)
            {
                self.capture(2, start, word);
                self.capture(3, outputs, outputs + 1);
                self.capture(4, outputs + 1, close);
                self.capture(5, close, close + 1);
                self.capture(7, name, end);
                return Some(self.space_end(end));
            }
        } else if let Some(output) = self.ascii_ident(outputs)
            && let Some((name, end)) = assigned(self, output)
        {
            self.capture(2, start, word);
            self.capture(6, outputs, output);
            self.capture(7, name, end);
            return Some(self.space_end(end));
        }
        let end = self.dotted_name(outputs)?;
        self.capture(2, start, word);
        self.capture(7, outputs, end);
        Some(self.space_end(end))
    }
}
