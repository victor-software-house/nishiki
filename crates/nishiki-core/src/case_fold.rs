//! The case folds that `Onig`'s `(?i)` applies to characters above ASCII whose
//! fold is ASCII letters.
//! The hand lexers use them to match keywords without regard to case.

use crate::utf8::char_at;

/// The ASCII letters that `c`, a character above ASCII, matches under `(?i)`.
#[inline]
#[must_use]
pub fn letters(c: char) -> Option<&'static [u8]> {
    match c {
        'ſ' => Some(b"s"),
        '\u{212a}' => Some(b"k"),
        'ß' | '\u{1e9e}' => Some(b"ss"),
        '\u{fb00}' => Some(b"ff"),
        '\u{fb01}' => Some(b"fi"),
        '\u{fb02}' => Some(b"fl"),
        '\u{fb03}' => Some(b"ffi"),
        '\u{fb04}' => Some(b"ffl"),
        '\u{fb05}' | '\u{fb06}' => Some(b"st"),
        _ => None,
    }
}

/// The width of the character at `at` of `text` and how many bytes of `word`
/// it stands for, when its fold starts `word` without regard to ASCII case.
#[cold]
#[must_use]
pub fn literal_at(text: &[u8], at: usize, word: &[u8]) -> Option<(usize, usize)> {
    let (c, width) = char_at(text, at)?;
    let folded = letters(c)?;
    word.get(..folded.len())?
        .eq_ignore_ascii_case(folded)
        .then_some((width, folded.len()))
}

/// The end of `word` at `at` of `text`, without regard to ASCII case, a
/// character above ASCII standing for the letters it folds to.
#[inline]
#[must_use]
pub fn literal_end(text: &[u8], at: usize, word: &[u8]) -> Option<usize> {
    let mut at = at;
    let mut rest = word;
    while let [expected, tail @ ..] = rest {
        let &byte = text.get(at)?;
        if byte.is_ascii() {
            if !byte.eq_ignore_ascii_case(expected) {
                return None;
            }
            at += 1;
            rest = tail;
        } else {
            let (width, read) = literal_at(text, at, rest)?;
            at += width;
            rest = rest.get(read..)?;
        }
    }
    Some(at)
}

/// `text` lowered into `buf` as `(?i)` reads it, a character above ASCII as
/// the letters it folds to, and the length written.
#[inline]
#[must_use]
pub fn lower_into(text: &[u8], buf: &mut [u8]) -> Option<usize> {
    let mut len = 0;
    let mut at = 0;
    while let Some(&byte) = text.get(at) {
        if byte.is_ascii() {
            *buf.get_mut(len)? = byte.to_ascii_lowercase();
            len += 1;
            at += 1;
        } else {
            let (c, width) = char_at(text, at)?;
            let folded = letters(c)?;
            buf.get_mut(len..len + folded.len())?
                .copy_from_slice(folded);
            len += folded.len();
            at += width;
        }
    }
    Some(len)
}

/// The end of the text at `at` of `text` that `word` matches as a
/// back-reference does under `(?i)`.
#[inline]
#[must_use]
pub fn reference_end(text: &[u8], at: usize, word: &[u8]) -> Option<usize> {
    let same = text.get(at..at + word.len());
    if same.is_some_and(|same| same.eq_ignore_ascii_case(word)) {
        return Some(at + word.len());
    }
    if word.is_ascii() && same.is_none_or(<[u8]>::is_ascii) {
        return None;
    }
    folded_reference_end(text, at, word)
}

/// [`reference_end`] read character by character, through the folds.
#[cold]
fn folded_reference_end(text: &[u8], at: usize, word: &[u8]) -> Option<usize> {
    let mut have = Folded {
        text: text.get(at..)?,
        at: 0,
        pending: &[],
    };
    let want = Folded {
        text: word,
        at: 0,
        pending: &[],
    };
    for byte in want {
        if have.next()? != byte {
            return None;
        }
    }
    have.pending.is_empty().then_some(at + have.at)
}

struct Folded<'t> {
    text: &'t [u8],
    at: usize,
    pending: &'t [u8],
}

impl Iterator for Folded<'_> {
    type Item = u8;

    fn next(&mut self) -> Option<u8> {
        if let [first, rest @ ..] = self.pending {
            self.pending = rest;
            return Some(*first);
        }
        let &byte = self.text.get(self.at)?;
        if byte.is_ascii() {
            self.at += 1;
            return Some(byte.to_ascii_lowercase());
        }
        let (c, width) = char_at(self.text, self.at)?;
        let own = self.text.get(self.at..self.at + width)?;
        self.at += width;
        let [first, rest @ ..] = letters(c).unwrap_or(own) else {
            return None;
        };
        self.pending = rest;
        Some(*first)
    }
}

#[cfg(test)]
mod tests;
