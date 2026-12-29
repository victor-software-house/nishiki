//! Literal matchers for Nushell: numbers, datetimes, binary literals,
//! strings, escapes, and comments.

use crate::{classes::is_digit, nushell::engine::Lexer, rules::Chars};

/// Case-insensitive ASCII duration and filesize unit suffixes for numbers.
const NUMBER_UNITS: &[&[u8]] = &[
    b"kib", b"mib", b"gib", b"tib", b"pit", b"eib", b"zib", b"sec", b"min", b"day", b"ns", b"us",
    b"ms", b"hr", b"wk", b"kb", b"mb", b"gb", b"tb", b"pt", b"eb", b"zb", b"b",
];

impl Lexer<'_> {
    /// `\\(?:["'/\\bfnrt]|u\h{4})`.
    pub(super) fn string_escape(&self, p: usize) -> Option<usize> {
        if self.at(p) != b'\\' {
            return None;
        }
        match self.at(p + 1) {
            b'"' | b'\'' | b'/' | b'\\' | b'b' | b'f' | b'n' | b'r' | b't' => Some(p + 2),
            b'u' if (p + 2..p + 6).all(|k| self.at(k).is_ascii_hexdigit()) => Some(p + 6),
            _ => None,
        }
    }

    /// `r(#+)'`.
    pub(super) fn string_raw(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'r' {
            return None;
        }
        let hashes_end = self.skip(p + 1, |b| b == b'#');
        (hashes_end > p + 1 && self.at(hashes_end) == b'\'').then(|| {
            self.capture(1, p + 1, hashes_end);
            hashes_end + 1
        })
    }

    /// `'\1`, matching the hash count saved by [`Self::string_raw`].
    pub(super) fn string_raw_end(&self, p: usize) -> Option<usize> {
        if self.at(p) != b'\'' {
            return None;
        }
        let width = self.begin_text_at(p + 1)?;
        Some(p + 1 + width)
    }

    /// `[^"#$'(,;\[{|\s][^]"'(),;\[{|}\s]*`.
    pub(super) fn string_bare(&self, p: usize) -> Option<usize> {
        if p >= self.lim() || self.space_at(p) > 0 {
            return None;
        }
        if matches!(
            self.at(p),
            b'"' | b'#' | b'$' | b'\'' | b'(' | b',' | b';' | b'[' | b'{' | b'|'
        ) {
            return None;
        }
        let mut i = self.char_end(p);
        while i < self.lim() {
            let b = self.at(i);
            if matches!(
                b,
                b']' | b'"' | b'\'' | b'(' | b')' | b',' | b';' | b'[' | b'{' | b'|' | b'}'
            ) || self.space_at(i) > 0
            {
                break;
            }
            i = self.char_end(i);
        }
        self.spend(i - p);
        Some(i)
    }

    /// `(#.*)$`.
    pub(super) fn comment(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'#' {
            return None;
        }
        let end = self.lim();
        self.capture(1, p, end);
        Some(end)
    }

    /// `\b(0x)(\[)`.
    pub(super) fn binary_begin(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) || !self.starts(p, b"0x[") {
            return None;
        }
        self.capture(1, p, p + 2);
        self.capture(2, p + 2, p + 3);
        Some(p + 3)
    }

    /// Matches exactly `count` `\d` characters starting at `i`.
    pub(super) fn exact_digits(&self, mut i: usize, count: usize) -> Option<usize> {
        for _ in 0..count {
            let b = self.at(i);
            if b.is_ascii_digit() {
                i += 1;
            } else if b >= 0x80
                && let Some((c, next)) = self.char_at(i)
                && is_digit(c)
            {
                i = next;
            } else {
                return None;
            }
        }
        Some(i)
    }

    /// Whether `p` starts a `\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}` timestamp.
    pub(super) fn starts_iso_datetime(&self, p: usize) -> Option<usize> {
        let year_end = self.exact_digits(p, 4)?;
        let month_end =
            (self.at(year_end) == b'-').then(|| self.exact_digits(year_end + 1, 2))??;
        let day_end =
            (self.at(month_end) == b'-').then(|| self.exact_digits(month_end + 1, 2))??;
        let hour_end = (self.at(day_end) == b'T').then(|| self.exact_digits(day_end + 1, 2))??;
        let min_end = (self.at(hour_end) == b':').then(|| self.exact_digits(hour_end + 1, 2))??;
        (self.at(min_end) == b':').then(|| self.exact_digits(min_end + 1, 2))?
    }

    /// `\b\d{4}-\d{2}-\d{2}(?:T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:\+\d{2}:?\d{2}|Z)?
    /// )?\b`.
    pub(super) fn datetime(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let year_end = self.exact_digits(p, 4)?;
        let month_end =
            (self.at(year_end) == b'-').then(|| self.exact_digits(year_end + 1, 2))??;
        let date_end =
            (self.at(month_end) == b'-').then(|| self.exact_digits(month_end + 1, 2))??;

        let mut candidates = [None; 4];
        candidates[0] = Some(date_end);

        if let Some(time_end) = self.starts_iso_datetime(p) {
            candidates[1] = Some(time_end);

            let mut cur = time_end;
            if self.at(cur) == b'.' {
                let frac = self.digit_end(cur + 1);
                if frac > cur + 1 {
                    cur = frac;
                    candidates[2] = Some(cur);
                }
            }
            if let Some(tz_end) = self.datetime_tz(cur) {
                candidates[3] = Some(tz_end);
            }
        }

        candidates
            .into_iter()
            .rev()
            .flatten()
            .find(|&end| self.boundary(end))
    }

    /// `(?:\+\d{2}:?\d{2}|Z)` at `i`.
    fn datetime_tz(&self, i: usize) -> Option<usize> {
        match self.at(i) {
            b'Z' => Some(i + 1),
            b'+' => {
                let hh = self.exact_digits(i + 1, 2)?;
                let sep = hh + usize::from(self.at(hh) == b':');
                self.exact_digits(sep, 2)
            }
            _ => None,
        }
    }

    /// The end of `[_\d]*+` starting at `i`.
    fn digits_or_underscores_end(&self, mut i: usize) -> usize {
        let start = i;
        while i < self.lim() {
            let b = self.at(i);
            if b == b'_' || b.is_ascii_digit() {
                i += 1;
                continue;
            }
            if b >= 0x80
                && let Some((c, next)) = self.char_at(i)
                && is_digit(c)
            {
                i = next;
                continue;
            }
            break;
        }
        self.spend(i - start);
        i
    }

    /// Case-insensitive ASCII prefix match at `i`.
    fn lit_ci(&self, i: usize, lower: &[u8]) -> Option<usize> {
        let slice = self.s.get(i..i + lower.len())?;
        slice.eq_ignore_ascii_case(lower).then_some(i + lower.len())
    }

    /// Optional unit suffix `(?i:ns|us|µs|ms|...)` at `i`.
    fn number_unit(&self, i: usize) -> Option<usize> {
        if let Some((c, next)) = self.char_at(i)
            && matches!(c, 'µ' | 'μ' | 'Μ')
            && matches!(self.at(next), b's' | b'S')
        {
            return Some(next + 1);
        }
        NUMBER_UNITS.iter().find_map(|unit| self.lit_ci(i, unit))
    }

    /// `(?:(?![.\w])|(?=\.\.))` at `end`.
    fn number_end_ok(&self, end: usize) -> bool {
        (self.at(end) != b'.' && self.word_at(end).is_none()) || self.starts(end, b"..")
    }

    /// `(?<![-\w])_*+[-+]?_*+(?:(?i:NaN|infinity|inf)_*+|(?:\d[_\d]*+\.?|\._*+\
    /// d)[_\d]*+(?i:E_*+[-+]?_*+\d[_\d]*+)?)(?i:ns|us|µs|...)?(?:(?![.\w])|(?=\
    /// .\.))`.
    pub(super) fn number(&self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'-') || self.word_before(p) {
            return None;
        }
        let mut i = self.skip(p, |b| b == b'_');
        if matches!(self.at(i), b'-' | b'+') {
            i += 1;
        }
        i = self.skip(i, |b| b == b'_');

        if let Some(kw_end) = self
            .lit_ci(i, b"nan")
            .or_else(|| self.lit_ci(i, b"infinity"))
            .or_else(|| self.lit_ci(i, b"inf"))
        {
            let body_end = self.skip(kw_end, |b| b == b'_');
            let end = self.number_unit(body_end).unwrap_or(body_end);
            self.number_end_ok(end).then_some(end)
        } else {
            let (body_end, dot_backtrack) = self.number_mantissa(i)?;
            let exp_end = self.number_exponent(body_end).unwrap_or(body_end);
            let end = self.number_unit(exp_end).unwrap_or(exp_end);
            if self.number_end_ok(end) {
                Some(end)
            } else {
                // Backtrack `\.?` before `..` (e.g. `1..10`) when nothing
                // followed the dot.
                dot_backtrack
                    .filter(|&before_dot| exp_end == body_end && self.number_end_ok(before_dot))
            }
        }
    }

    /// `(?:\d[_\d]*+\.?|\._*+\d)[_\d]*+`, returning `(end,
    /// optional_before_dot)`.
    fn number_mantissa(&self, i: usize) -> Option<(usize, Option<usize>)> {
        if let Some(d1) = self.exact_digits(i, 1) {
            let int_end = self.digits_or_underscores_end(d1);
            if self.at(int_end) == b'.' {
                let frac_end = self.digits_or_underscores_end(int_end + 1);
                let backtrack = (frac_end == int_end + 1).then_some(int_end);
                Some((frac_end, backtrack))
            } else {
                Some((int_end, None))
            }
        } else if self.at(i) == b'.' {
            let after_us = self.skip(i + 1, |b| b == b'_');
            let d1 = self.exact_digits(after_us, 1)?;
            Some((self.digits_or_underscores_end(d1), None))
        } else {
            None
        }
    }

    /// `(?i:E_*+[-+]?_*+\d[_\d]*+)` at `i`.
    fn number_exponent(&self, i: usize) -> Option<usize> {
        if !matches!(self.at(i), b'e' | b'E') {
            return None;
        }
        let mut j = self.skip(i + 1, |b| b == b'_');
        if matches!(self.at(j), b'-' | b'+') {
            j += 1;
        }
        j = self.skip(j, |b| b == b'_');
        let d1 = self.exact_digits(j, 1)?;
        Some(self.digits_or_underscores_end(d1))
    }

    /// `(?<![-\w])_*+0_*+<prefix>_*+<digit>[_<digit>]*+(?![.\w])`.
    pub(super) fn number_radix(
        &self,
        p: usize,
        prefix: u8,
        is_radix_digit: impl Fn(u8) -> bool,
    ) -> Option<usize> {
        if self.prev_is(p, b'-') || self.word_before(p) {
            return None;
        }
        let i = self.skip(p, |b| b == b'_');
        let i = (self.at(i) == b'0').then_some(i + 1)?;
        let i = self.skip(i, |b| b == b'_');
        let i = (self.at(i) == prefix).then_some(i + 1)?;
        let i = self.skip(i, |b| b == b'_');
        if !is_radix_digit(self.at(i)) {
            return None;
        }
        let end = self.skip(i + 1, |b| b == b'_' || is_radix_digit(b));
        (self.at(end) != b'.' && self.word_at(end).is_none()).then_some(end)
    }
}
