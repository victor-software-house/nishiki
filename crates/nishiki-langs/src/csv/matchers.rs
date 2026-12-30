//! The matchers: for the regular expression of the CSV grammar, the function
//! that decides whether it matches at a position and where.
//! A matcher records the capture groups the grammar names with
//! [`Lexer::capture`]. The engine names them.

use memchr::memchr;

use super::{engine::Lexer, grammar::Pattern};

impl Lexer<'_> {
    /// Matches `pattern` at `p` and returns where its match ends.
    pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> usize {
        match pattern {
            Pattern::RootAt0 => self.match_rainbow_group(p),
        }
    }

    /// Matches up to ten CSV fields in one rainbow group.
    fn match_rainbow_group(&mut self, p: usize) -> usize {
        let mut pos = p;
        for group in 1..=10 {
            let next = self.match_field(pos);
            self.capture(group, pos, next);
            pos = next;
        }
        pos
    }

    /// Matches one CSV field ` *"(?:[^"]*"")*[^"]*" *(?:,|$)|[^,]*(?:,|$)`.
    fn match_field(&self, pos: usize) -> usize {
        if let Some(end) = self.match_quoted_field(pos) {
            return end;
        }
        let rest = self.text(pos, self.lim());
        memchr(b',', rest).map_or_else(
            || {
                self.spend(rest.len());
                self.lim()
            },
            |offset| {
                self.spend(offset + 1);
                pos + offset + 1
            },
        )
    }

    /// Matches ` *"(?:[^"]*"")*[^"]*" *(?:,|$)` at `pos`.
    fn match_quoted_field(&self, pos: usize) -> Option<usize> {
        let quote = self.skip(pos, |b| b == b' ');
        if self.s.get(quote) != Some(&b'"') {
            return None;
        }
        let close = self.scan_closing_quote(quote + 1)?;
        let after = self.skip(close + 1, |b| b == b' ');
        if after == self.lim() {
            Some(after)
        } else if self.s.get(after) == Some(&b',') {
            Some(after + 1)
        } else {
            None
        }
    }

    /// Scans `(?:[^"]*"")*[^"]*"` starting after the opening quote and returns
    /// the index of the closing quote.
    fn scan_closing_quote(&self, mut i: usize) -> Option<usize> {
        let lim = self.lim();
        while i < lim {
            let rest = self.text(i, lim);
            let Some(offset) = memchr(b'"', rest) else {
                self.spend(rest.len());
                return None;
            };
            let close = i + offset;
            if self.s.get(close + 1) == Some(&b'"') {
                self.spend(offset + 2);
                i = close + 2;
            } else {
                self.spend(offset + 1);
                return Some(close);
            }
        }
        None
    }
}
