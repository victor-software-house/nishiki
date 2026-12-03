//! UTF-8 helpers the lexers share.

/// How many bytes the character that starts with `lead` takes.
///
/// A continuation byte counts as one, so a scan over bytes that are not valid
/// UTF-8 still advances.
#[inline]
#[must_use]
pub fn char_len(lead: u8) -> usize {
    match lead {
        0xf0.. => 4,
        0xe0.. => 3,
        0xc0.. => 2,
        _ => 1,
    }
}

/// Whether `b` continues a multibyte character rather than starting one.
#[inline]
#[must_use]
pub const fn is_continuation(b: u8) -> bool {
    b & 0xc0 == 0x80
}

/// The start of the character that contains byte `i` of `s`: `i` itself unless
/// it continues a character, and never before 0.
#[inline]
#[must_use]
pub fn char_start(s: &[u8], mut i: usize) -> usize {
    while i > 0 && s.get(i).is_some_and(|&b| is_continuation(b)) {
        i -= 1;
    }
    i
}

/// The character that starts at byte `i` of `s`, and its width.
/// It is `None` past the end and where no whole character starts.
#[inline]
#[must_use]
pub fn char_at(s: &[u8], i: usize) -> Option<(char, usize)> {
    let lead = *s.get(i)?;
    if lead.is_ascii() {
        return Some((char::from(lead), 1));
    }
    multibyte_at(s, i, lead)
}

/// [`char_at`] for the character at `i` whose `lead` is above ASCII.
#[cold]
#[must_use]
pub fn multibyte_at(s: &[u8], i: usize, lead: u8) -> Option<(char, usize)> {
    let (width, bits) = match lead {
        0xc2..=0xdf => (2, lead & 0x1f),
        0xe0..=0xef => (3, lead & 0x0f),
        0xf0..=0xf4 => (4, lead & 0x07),
        _ => return None,
    };
    let mut code = u32::from(bits);
    for k in 1..width {
        let byte = *s.get(i + k)?;
        if !is_continuation(byte) {
            return None;
        }
        code = (code << 6) | u32::from(byte & 0x3f);
    }
    let c = char::from_u32(code)?;
    (c.len_utf8() == width).then_some((c, width))
}

#[cfg(test)]
mod tests;
