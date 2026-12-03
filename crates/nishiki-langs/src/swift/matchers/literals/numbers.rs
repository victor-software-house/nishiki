//! Matchers for Swift numeric literals.

use crate::classes::{is_letter, is_mark, is_number, is_space};
use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// `[0-9_]`.
fn is_digit_or_underscore(b: u8) -> bool {
    b.is_ascii_digit() || b == b'_'
}

/// `[_\h]`.
fn is_hex_or_underscore(b: u8) -> bool {
    b.is_ascii_hexdigit() || b == b'_'
}

/// The class `[]()\[_{}\p{L}\p{N}\p{M}]` that the number rules look back at.
fn is_member_context(c: char) -> bool {
    matches!(c, ']' | '(' | ')' | '[' | '_' | '{' | '}')
        || is_letter(c)
        || is_number(c)
        || is_mark(c)
}

/// Whether a number may follow a member access such as `a.`: most of the
/// grammar's number patterns refuse it with a lookbehind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterMember {
    /// `(?<![]()\[_{}\p{L}\p{N}\p{M}]\.)` before the digits.
    Refused,
    /// No lookbehind.
    Allowed,
}

impl Lexer<'_> {
    /// Whether `.` and then a character of `[]()\[_{}\p{L}\p{N}\p{M}]` stand
    /// right before `p`: a member access such as `a.0` instead of a number.
    fn member_dot_before(&self, p: usize) -> bool {
        self.prev_is(p, b'.') && self.char_before(p - 1).is_some_and(is_member_context)
    }

    /// Where the digits start after `(\B-|\b)` and, when `after` refuses a
    /// member access, the lookbehind `(?<![]()\[_{}\p{L}\p{N}\p{M}]\.)`.
    ///
    /// A `-` that no word precedes is taken, and neither alternative can then
    /// hold elsewhere.
    /// Anything else needs `\b`, and the lookbehind only follows that
    /// alternative.
    /// The lookbehind reads the two characters before `p`.
    /// After a `-` they are never a member access.
    fn number_start(&self, p: usize, after: AfterMember) -> Option<usize> {
        if self.at(p) == b'-' && !self.word_before(p) {
            return Some(p + 1);
        }
        (self.boundary(p) && !(after == AfterMember::Refused && self.member_dot_before(p)))
            .then_some(p)
    }

    /// `\.[0-9]` at `i`.
    fn dot_digit(&self, i: usize) -> bool {
        self.at(i) == b'.' && self.at(i + 1).is_ascii_digit()
    }

    /// The end of the run of `[.\w]` from `i`.
    /// Nothing follows it in the regexes that use it.
    /// Giving back therefore cannot matter.
    fn dot_word_end(&self, mut i: usize) -> usize {
        let from = i;
        loop {
            if self.at(i) == b'.' && i < self.lim() {
                i += 1;
            } else if let Some(width) = self.word_at(i) {
                i += width;
            } else {
                break;
            }
        }
        self.spend(i - from);
        i
    }

    /// `0x\h[_\h]*` at `s`: the end of the hexadecimal digits.
    fn hex_run(&self, s: usize) -> Option<usize> {
        let first = self.lit(s, b"0x")?;
        self.at(first)
            .is_ascii_hexdigit()
            .then(|| self.skip(first + 1, is_hex_or_underscore))
    }

    /// `[-+]?[0-9][0-9_]*` at `k`: the end of an exponent's digits.
    fn decimal_exponent_digits(&self, k: usize) -> Option<usize> {
        let first = if matches!(self.at(k), b'-' | b'+') {
            k + 1
        } else {
            k
        };
        self.at(first)
            .is_ascii_digit()
            .then(|| self.skip(first + 1, is_digit_or_underscore))
    }

    /// `[Ee][-+]?[0-9][0-9_]*` at `i`.
    /// Giving back digits cannot help the callers, because `\b` fails between
    /// two word characters.
    fn decimal_exponent(&self, i: usize) -> Option<usize> {
        matches!(self.at(i), b'E' | b'e')
            .then(|| self.decimal_exponent_digits(i + 1))
            .flatten()
    }

    /// `prefix first rest*\b(?!\.[0-9])` after the number start.
    /// The run is taken whole.
    /// Inside it `\b` fails.
    /// Giving back therefore cannot help.
    fn radix_literal(
        &self,
        p: usize,
        prefix: &[u8],
        first: impl Fn(u8) -> bool,
        rest: impl Fn(u8) -> bool,
    ) -> Option<usize> {
        let s = self.number_start(p, AfterMember::Refused)?;
        let digits = self.lit(s, prefix)?;
        if !first(self.at(digits)) {
            return None;
        }
        let end = self.skip(digits + 1, rest);
        (self.boundary(end) && !self.dot_digit(end)).then_some(end)
    }

    /// `(?:[EPep][-+]?\w+)?[.\w]+` at `q`, for a malformed literal such as
    /// `0x_1p+5`.
    /// The exponent is tried first, with the longest `\w+` that leaves
    /// `[.\w]` a character.
    /// Then it is left out.
    fn exponent_then_word(&self, q: usize) -> Option<usize> {
        if matches!(self.at(q), b'E' | b'P' | b'e' | b'p') {
            let k = q + 1;
            if matches!(self.at(k), b'-' | b'+') {
                if let Some(end) = self.word_after_exponent(k + 1) {
                    return Some(end);
                }
            } else if let Some(end) = self.word_after_exponent(k) {
                return Some(end);
            }
        }
        let end = self.dot_word_end(q);
        (end > q).then_some(end)
    }

    /// `\w+[.\w]+` from `t`, as far as it reaches.
    fn word_after_exponent(&self, t: usize) -> Option<usize> {
        let word = self.word_end(t);
        if word == t {
            return None;
        }
        let last = if self.at(word) == b'.' {
            word
        } else {
            let width = self.char_before(word)?.len_utf8();
            word - width
        };
        (last > t).then(|| self.dot_word_end(last))
    }

    /// `(\B-|\b)(?<![]()\[_{}\p{L}\p{N}\p{M}]\.)[0-9][0-9_]*(?=\.[0-9]|[Ee])(?:
    /// \.[0-9][0-9_]*)?(?:[Ee][-+]?[0-9][0-9_]*)?\b(?!\.[0-9])`, for
    /// `LiteralsNumericAt0`.
    pub(in crate::swift) fn rx_literals_numeric_at_0(&mut self, p: usize) -> Option<usize> {
        let s = self.number_start(p, AfterMember::Refused)?;
        if !self.at(s).is_ascii_digit() {
            return None;
        }
        let whole = self.skip(s + 1, is_digit_or_underscore);
        let fraction = self
            .dot_digit(whole)
            .then(|| self.skip(whole + 2, is_digit_or_underscore));
        if fraction.is_none() && !matches!(self.at(whole), b'E' | b'e') {
            return None;
        }
        for after_fraction in [fraction, Some(whole)].into_iter().flatten() {
            for end in [self.decimal_exponent(after_fraction), Some(after_fraction)]
                .into_iter()
                .flatten()
            {
                if self.boundary(end) && !self.dot_digit(end) {
                    return Some(end);
                }
            }
        }
        None
    }

    /// `(\B-|\b)(?<![]()\[_{}\p{L}\p{N}\p{M}]\.)(0x\h[_\h]*)(?:\.\h[_\h]*)?
    /// [Pp][-+]?[0-9][0-9_]*\b(?!\.[0-9])`, for ``LiteralsNumericAt1``.
    pub(in crate::swift) fn rx_literals_numeric_at_1(&mut self, p: usize) -> Option<usize> {
        let s = self.number_start(p, AfterMember::Refused)?;
        let mut q = self.hex_run(s)?;
        if self.at(q) == b'.' && self.at(q + 1).is_ascii_hexdigit() {
            q = self.skip(q + 2, is_hex_or_underscore);
        }
        if !matches!(self.at(q), b'P' | b'p') {
            return None;
        }
        let end = self.decimal_exponent_digits(q + 1)?;
        (self.boundary(end) && !self.dot_digit(end)).then_some(end)
    }

    /// `(\B-|\b)(?<![]()\[_{}\p{L}\p{N}\p{M}]\.)(0x\h[_\h]*)(?:\.\h[_\h]*)?
    /// [Pp][-+]?\w*\b(?!\.[0-9])`, for ``LiteralsNumericAt2``.
    ///
    /// `\b` contains at the end of the word.
    /// When `(?!\.[0-9])` fails there, `\w*` gives back down to nothing.
    /// `\b` then contains between the sign and the word.
    ///
    /// After the sign `\b` cannot hold.
    /// The sign is therefore left out.
    pub(in crate::swift) fn rx_literals_numeric_at_2(&mut self, p: usize) -> Option<usize> {
        let s = self.number_start(p, AfterMember::Refused)?;
        let mut q = self.hex_run(s)?;
        if self.at(q) == b'.' && self.at(q + 1).is_ascii_hexdigit() {
            q = self.skip(q + 2, is_hex_or_underscore);
        }
        if !matches!(self.at(q), b'P' | b'p') {
            return None;
        }
        let k = q + 1;
        if matches!(self.at(k), b'-' | b'+') {
            let after_sign = k + 1;
            let end = self.word_end(after_sign);
            if end > after_sign {
                return Some(if self.dot_digit(end) { after_sign } else { end });
            }
            return Some(k);
        }
        let end = self.word_end(k);
        (!self.dot_digit(end)).then_some(end)
    }

    /// `(\B-|\b)(?<![]()\[_{}\p{L}\p{N}\p{M}]\.)(0x\h[_\h]*)\.[0-9][.\w]*`, for
    /// `LiteralsNumericAt3`.
    pub(in crate::swift) fn rx_literals_numeric_at_3(&mut self, p: usize) -> Option<usize> {
        let s = self.number_start(p, AfterMember::Refused)?;
        let r = self.hex_run(s)?;
        if !self.dot_digit(r) {
            return None;
        }
        Some(self.dot_word_end(r + 2))
    }

    /// `(?<=\s|^)-?\.[0-9][.\w]*`, for `LiteralsNumericAt4`.
    pub(in crate::swift) fn rx_literals_numeric_at_4(&mut self, p: usize) -> Option<usize> {
        let after_space = p == 0 || self.char_before(p).is_some_and(is_space);
        if !after_space {
            return None;
        }
        let dot = if self.at(p) == b'-' { p + 1 } else { p };
        if !self.dot_digit(dot) {
            return None;
        }
        Some(self.dot_word_end(dot + 2))
    }

    /// `(\B-|\b)0[box]_[_\h]*(?:[EPep][-+]?\w+)?[.\w]+`, for
    /// `LiteralsNumericAt5`.
    ///
    /// `[_\h]*` gives back until the rest fits.
    /// Every position it gives back contains a hex digit or an underscore.
    /// `[.\w]+` takes either.
    /// The second try therefore always ends the search.
    pub(in crate::swift) fn rx_literals_numeric_at_5(&mut self, p: usize) -> Option<usize> {
        let s = self.number_start(p, AfterMember::Allowed)?;
        if self.at(s) != b'0'
            || !matches!(self.at(s + 1), b'b' | b'o' | b'x')
            || self.at(s + 2) != b'_'
        {
            return None;
        }
        let first = s + 3;
        let mut q = self.skip(first, is_hex_or_underscore);
        loop {
            if let Some(end) = self.exponent_then_word(q) {
                return Some(end);
            }
            if q == first {
                return None;
            }
            q -= 1;
        }
    }

    /// `(?<=[]()\[_{}\p{L}\p{N}\p{M}]\.)[0-9]+\b`, for `LiteralsNumericAt6`.
    pub(in crate::swift) fn rx_literals_numeric_at_6(&mut self, p: usize) -> Option<usize> {
        if !self.member_dot_before(p) {
            return None;
        }
        let end = self.skip(p, |b| b.is_ascii_digit());
        (end > p && self.boundary(end)).then_some(end)
    }

    /// `(\B-|\b)(?<![]()\[_{}\p{L}\p{N}\p{M}]\.)0b[01][01_]*\b(?!\.[0-9])`, for
    /// `LiteralsNumericAt7`.
    pub(in crate::swift) fn rx_literals_numeric_at_7(&mut self, p: usize) -> Option<usize> {
        self.radix_literal(
            p,
            b"0b",
            |b| matches!(b, b'0' | b'1'),
            |b| matches!(b, b'0' | b'1' | b'_'),
        )
    }

    /// `(\B-|\b)(?<![]()\[_{}\p{L}\p{N}\p{M}]\.)0o[0-7][0-7_]*\b(?!\.[0-9])`,
    /// for `LiteralsNumericAt8`.
    pub(in crate::swift) fn rx_literals_numeric_at_8(&mut self, p: usize) -> Option<usize> {
        self.radix_literal(
            p,
            b"0o",
            |b| matches!(b, b'0'..=b'7'),
            |b| matches!(b, b'0'..=b'7' | b'_'),
        )
    }

    /// `(\B-|\b)(?<![]()\[_{}\p{L}\p{N}\p{M}]\.)[0-9][0-9_]*\b(?!\.[0-9])`, for
    /// `LiteralsNumericAt9`.
    pub(in crate::swift) fn rx_literals_numeric_at_9(&mut self, p: usize) -> Option<usize> {
        self.radix_literal(p, b"", |b| b.is_ascii_digit(), is_digit_or_underscore)
    }

    /// `(\B-|\b)(?<![]()\[_{}\p{L}\p{N}\p{M}]\.)0x\h[_\h]*\b(?!\.[0-9])`, for
    /// `LiteralsNumericAt10`.
    pub(in crate::swift) fn rx_literals_numeric_at_10(&mut self, p: usize) -> Option<usize> {
        self.radix_literal(p, b"0x", |b| b.is_ascii_hexdigit(), is_hex_or_underscore)
    }

    /// `(\B-|\b)[0-9][.\w]*`, for `LiteralsNumericAt11`.
    pub(in crate::swift) fn rx_literals_numeric_at_11(&mut self, p: usize) -> Option<usize> {
        let s = self.number_start(p, AfterMember::Allowed)?;
        self.at(s)
            .is_ascii_digit()
            .then(|| self.dot_word_end(s + 1))
    }
}
