//! The regex classes `\d`, `\w`, `\s`, `[[:alpha:]]`, `\p{upper}`, `\p{L}`,
//! `\p{N}` and `\p{M}` for a character, as Shiki's regex engine reads them.
//!
//! Every grammar Shiki runs shares one engine, so every lexer shares these.
//! ASCII is decided here; the rest comes from tables measured on Shiki.

mod table;

use std::cmp::Ordering;

use crate::utf8::{char_start, multibyte_at};

/// Whether `c` is in the sorted `table` of inclusive ranges.
/// Each lookup of the generated `table` module calls it.
fn contains(table: &[(u32, u32)], c: char) -> bool {
    let c = u32::from(c);
    table
        .binary_search_by(|&(lo, hi)| {
            if hi < c {
                Ordering::Less
            } else if lo > c {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

/// The regex `\s` for a character: the table measured on Shiki.
#[must_use]
pub fn is_space(c: char) -> bool {
    if c.is_ascii() {
        matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
    } else {
        table::is_space(c)
    }
}

/// The regex `\w` for a character, from the same measured table.
#[must_use]
pub fn is_word(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_alphanumeric() || c == '_'
    } else {
        table::is_word(c)
    }
}

/// The regex `[[:alpha:]]` for a character, from the same measured table.
#[must_use]
pub fn is_alpha(c: char) -> bool {
    if c.is_ascii() { c.is_ascii_alphabetic() } else { table::is_alpha(c) }
}

/// The regex `\d` for a character, from the same measured table.
#[must_use]
pub fn is_digit(c: char) -> bool {
    if c.is_ascii() { c.is_ascii_digit() } else { table::is_digit(c) }
}

/// The regex `\p{upper}` for a character, from the same measured tables.
#[must_use]
pub fn is_upper(c: char) -> bool {
    if c.is_ascii() { c.is_ascii_uppercase() } else { table::is_upper(c) }
}

/// The regex `\p{alnum}` for a character: `[[:alpha:]]` or `\d`.
#[must_use]
pub fn is_alnum(c: char) -> bool {
    is_alpha(c) || is_digit(c)
}

/// The regex `\w` for a byte: an ASCII letter, a digit or `_`, and false for
/// every byte of a multibyte character.
#[inline]
#[must_use]
pub fn is_ascii_word(b: u8) -> bool {
    WORD_BYTES.get(usize::from(b)).copied().unwrap_or(false)
}

const WORD_BYTES: [bool; 256] = {
    const F: bool = false;
    const T: bool = true;
    [
        F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, // 0x00..=0x0f
        F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, // 0x10..=0x1f
        F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, // 0x20..=0x2f
        T, T, T, T, T, T, T, T, T, T, F, F, F, F, F, F, // 0x30..=0x3f ('0'..='9')
        F, T, T, T, T, T, T, T, T, T, T, T, T, T, T, T, // 0x40..=0x4f ('A'..='O')
        T, T, T, T, T, T, T, T, T, T, T, F, F, F, F, T, // 0x50..=0x5f ('P'..='Z', '_')
        F, T, T, T, T, T, T, T, T, T, T, T, T, T, T, T, // 0x60..=0x6f ('a'..='o')
        T, T, T, T, T, T, T, T, T, T, T, F, F, F, F, F, // 0x70..=0x7f ('p'..='z')
        F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, // 0x80..=0x8f
        F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, // 0x90..=0x9f
        F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, // 0xa0..=0xaf
        F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, // 0xb0..=0xbf
        F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, // 0xc0..=0xcf
        F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, // 0xd0..=0xdf
        F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, // 0xe0..=0xef
        F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, F, // 0xf0..=0xff
    ]
};

/// The regex `\p{L}` for a character: a letter.
#[must_use]
pub fn is_letter(c: char) -> bool {
    if c.is_ascii() { c.is_ascii_alphabetic() } else { table::is_letter(c) }
}

/// The regex `\p{N}` for a character: a number.
#[must_use]
pub fn is_number(c: char) -> bool {
    if c.is_ascii() { c.is_ascii_digit() } else { table::is_number(c) }
}

/// The regex `\p{M}` for a character: a combining mark.
#[must_use]
pub fn is_mark(c: char) -> bool {
    !c.is_ascii() && table::is_mark(c)
}

/// The regex `[\p{Lt}\p{Lu}]` for a character: a title-case or upper-case
/// letter.
#[must_use]
pub fn is_title_or_upper(c: char) -> bool {
    if c.is_ascii() { c.is_ascii_uppercase() } else { table::is_title_or_upper(c) }
}

/// The regex `[\p{Lo}\p{Nl}\p{Ll}]` for a character.
#[must_use]
pub fn is_lower_or_other_letter(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_lowercase()
    } else {
        table::is_lower_or_other_letter(c)
    }
}

/// The regex `[\p{Sm}\p{So}]` for a character: a math or other symbol.
#[must_use]
pub fn is_symbol(c: char) -> bool {
    if c.is_ascii() {
        matches!(c, '+' | '<' | '=' | '>' | '|' | '~')
    } else {
        table::is_symbol(c)
    }
}

/// The regex `\p{Ll}` for a character: a lower-case letter.
#[must_use]
pub fn is_lower(c: char) -> bool {
    if c.is_ascii() { c.is_ascii_lowercase() } else { table::is_lower(c) }
}

/// The regex `\p{Lt}` for a character: a title-case letter.
#[must_use]
pub fn is_title(c: char) -> bool {
    !c.is_ascii() && table::is_title(c)
}

/// The regex `[\p{S}\p{P}]` for a character: a symbol or punctuation mark.
#[must_use]
pub fn is_symbol_or_punctuation(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_punctuation()
    } else {
        table::is_symbol_or_punctuation(c)
    }
}

/// The regex `\p{Nl}` for a character: a letter number.
#[must_use]
pub fn is_letter_number(c: char) -> bool {
    !c.is_ascii() && table::is_letter_number(c)
}

/// The regex `[\p{Mn}\p{Mc}]` for a character: a non-enclosing combining mark.
#[must_use]
pub fn is_nonenclosing_mark(c: char) -> bool {
    !c.is_ascii() && table::is_nonenclosing_mark(c)
}

/// The regex `\p{Pc}` for a character: a connector punctuation mark.
#[must_use]
pub fn is_connector(c: char) -> bool {
    if c.is_ascii() { c == '_' } else { table::is_connector(c) }
}

/// The regex `\s` for an ASCII byte.
#[inline]
#[must_use]
pub fn is_ascii_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

#[cold]
#[inline(never)]
fn multibyte_width(s: &[u8], i: usize, lead: u8, class: fn(char) -> bool) -> usize {
    multibyte_at(s, i, lead)
        .filter(|&(c, _)| class(c))
        .map_or(0, |(_, width)| width)
}

#[inline]
fn width_if(s: &[u8], i: usize, ascii: impl FnOnce(u8) -> bool, class: fn(char) -> bool) -> usize {
    match s.get(i) {
        None => 0,
        Some(&b) if b < 0x80 => usize::from(ascii(b)),
        Some(&lead) => multibyte_width(s, i, lead, class),
    }
}

/// The width of the `\s` character at byte `i` of `s`, 0 when none starts
/// there.
#[inline]
#[must_use]
pub fn space_width(s: &[u8], i: usize) -> usize {
    width_if(s, i, is_ascii_space, is_space)
}

/// The width of the `\w` character at byte `i` of `s`, 0 when none starts
/// there.
#[inline]
#[must_use]
pub fn word_width(s: &[u8], i: usize) -> usize {
    width_if(s, i, is_ascii_word, is_word)
}

/// The width of the `\d` character at byte `i` of `s`, 0 when none starts
/// there.
#[inline]
#[must_use]
pub fn digit_width(s: &[u8], i: usize) -> usize {
    width_if(s, i, |b| b.is_ascii_digit(), is_digit)
}

/// Whether the character that ends at byte `i` of `s` is a `\w`.
#[inline]
#[must_use]
pub fn word_before(s: &[u8], i: usize) -> bool {
    let Some(last) = i.checked_sub(1) else {
        return false;
    };
    match s.get(last) {
        None => false,
        Some(&b) if b < 0x80 => is_ascii_word(b),
        Some(_) => word_width(s, char_start(s, last)) > 0,
    }
}

#[cfg(test)]
mod tests;
