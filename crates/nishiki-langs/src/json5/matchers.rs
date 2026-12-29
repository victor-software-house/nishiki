//! The matchers: for each regular expression of the JSON5 grammar, the
//! function that decides whether it matches at a position and where.
//! A matcher records the capture groups the grammar names with
//! [`Lexer::capture`].
//! The engine names them.

use super::{engine::Lexer, grammar::Pattern};
use crate::classes::{is_digit, is_space, is_word};

/// Keywords matched by `#constant`.
const CONSTANTS: &[&[u8]] = &[b"true", b"false", b"null", b"Infinity", b"NaN"];

/// Keywords matched by `#infinity`.
const INFINITIES: &[&[u8]] = &[b"Infinity", b"NaN"];

impl Lexer<'_> {
    /// Whether `pattern` matches at `p`, and where its match ends.
    pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        match pattern {
            Pattern::CommentsAt0 => self.starts(p, b"//").then_some(self.lim()),
            Pattern::CommentsAt1 => (self.starts(p, b"/**")
                && !(self.avail(p + 3) && self.at(p + 3) == b'/'))
                .then_some(p + 3),
            Pattern::CommentsAt1End | Pattern::CommentsAt2End => {
                self.starts(p, b"*/").then_some(p + 2)
            }
            Pattern::CommentsAt2 => self.starts(p, b"/*").then_some(p + 2),
            Pattern::Constant => self.match_word_from(p, CONSTANTS),
            Pattern::Infinity => {
                let start = self.skip(p, |b| b == b'-');
                self.match_word_from(start, INFINITIES)
            }
            Pattern::NumberAt0 => self
                .starts(p, b"0x")
                .then(|| self.skip(p + 2, |b| matches!(b, b'0'..=b'9' | b'A'..=b'f'))),
            Pattern::NumberAt1 => self.match_decimal_number(p),
            Pattern::StringSingle | Pattern::StringSingleEnd => {
                (self.avail(p) && self.at(p) == b'\'').then_some(p + 1)
            }
            Pattern::StringSingleAt0 | Pattern::StringDoubleAt0 => self.match_escape(p),
            Pattern::StringSingleAt1 | Pattern::StringDoubleAt1 => self.match_bad_escape(p),
            Pattern::StringDouble | Pattern::StringDoubleEnd => {
                (self.avail(p) && self.at(p) == b'"').then_some(p + 1)
            }
            Pattern::Array => (self.avail(p) && self.at(p) == b'[').then_some(p + 1),
            Pattern::ArrayEnd => (self.avail(p) && self.at(p) == b']').then_some(p + 1),
            Pattern::ArrayAt2 => (self.avail(p) && self.at(p) == b',').then_some(p + 1),
            Pattern::ArrayAt3 => self.match_not_char_or_space(p, ']'),
            Pattern::Object => (self.avail(p) && self.at(p) == b'{').then_some(p + 1),
            Pattern::ObjectEnd => (self.avail(p) && self.at(p) == b'}').then_some(p + 1),
            Pattern::KeyAt2 => (self.avail(p)
                && matches!(
                    self.at(p),
                    b'-' | b'0'..=b'9' | b'A'..=b'Z' | b'_' | b'a'..=b'z'
                ))
            .then_some(p + 1),
            Pattern::ObjectAt2 => (self.avail(p) && self.at(p) == b':').then_some(p + 1),
            Pattern::ObjectAt2End => self.match_object_value_end(p),
            Pattern::ObjectAt2At1 => self.match_not_char_or_space(p, ','),
            Pattern::ObjectAt3 => self.match_not_char_or_space(p, '}'),
        }
    }

    /// Matches one of `words` at `p`, bounded by `\b` on both sides.
    fn match_word_from(&self, p: usize, words: &[&[u8]]) -> Option<usize> {
        if self.char_before(p).is_some_and(is_word) {
            return None;
        }
        words.iter().find_map(|word| {
            let end = p + word.len();
            (self.starts(p, word) && !self.char_at(end).is_some_and(|(c, _)| is_word(c)))
                .then_some(end)
        })
    }

    /// Matches `[+-.]?(?=[1-9]|0(?!\d))\d+(\.\d+)?([Ee][-+]?\d+)?` at `p`.
    fn match_decimal_number(&self, p: usize) -> Option<usize> {
        let mut i = if self.avail(p) && matches!(self.at(p), b'+'..=b'.') { p + 1 } else { p };
        if !self.avail(i) {
            return None;
        }
        i = match self.at(i) {
            b'1'..=b'9' => self.skip_digits(i + 1),
            b'0' if !self.char_at(i + 1).is_some_and(|(c, _)| is_digit(c)) => i + 1,
            _ => return None,
        };
        if self.avail(i)
            && self.at(i) == b'.'
            && let Some(frac_end) = self.scan_digits(i + 1)
        {
            i = frac_end;
        }
        if self.avail(i) && matches!(self.at(i), b'E' | b'e') {
            let sign = if self.avail(i + 1) && matches!(self.at(i + 1), b'-' | b'+') {
                i + 2
            } else {
                i + 1
            };
            if let Some(exp_end) = self.scan_digits(sign) {
                i = exp_end;
            }
        }
        Some(i)
    }

    /// Advances past zero or more Unicode `\d` characters from `p`.
    fn skip_digits(&self, mut i: usize) -> usize {
        while let Some((c, next)) = self.char_at(i) {
            if is_digit(c) {
                i = next;
            } else {
                break;
            }
        }
        i
    }

    /// Advances past one or more Unicode `\d` characters from `p`.
    fn scan_digits(&self, p: usize) -> Option<usize> {
        let end = self.skip_digits(p);
        (end > p).then_some(end)
    }

    /// Matches `\\(?:["/\\bfnrt]|u\h{4})` at `p`.
    fn match_escape(&self, p: usize) -> Option<usize> {
        if !self.avail(p) || self.at(p) != b'\\' || !self.avail(p + 1) {
            return None;
        }
        match self.at(p + 1) {
            b'"' | b'/' | b'\\' | b'b' | b'f' | b'n' | b'r' | b't' => Some(p + 2),
            b'u' => {
                let hex = self.text(p + 2, p + 6);
                (hex.len() == 4 && hex.iter().all(u8::is_ascii_hexdigit)).then_some(p + 6)
            }
            _ => None,
        }
    }

    /// Matches `\\.` (any single non-newline character after `\`) at `p`.
    fn match_bad_escape(&self, p: usize) -> Option<usize> {
        let (c, next) = (self.avail(p) && self.at(p) == b'\\')
            .then(|| self.char_at(p + 1))
            .flatten()?;
        (c != '\n').then_some(next)
    }

    /// Matches `(,)|(?=})` at `p`, capturing group 1 on `,`.
    fn match_object_value_end(&mut self, p: usize) -> Option<usize> {
        let b = self.avail(p).then(|| self.at(p))?;
        match b {
            b',' => {
                self.capture(1, p, p + 1);
                Some(p + 1)
            }
            b'}' => Some(p),
            _ => None,
        }
    }

    /// Matches one character at `p` that is neither `excluded` nor `\s`.
    fn match_not_char_or_space(&self, p: usize, excluded: char) -> Option<usize> {
        let (c, next) = self.char_at(p)?;
        (c != excluded && !is_space(c)).then_some(next)
    }
}
