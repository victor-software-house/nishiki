//! String escapes and format placeholders for Objective-C and C.

use crate::classes;
use crate::objective_c::engine::ObjcMemory;
use crate::rules::{Chars, Grammar, Lexer};

/// The literal whose escapes are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Literal {
    /// A string.
    String,
    /// A predicate's format.
    Predicate,
}

/// Whether a format takes a separator for vectors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Separator {
    /// `[,:;_]?` is read.
    Optional,
    /// It is not.
    Refused,
}

#[cfg_attr(
    nishiki_unstable,
    expect(private_bounds, reason = "the bound and the methods are crate-private")
)]
impl<G: Grammar> Lexer<'_, G>
where
    G::Extra: ObjcMemory,
{
    /// `\\(["'?\\abefnprtv]|[0-3]\d{0,2}|[4-7]\d?|x\h{0,2}|u\h{0,4}|U\h{0,8})`,
    /// or for [`Literal::Predicate`]
    /// `\\(["'?\\abefnrtv]|[0-3]\d{0,2}|[4-7]\d?|x[0-9A-Za-z]+)`.
    pub(super) fn escape(&self, p: usize, literal: Literal) -> Option<usize> {
        let i = self.lit(p, b"\\")?;
        let c = self.at(i);
        if i >= self.lim() {
            return None;
        }
        let simple: &[u8] =
            if literal == Literal::String { b"\"'?\\abefnprtv" } else { b"\"'?\\abefnrtv" };
        if simple.contains(&c) {
            return Some(i + 1);
        }
        match c {
            b'0'..=b'3' => Some(self.digits_up_to(i + 1, 2)),
            b'4'..=b'7' => Some(self.digits_up_to(i + 1, 1)),
            b'x' if literal == Literal::String => Some(self.hex_up_to(i + 1, 2)),
            b'u' if literal == Literal::String => Some(self.hex_up_to(i + 1, 4)),
            b'U' if literal == Literal::String => Some(self.hex_up_to(i + 1, 8)),
            b'x' => {
                let end = self.skip(i + 1, |b| b.is_ascii_alphanumeric());
                (end > i + 1).then_some(end)
            }
            _ => None,
        }
    }

    /// The end of up to `max` `\d` characters from `i`.
    fn digits_up_to(&self, mut i: usize, max: usize) -> usize {
        for _ in 0..max {
            match self.char_at(i) {
                Some((c, end)) if classes::is_digit(c) => i = end,
                _ => break,
            }
        }
        i
    }

    /// The end of up to `max` hex digits from `i`.
    fn hex_up_to(&self, mut i: usize, max: usize) -> usize {
        for _ in 0..max {
            if i < self.lim() && self.at(i).is_ascii_hexdigit() {
                i += 1;
            } else {
                break;
            }
        }
        i
    }

    /// `-?\d+` at `i`: where it ends.
    fn signed_digits(&self, i: usize) -> Option<usize> {
        let start = if self.at(i) == b'-' { i + 1 } else { i };
        let end = self.digit_end(start);
        (end > start).then_some(end)
    }

    /// `((-?\d+)|\*(-?\d+\$)?)?` at `i`: a width or precision, or nothing.
    fn width(&self, i: usize) -> usize {
        if let Some(end) = self.signed_digits(i) {
            return end;
        }
        if self.at(i) == b'*' && i < self.lim() {
            if let Some(end) = self.signed_digits(i + 1)
                && self.at(end) == b'$'
            {
                return end + 1;
            }
            return i + 1;
        }
        i
    }

    /// What follows `%` up to the length modifier: `(\d+\$)?[- #'+0]*`, then
    /// `[,:;_]?` for [`Separator::Optional`], then a width and a precision.
    fn format_spec(&self, p: usize, separator: Separator) -> usize {
        let mut i = p;
        let digits = self.digit_end(i);
        if digits > i && self.at(digits) == b'$' {
            i = digits + 1;
        }
        i = self.skip(i, |b| matches!(b, b'-' | b' ' | b'#' | b'\'' | b'+' | b'0'));
        if separator == Separator::Optional
            && matches!(self.at(i), b',' | b':' | b';' | b'_')
            && i < self.lim()
        {
            i += 1;
        }
        i = self.width(i);
        if self.at(i) == b'.' && i < self.lim() {
            i = self.width(i + 1);
        }
        i
    }

    /// `AnonymousPattern3At1`, a `%@` format.
    pub(super) fn format_at(&self, p: usize) -> Option<usize> {
        let i = self.format_spec(self.lit(p, b"%")?, Separator::Refused);
        self.lit(i, b"@")
    }

    /// `StringPlaceholderAt0`, a `printf` placeholder.
    pub(super) fn placeholder(&self, p: usize) -> Option<usize> {
        let i = self.format_spec(self.lit(p, b"%")?, Separator::Optional);
        let conversion = |j: usize| {
            let c = self.at(j);
            j < self.lim()
                && (matches!(
                    c,
                    b'%' | b'A'
                        | b'O'
                        | b'S'
                        | b'U'
                        | b'X'
                        | b'a'
                        | b'i'
                        | b'n'
                        | b'o'
                        | b'p'
                        | b's'
                        | b'u'
                        | b'x'
                ) || (b'C'..=b'G').contains(&c)
                    || (b'c'..=b'g').contains(&c))
        };
        for modifier in [
            &b"hh"[..],
            b"h",
            b"ll",
            b"L",
            b"j",
            b"l",
            b"q",
            b"t",
            b"z",
            b"vh",
            b"vl",
            b"v",
            b"hv",
            b"hl",
            b"",
        ] {
            let end = i + modifier.len();
            if self.text(i, end) == modifier && end <= self.lim() && conversion(end) {
                return Some(end + 1);
            }
        }
        None
    }

    /// `StringPlaceholderAt1`: a bare `%` not followed by `"PRI` or `"SCN`.
    pub(super) fn invalid_placeholder(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"%")?;
        if self.at(end) == b'"' {
            let q = self.space_end(end + 1);
            if self.starts(q, b"PRI") || self.starts(q, b"SCN") {
                return None;
            }
        }
        self.capture(1, p, end);
        Some(end)
    }
}
