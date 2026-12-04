//! Where SQL that a string embeds hands the line back, in the ways PHP's and
//! Hack's grammars share.

#[cfg(any(feature = "lang-blade", feature = "lang-php"))]
use crate::{classes, utf8};

/// The patterns that a SQL string of either quote starts with: `#` and `--`
/// comments, and the escape ``\\["'\\`]``.
pub(crate) fn sql_common(s: &[u8], p: usize) -> bool {
    match s.get(p) {
        Some(b'-') => s.get(p + 1) == Some(&b'-'),
        Some(b'\\') => matches!(s.get(p + 1), Some(b'"' | b'\'' | b'\\' | b'`')),
        _ => false,
    }
}

/// `(?=((\\q)|[^oq])*(o|$))` from `at`, after a quote `q` in a SQL string
/// whose own quote is `o`.
/// It holds when the rest of the string has no unescaped `q` before its end
/// or the line's.
pub(crate) fn quoted_to(s: &[u8], mut at: usize, quote: u8, own: u8) -> bool {
    loop {
        match s.get(at) {
            Some(&b'\\') if s.get(at + 1) == Some(&quote) => at += 2,
            Some(&b) if b == own => return true,
            Some(&b) if b == quote => return false,
            Some(b'\n') if at + 1 == s.len() => return true,
            Some(_) => at += 1,
            None => return true,
        }
    }
}

/// Whether `p` halts embedded SQL inside a single-quoted PHP or Blade string.
#[cfg(any(feature = "lang-blade", feature = "lang-php"))]
pub(crate) fn single_sql(s: &[u8], p: usize) -> bool {
    match s.get(p) {
        Some(b'\'' | b'#') => true,
        Some(b'N') => s.get(p + 1) == Some(&b'\''),
        Some(b'`') => quoted_to(s, p + 1, b'`', b'\''),
        Some(b'"') => quoted_to(s, p + 1, b'"', b'\''),
        _ => sql_common(s, p),
    }
}

/// The end of the `\s*` that starts `s`.
/// `\s` is Oniguruma's Unicode white space, such as U+00A0, as
/// [`classes::is_space`] contains it.
#[cfg(any(feature = "lang-blade", feature = "lang-php"))]
pub(crate) fn blanks_end(s: &[u8]) -> usize {
    let mut at = 0;
    while let Some((c, n)) = utf8::char_at(s, at)
        && classes::is_space(c)
    {
        at += n;
    }
    at
}
