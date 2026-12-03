//! Matchers for MATLAB strings, format escapes, numbers and spaced operators.

use super::super::engine::Lexer;
use super::table;
use crate::rules::Chars;

/// The bytes the lookbehind before a string's quote accepts, besides `\s`:
/// `[\&(*-/:->\[\\^{|~\s]`.
const BEFORE_QUOTE: [bool; 256] = table(b"&(*+,-./:;<=>[\\^{|~");
/// The bytes the lookahead after a string's closing quote accepts, besides
/// `\s`: `[\&(-/:->\[-^{-~\s]`.
const AFTER_QUOTE: [bool; 256] = table(b"&()*+,-./:;<=>[\\]^{|}~");
/// The bytes the lookbehind before a number accepts, besides `\s`:
/// `[(*-\-/:=\[\\{\s]`.
const BEFORE_NUMBER: [bool; 256] = table(b"(*+,-/:=[\\{");

/// The operators of `Operators`, in the order its alternation tries them.
/// Each must have `\s` after it.
const SPACED_OPERATORS: &[&[u8]] = &[
    b"==", b"~=", b">", b">=", b"<", b"<=", b"&", b"&&", b":", b"|", b"||", b"-", b"*", b"+",
    b".*", b"/", b"./", b"\\", b".\\", b"^", b".^",
];

impl Lexer<'_> {
    /// Whether the character before `p` is `\s` or one of the bytes of
    /// `set`.
    fn prev_in(&self, p: usize, set: &[bool; 256]) -> bool {
        if p == 0 {
            return false;
        }
        let start = self.char_start_before(p);
        set[usize::from(self.at(start))] || self.space_at(start) > 0
    }

    /// Whether the character at `i` is `\s` or one of the bytes of `set`.
    fn next_in(&self, i: usize, set: &[bool; 256]) -> bool {
        (i < self.lim() && set[usize::from(self.at(i))]) || self.space_at(i) > 0
    }

    /// `((?<=[…])|^)quote`, a string's opening quote.
    pub(super) fn open_quote(&self, p: usize, quote: u8) -> Option<usize> {
        ((p == 0 || self.prev_in(p, &BEFORE_QUOTE)) && self.at(p) == quote && p < self.lim())
            .then_some(p + 1)
    }

    /// `quote(?=[…])`, a string's closing quote.
    pub(super) fn close_quote(&self, p: usize, quote: u8) -> Option<usize> {
        (self.at(p) == quote && p < self.lim() && self.next_in(p + 1, &AFTER_QUOTE))
            .then_some(p + 1)
    }

    /// `quote(?=.)`, a quote followed by a character on the line.
    pub(super) fn lone_quote(&self, p: usize, quote: u8) -> Option<usize> {
        (self.at(p) == quote && p + 1 < self.lim()).then_some(p + 1)
    }

    /// `(%([-+0]?\d{0,3}(\.\d{1,3})?)([EGc-gs]|(([bt])?([Xoux]))))|%%|\\([\\
    /// bfnrt])`.
    pub(super) fn format_escape(&self, p: usize) -> Option<usize> {
        if let Some(after) = self.lit(p, b"\\") {
            return matches!(self.at(after), b'\\' | b'b' | b'f' | b'n' | b'r' | b't')
                .then(|| after + 1)
                .filter(|&end| end <= self.lim());
        }
        let mut i = self.lit(p, b"%")?;
        if matches!(self.at(i), b'-' | b'+' | b'0') && i < self.lim() {
            i += 1;
        }
        i = self.digits_up_to(i, 3);
        if self.at(i) == b'.' {
            let fraction = self.digits_up_to(i + 1, 3);
            if fraction > i + 1 {
                i = fraction;
            }
        }
        let conversion = match self.at(i) {
            b'E' | b'G' | b'c'..=b'g' | b's' | b'X' | b'o' | b'u' | b'x' => Some(i + 1),
            b'b' | b't' if matches!(self.at(i + 1), b'X' | b'o' | b'u' | b'x') => Some(i + 2),
            _ => None,
        }
        .filter(|&end| end <= self.lim());
        conversion.or_else(|| self.lit(p, b"%%"))
    }

    /// The end of up to `max` `\d` characters from `i`.
    fn digits_up_to(&self, mut i: usize, max: usize) -> usize {
        for _ in 0..max {
            if self.digit_end(i) == i {
                break;
            }
            i = self.char_end(i);
        }
        i
    }

    /// `Numbers`:
    /// `(?<=[(*-\-/:=\[\\{\s]|^)\d*\.?\d+([Ee][-+]?\d)?([0-9&&[^.]])*([ij])?\
    /// b`.
    ///
    /// Every character the match can end on is a word character, so `\b`
    /// needs a non-word character after it.
    /// The mantissa ends after the digits that follow a `.`, or else after
    /// the first run of digits, which `\d*` gives back for `\d+`.
    pub(super) fn number(&self, p: usize) -> Option<usize> {
        if p != 0 && !self.prev_in(p, &BEFORE_NUMBER) {
            return None;
        }
        let whole = self.digit_end(p);
        if self.at(whole) == b'.' {
            let fraction = self.digit_end(whole + 1);
            if fraction > whole + 1
                && let Some(end) = self.number_tail(fraction)
            {
                return Some(end);
            }
        }
        if whole > p {
            return self.number_tail(whole);
        }
        None
    }

    /// `([Ee][-+]?\d)?([0-9])*([ij])?\b` after a mantissa that ends at `m`.
    fn number_tail(&self, m: usize) -> Option<usize> {
        let finish = |from: usize| {
            let digits = self.skip(from, |b| b.is_ascii_digit());
            if matches!(self.at(digits), b'i' | b'j')
                && digits < self.lim()
                && self.word_at(digits + 1).is_none()
            {
                return Some(digits + 1);
            }
            self.word_at(digits).is_none().then_some(digits)
        };
        if matches!(self.at(m), b'E' | b'e') && m < self.lim() {
            let sign = m + 1 + usize::from(matches!(self.at(m + 1), b'-' | b'+'));
            if self.digit_end(sign) > sign
                && let Some(end) = finish(self.char_end(sign))
            {
                return Some(end);
            }
        }
        finish(m)
    }

    /// `(?<=\s)(operator)(?=\s)`, with the operators of [`SPACED_OPERATORS`].
    pub(super) fn spaced_operator(&self, p: usize) -> Option<usize> {
        if p == 0 || self.space_at(self.char_start_before(p)) == 0 {
            return None;
        }
        SPACED_OPERATORS
            .iter()
            .filter_map(|op| self.lit(p, op))
            .find(|&end| self.space_at(end) > 0)
    }
}
