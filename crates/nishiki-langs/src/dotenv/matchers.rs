//! The matchers: for each regular expression of the Dotenv grammar, the
//! function that decides whether it matches at a position and where.
//! A matcher records the capture groups the grammar names with
//! [`Lexer::capture`]. The engine names them.

use memchr::{memchr, memrchr};

use super::{engine::Lexer, grammar::Pattern};
use crate::classes;

impl Lexer<'_> {
    /// Whether `pattern` matches at `p`, and where its match ends.
    pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        match pattern {
            Pattern::RootAt0 => self.match_root_comment(p),
            Pattern::LineComment => (self.s.get(p) == Some(&b'#')).then(|| self.lim()),
            Pattern::RootAt1 => self.match_numeric_assignment(p),
            Pattern::Key => Some(self.match_key(p)),
            Pattern::Variable => self.match_variable(p),
            Pattern::RootAt2 => self.match_assignment(p),
            Pattern::DoubleQuotedString => self.match_double_quoted(p),
            Pattern::Interpolation => self.match_interpolation(p),
            Pattern::EscapeCharacters => self.match_escape(p),
            Pattern::SingleQuotedString => self.match_single_quoted(p),
        }
    }

    /// Matches `^\s?(#.*)$\n`.
    fn match_root_comment(&mut self, p: usize) -> Option<usize> {
        if p != 0 || !self.nl {
            return None;
        }
        let hash = match self.char_at(0) {
            Some(('#', _)) => 0,
            Some((c, next)) if classes::is_space(c) && self.s.get(next) == Some(&b'#') => next,
            _ => return None,
        };
        self.capture(1, hash, self.lim());
        Some(self.lim() + usize::from(self.nl))
    }

    /// Matches `^([\t ]*(?:export[\t ]+)?[-.\w]+[\t ]*)(=)[\t ]*(<num>)[\t
    /// ]*(#.*)?$`.
    fn match_numeric_assignment(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let eq = self.scan_numeric_key_end()?;
        let num_start = self.skip_hws(eq + 1);
        let num_end = self.scan_number(num_start)?;
        let tail = self.skip_hws(num_end);
        let comment = if tail == self.lim() {
            None
        } else if self.s.get(tail) == Some(&b'#') {
            Some((tail, self.lim()))
        } else {
            return None;
        };
        self.capture(1, 0, eq);
        self.capture(2, eq, eq + 1);
        self.capture(3, num_start, num_end);
        if let Some((start, end)) = comment {
            self.capture(4, start, end);
        }
        Some(self.lim())
    }

    /// Scans `[\t ]*(?:export[\t ]+)?[-.\w]+[\t ]*` from the start of the line
    /// and returns the index of the following `=`.
    fn scan_numeric_key_end(&self) -> Option<usize> {
        let mut i = self.skip_hws(0);
        if self.starts(i, b"export") {
            let after_ws = self.skip_hws(i + 6);
            if after_ws > i + 6 {
                if self.s.get(after_ws) == Some(&b'=') {
                    return Some(after_ws);
                }
                i = after_ws;
            }
        }
        let key_end = self.scan_key_word(i)?;
        let eq = self.skip_hws(key_end);
        (self.s.get(eq) == Some(&b'=')).then_some(eq)
    }

    /// Scans `[-.\w]+` starting at `p`.
    fn scan_key_word(&self, p: usize) -> Option<usize> {
        let mut i = p;
        while let Some((c, next)) = self.char_at(i) {
            if matches!(c, '-' | '.') || classes::is_word(c) {
                i = next;
            } else {
                break;
            }
        }
        self.spend(i - p);
        (i > p).then_some(i)
    }

    /// Scans `[-+]?[0-9](?:[0-9_]*[0-9])?(?:\.[0-9](?:[0-9_]*[0-9])?)?` at `p`.
    fn scan_number(&self, p: usize) -> Option<usize> {
        let mut i = p;
        if self.s.get(i).is_some_and(|&b| matches!(b, b'+' | b'-')) {
            i += 1;
        }
        i = self.scan_digits(i)?;
        if self.s.get(i) == Some(&b'.') {
            i = self.scan_digits(i + 1)?;
        }
        Some(i)
    }

    /// Scans `[0-9](?:[0-9_]*[0-9])?` starting at `p`.
    fn scan_digits(&self, p: usize) -> Option<usize> {
        if !self.s.get(p).is_some_and(u8::is_ascii_digit) {
            return None;
        }
        let mut last_digit = p + 1;
        let mut j = p + 1;
        while let Some(&b) = self.s.get(j) {
            if b.is_ascii_digit() {
                j += 1;
                last_digit = j;
            } else if b == b'_' {
                j += 1;
            } else {
                break;
            }
        }
        self.spend(j - p);
        Some(last_digit)
    }

    /// Matches `(export\s)?(.*)`.
    fn match_key(&mut self, p: usize) -> usize {
        let after_export = if self.starts(p, b"export") {
            match self.char_at(p + 6) {
                Some((c, next)) if classes::is_space(c) => Some(next),
                None if p + 6 == self.lim() && self.nl => Some(p + 7),
                _ => None,
            }
        } else {
            None
        };
        let end = self.lim().max(p);
        if let Some(next) = after_export {
            let tail_end = end.max(next);
            self.capture(1, p, next);
            self.capture(2, next, tail_end);
            tail_end
        } else {
            self.capture(2, p, end);
            end
        }
    }

    /// Matches `[A-Z_a-z]+[0-9A-Z_a-z]*`.
    fn match_variable(&self, p: usize) -> Option<usize> {
        let starts_ident = self
            .s
            .get(p)
            .is_some_and(|&b| b.is_ascii_alphabetic() || b == b'_');
        starts_ident.then(|| self.skip(p + 1, |b| b.is_ascii_alphanumeric() || b == b'_'))
    }

    /// Matches `^\s?(.*?)\s?(=)(.*)$`.
    fn match_assignment(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let eq = memchr(b'=', self.s)?;
        self.spend(eq);
        let key_start = match self.char_at(0) {
            Some((c, next)) if next <= eq && classes::is_space(c) => next,
            _ => 0,
        };
        let key_end = if key_start < eq {
            match self.char_before(eq) {
                Some(c) if classes::is_space(c) => eq - c.len_utf8(),
                _ => eq,
            }
        } else {
            key_start
        };
        self.capture(1, key_start, key_end);
        self.capture(2, eq, eq + 1);
        self.capture(3, eq + 1, self.lim());
        Some(self.lim())
    }

    /// Matches `"(.*)"`.
    fn match_double_quoted(&mut self, p: usize) -> Option<usize> {
        if self.s.get(p) != Some(&b'"') {
            return None;
        }
        let rest = self.text(p + 1, self.lim());
        self.spend(rest.len());
        let close = p + 1 + memrchr(b'"', rest)?;
        self.capture(1, p + 1, close);
        Some(close + 1)
    }

    /// Matches `(\$\{)(.*)(})`.
    fn match_interpolation(&mut self, p: usize) -> Option<usize> {
        if !self.starts(p, b"${") {
            return None;
        }
        let rest = self.text(p + 2, self.lim());
        self.spend(rest.len());
        let close = p + 2 + memrchr(b'}', rest)?;
        self.capture(1, p, p + 2);
        self.capture(2, p + 2, close);
        self.capture(3, close, close + 1);
        Some(close + 1)
    }

    /// Matches `\\(?:["'\\bfnrt]|u[0-9A-F]{4})`.
    fn match_escape(&self, p: usize) -> Option<usize> {
        if self.s.get(p) != Some(&b'\\') {
            return None;
        }
        match *self.s.get(p + 1)? {
            b'"' | b'\'' | b'\\' | b'b' | b'f' | b'n' | b'r' | b't' => Some(p + 2),
            b'u' => {
                let hex = self.s.get(p + 2..p + 6)?;
                hex.iter()
                    .all(|&b| matches!(b, b'0'..=b'9' | b'A'..=b'F'))
                    .then_some(p + 6)
            }
            _ => None,
        }
    }

    /// Matches `'(.*)'`.
    fn match_single_quoted(&self, p: usize) -> Option<usize> {
        if self.s.get(p) != Some(&b'\'') {
            return None;
        }
        let rest = self.text(p + 1, self.lim());
        self.spend(rest.len());
        let close = p + 1 + memrchr(b'\'', rest)?;
        Some(close + 1)
    }

    /// Skips horizontal ASCII whitespace `[\t ]*`.
    fn skip_hws(&self, p: usize) -> usize {
        self.skip(p, |b| matches!(b, b'\t' | b' '))
    }
}
