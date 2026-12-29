//! The matchers: for each regular expression of the Log grammar, the function
//! that decides whether it matches at a position and where.

use memchr::memchr;

use super::{engine::Lexer, grammar::Pattern};
use crate::{classes, rules::Chars};

/// Case-sensitive words for `RootAt3` (`DEBUG`, `Debug`).
const DEBUG_WORDS: &[&[u8]] = &[b"DEBUG", b"Debug"];
/// Case-sensitive words for `RootAt6`.
const INFO_WORDS: &[&[u8]] = &[b"HINT", b"INFO", b"INFORMATION", b"Info", b"NOTICE", b"II"];
/// Case-sensitive words for `RootAt9`.
const WARN_WORDS: &[&[u8]] = &[b"WARNING", b"WARN", b"Warn", b"WW"];
/// Case-sensitive words for `RootAt12`.
const ERROR_WORDS: &[&[u8]] = &[
    b"ALERT",
    b"CRITICAL",
    b"EMERGENCY",
    b"ERROR",
    b"FAILURE",
    b"FAIL",
    b"Fatal",
    b"FATAL",
    b"Error",
    b"EE",
];

/// Bracketed verbose levels for `RootAt1`, lowercase.
const BRACKET_VERBOSE: &[&[u8]] = &[b"verbose", b"verb", b"vrb", b"vb", b"v"];
/// Bracketed debug levels for `RootAt4`, lowercase.
const BRACKET_DEBUG: &[&[u8]] = &[b"debug", b"dbug", b"dbg", b"de", b"d"];
/// Bracketed info levels for `RootAt7`, lowercase.
const BRACKET_INFO: &[&[u8]] = &[b"information", b"info", b"inf", b"in", b"i"];
/// Bracketed warning levels for `RootAt10`, lowercase.
const BRACKET_WARN: &[&[u8]] = &[b"warning", b"warn", b"wrn", b"wn", b"w"];
/// Bracketed error levels for `RootAt13`, lowercase.
const BRACKET_ERROR: &[&[u8]] = &[
    b"error", b"eror", b"err", b"er", b"e", b"fatal", b"fatl", b"ftl", b"fa", b"f",
];

/// Matches one ASCII letter case-insensitively, plus `\u{017f}` (`ſ`) for
/// `b's'`.
fn ci_letter_end(lexer: &Lexer<'_>, i: usize, lower: u8) -> Option<usize> {
    if let Some(&b) = lexer.s.get(i) {
        if b < 0x80 {
            return (b.to_ascii_lowercase() == lower).then_some(i + 1);
        }
        if lower == b's'
            && let Some(('\u{017f}', next)) = lexer.char_at(i)
        {
            return Some(next);
        }
    }
    None
}

/// Matches a lowercase ASCII word case-insensitively (with `ſ` folding to `s`).
fn ci_lit(lexer: &Lexer<'_>, mut i: usize, lower: &[u8]) -> Option<usize> {
    for &ch in lower {
        i = ci_letter_end(lexer, i, ch)?;
    }
    Some(i)
}

impl Lexer<'_> {
    /// Whether `pattern` matches at `p`, and where its match ends.
    pub(super) fn matcher(&self, pattern: Pattern, p: usize) -> Option<usize> {
        match pattern {
            Pattern::RootAt0 => self.match_trace(p),
            Pattern::RootAt1 => self.match_bracket_level(p, BRACKET_VERBOSE),
            Pattern::RootAt2 => self.match_leading_letter(p, b'V'),
            Pattern::RootAt3 => self.match_level_or_colon(p, DEBUG_WORDS, &[b"debug"]),
            Pattern::RootAt4 => self.match_bracket_level(p, BRACKET_DEBUG),
            Pattern::RootAt5 => self.match_leading_letter(p, b'D'),
            Pattern::RootAt6 => {
                self.match_level_or_colon(p, INFO_WORDS, &[b"info", b"information"])
            }
            Pattern::RootAt7 => self.match_bracket_level(p, BRACKET_INFO),
            Pattern::RootAt8 => self.match_leading_letter(p, b'I'),
            Pattern::RootAt9 => self.match_level_or_colon(p, WARN_WORDS, &[b"warning"]),
            Pattern::RootAt10 => self.match_bracket_level(p, BRACKET_WARN),
            Pattern::RootAt11 => self.match_leading_letter(p, b'W'),
            Pattern::RootAt12 => self.match_level_or_colon(p, ERROR_WORDS, &[b"error"]),
            Pattern::RootAt13 => self.match_bracket_level(p, BRACKET_ERROR),
            Pattern::RootAt14 => self.match_leading_letter(p, b'E'),
            Pattern::RootAt15 => self.match_iso_date(p),
            Pattern::RootAt16 => self.match_dmy_date(p),
            Pattern::RootAt17 => self.match_colon_time(p),
            Pattern::RootAt18 => self.match_compact_time(p),
            Pattern::RootAt19 => self.match_hex_hash(p),
            Pattern::RootAt20 => self.match_uuid(p),
            Pattern::RootAt21 => self.match_hex_separated(p),
            Pattern::RootAt22 => self.match_number_or_literal(p),
            Pattern::RootAt23 => self.match_hex_0x(p),
            Pattern::RootAt24 => self.match_double_quoted(p),
            Pattern::RootAt25 => self.match_single_quoted(p),
            Pattern::RootAt26 => self.match_exception_name(p),
            Pattern::RootAt27 => self.match_stack_at(p),
            Pattern::RootAt27End => (p == self.lim()).then_some(p),
            Pattern::RootAt28 => self.match_url(p),
            Pattern::RootAt29 => self.match_dotted_ident(p),
        }
    }

    /// Matches `\b([Tt]race|TRACE)\b:?`.
    fn match_trace(&self, p: usize) -> Option<usize> {
        let end = self.word_in(p, &[b"Trace", b"trace", b"TRACE"])?;
        Some(end + usize::from(self.s.get(end) == Some(&b':')))
    }

    /// Matches `(?i)\[(<levels>)]`.
    fn match_bracket_level(&self, p: usize, levels: &[&[u8]]) -> Option<usize> {
        if self.s.get(p) != Some(&b'[') {
            return None;
        }
        for &word in levels {
            if let Some(end) = ci_lit(self, p + 1, word)
                && self.s.get(end) == Some(&b']')
            {
                return Some(end + 1);
            }
        }
        None
    }

    /// Matches `(?<=^[p\s\d]*)\b<letter>\b`.
    fn match_leading_letter(&self, p: usize, letter: u8) -> Option<usize> {
        if self.s.get(p) != Some(&letter) || !self.boundary(p) || !self.boundary(p + 1) {
            return None;
        }
        let mut i = 0;
        while i < p {
            let (c, next) = self.char_at(i)?;
            if !(c == 'p' || classes::is_space(c) || classes::is_digit(c)) {
                self.spend(next);
                return None;
            }
            i = next;
        }
        self.spend(p);
        Some(p + 1)
    }

    /// Matches `\b(<exact>)\b|(?i)\b(<ci_words>):`.
    fn match_level_or_colon(&self, p: usize, exact: &[&[u8]], ci_words: &[&[u8]]) -> Option<usize> {
        self.word_in(p, exact).or_else(|| {
            self.boundary(p).then(|| {
                ci_words.iter().find_map(|&word| {
                    let end = ci_lit(self, p, word)?;
                    (self.s.get(end) == Some(&b':')).then_some(end + 1)
                })
            })?
        })
    }

    /// Advances by `count` Unicode `\d` digits starting at `p`.
    fn scan_digits(&self, mut i: usize, count: usize) -> Option<usize> {
        for _ in 0..count {
            let (c, next) = self.char_at(i)?;
            if !classes::is_digit(c) {
                return None;
            }
            i = next;
        }
        Some(i)
    }

    /// Advances by 1 or 2 Unicode `\d` digits; returns `(after_one,
    /// after_two)`.
    fn scan_one_or_two_digits(&self, p: usize) -> Option<(usize, Option<usize>)> {
        let one = self.scan_digits(p, 1)?;
        let two = self.scan_digits(one, 1);
        Some((one, two))
    }

    /// Matches `\b\d{4}-\d{2}-\d{2}(?=T|\b)`.
    fn match_iso_date(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let year_end = self.scan_digits(p, 4)?;
        let month_start = (self.s.get(year_end) == Some(&b'-')).then_some(year_end + 1)?;
        let month_end = self.scan_digits(month_start, 2)?;
        let day_start = (self.s.get(month_end) == Some(&b'-')).then_some(month_end + 1)?;
        let end = self.scan_digits(day_start, 2)?;
        (self.s.get(end) == Some(&b'T') || self.boundary(end)).then_some(end)
    }

    /// Matches `(?<=(^|\s))\d{2}[^\w\s]\d{2}[^\w\s]\d{4}\b`.
    fn match_dmy_date(&self, p: usize) -> Option<usize> {
        let ok_before = p == 0 || self.char_before(p).is_some_and(classes::is_space);
        let first_end = ok_before.then(|| self.scan_digits(p, 2))??;
        let (sep1, second_start) = self.char_at(first_end)?;
        let second_end = (!classes::is_word(sep1) && !classes::is_space(sep1))
            .then(|| self.scan_digits(second_start, 2))??;
        let (sep2, year_start) = self.char_at(second_end)?;
        let end = (!classes::is_word(sep2) && !classes::is_space(sep2))
            .then(|| self.scan_digits(year_start, 4))??;
        self.boundary(end).then_some(end)
    }

    /// Matches `(Z| ?[-+]\d{1,2}:\d{2})` at `i` with `\b` at its end.
    fn match_colon_tz(&self, i: usize) -> Option<usize> {
        if self.s.get(i) == Some(&b'Z') {
            return self.boundary(i + 1).then_some(i + 1);
        }
        let j = i + usize::from(self.s.get(i) == Some(&b' '));
        if !self.s.get(j).is_some_and(|&b| matches!(b, b'-' | b'+')) {
            return None;
        }
        let (one, two) = self.scan_one_or_two_digits(j + 1)?;
        for after_h in [two, Some(one)].into_iter().flatten() {
            if self.s.get(after_h) == Some(&b':')
                && let Some(end) = self.scan_digits(after_h + 1, 2)
                && self.boundary(end)
            {
                return Some(end);
            }
        }
        None
    }

    /// Matches `T?\d{1,2}:\d{2}(:\d{2}([,.]\d+)?)?(Z| ?[-+]\d{1,2}:\d{2})?\b`.
    fn match_colon_time(&self, p: usize) -> Option<usize> {
        let start = p + usize::from(self.s.get(p) == Some(&b'T'));
        let (one, two) = self.scan_one_or_two_digits(start)?;
        let mut hm_end = None;
        for after_h in [two, Some(one)].into_iter().flatten() {
            if self.s.get(after_h) == Some(&b':')
                && let Some(m_end) = self.scan_digits(after_h + 1, 2)
            {
                hm_end = Some(m_end);
                break;
            }
        }
        let hm_end = hm_end?;
        let mut sec_end = None;
        let mut frac_end = None;
        if self.s.get(hm_end) == Some(&b':')
            && let Some(s_end) = self.scan_digits(hm_end + 1, 2)
        {
            sec_end = Some(s_end);
            if self.s.get(s_end).is_some_and(|&b| matches!(b, b',' | b'.')) {
                let d_end = self.digit_end(s_end + 1);
                if d_end > s_end + 1 {
                    frac_end = Some(d_end);
                }
            }
        }
        for base in [frac_end, sec_end, Some(hm_end)].into_iter().flatten() {
            if let Some(tz_end) = self.match_colon_tz(base) {
                return Some(tz_end);
            }
            if self.boundary(base) {
                return Some(base);
            }
        }
        None
    }

    /// Matches `(Z| ?[-+]\d{1,2}\d{2})` at `i` with `\b` at its end.
    fn match_compact_tz(&self, i: usize) -> Option<usize> {
        if self.s.get(i) == Some(&b'Z') {
            return self.boundary(i + 1).then_some(i + 1);
        }
        let j = i + usize::from(self.s.get(i) == Some(&b' '));
        if !self.s.get(j).is_some_and(|&b| matches!(b, b'-' | b'+')) {
            return None;
        }
        let d3 = self.scan_digits(j + 1, 3)?;
        let d4 = self.scan_digits(d3, 1);
        [d4, Some(d3)]
            .into_iter()
            .flatten()
            .find(|&end| self.boundary(end))
    }

    /// Matches `T\d{2}\d{2}(\d{2}([,.]\d+)?)?(Z| ?[-+]\d{1,2}\d{2})?\b`.
    fn match_compact_time(&self, p: usize) -> Option<usize> {
        if self.s.get(p) != Some(&b'T') {
            return None;
        }
        let hm_end = self.scan_digits(p + 1, 4)?;
        let sec_end = self.scan_digits(hm_end, 2);
        let frac_end = sec_end.and_then(|s_end| {
            let has_sep = self.s.get(s_end).is_some_and(|&b| matches!(b, b',' | b'.'));
            if !has_sep {
                return None;
            }
            let d_end = self.digit_end(s_end + 1);
            (d_end > s_end + 1).then_some(d_end)
        });
        for base in [frac_end, sec_end, Some(hm_end)].into_iter().flatten() {
            if let Some(tz_end) = self.match_compact_tz(base) {
                return Some(tz_end);
            }
            if self.boundary(base) {
                return Some(base);
            }
        }
        None
    }

    /// Scans a run of ASCII hex digits `\h` from `p`.
    fn hex_end(&self, mut i: usize) -> usize {
        while self.s.get(i).is_some_and(u8::is_ascii_hexdigit) {
            i += 1;
        }
        i
    }

    /// Advances by `count` ASCII hex digits `\h`.
    fn scan_hex(&self, p: usize, count: usize) -> Option<usize> {
        let slice = self.s.get(p..p + count)?;
        slice.iter().all(u8::is_ascii_hexdigit).then_some(p + count)
    }

    /// Matches `\b(\h{40}|\h{10}|\h{7})\b`.
    fn match_hex_hash(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let end = self.hex_end(p);
        let len = end - p;
        (matches!(len, 7 | 10 | 40) && self.boundary(end)).then_some(end)
    }

    /// Matches `\b\h{8}-?(\h{4}-?){3}\h{12}\b`.
    fn match_uuid(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let mut i = self.scan_hex(p, 8)?;
        i += usize::from(self.s.get(i) == Some(&b'-'));
        for _ in 0..3 {
            i = self.scan_hex(i, 4)?;
            i += usize::from(self.s.get(i) == Some(&b'-'));
        }
        let end = self.scan_hex(i, 12)?;
        self.boundary(end).then_some(end)
    }

    /// Matches `\b(\h{2,}[-:])+\h{2,}+\b`.
    fn match_hex_separated(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let mut i = self.hex_end(p);
        if i - p < 2 {
            return None;
        }
        let mut best = None;
        while self.s.get(i).is_some_and(|&b| matches!(b, b'-' | b':')) {
            let next_start = i + 1;
            let next_end = self.hex_end(next_start);
            if next_end - next_start < 2 {
                break;
            }
            i = next_end;
            if self.boundary(i) {
                best = Some(i);
            }
        }
        self.spend(i - p);
        best
    }

    /// Matches `\b([0-9]+|true|false|null)\b`.
    fn match_number_or_literal(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        if self.s.get(p).is_some_and(u8::is_ascii_digit) {
            let mut end = p + 1;
            while self.s.get(end).is_some_and(u8::is_ascii_digit) {
                end += 1;
            }
            self.spend(end - p);
            return self.boundary(end).then_some(end);
        }
        self.word_in(p, &[b"true", b"false", b"null"])
    }

    /// Matches `\b(0x\h+)\b`.
    fn match_hex_0x(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) || !self.starts(p, b"0x") {
            return None;
        }
        let end = self.hex_end(p + 2);
        self.spend(end - p);
        (end > p + 2 && self.boundary(end)).then_some(end)
    }

    /// Matches `"[^"]*"`.
    fn match_double_quoted(&self, p: usize) -> Option<usize> {
        let tail = self.s.get(p + 1..)?;
        if self.s.get(p) != Some(&b'"') {
            return None;
        }
        let rel = memchr(b'"', tail)?;
        self.spend(rel + 2);
        Some(p + 2 + rel)
    }

    /// Matches `(?<!\w)'[^']*'`.
    fn match_single_quoted(&self, p: usize) -> Option<usize> {
        let tail = self.s.get(p + 1..)?;
        if self.s.get(p) != Some(&b'\'') || self.word_before(p) {
            return None;
        }
        let rel = memchr(b'\'', tail)?;
        self.spend(rel + 2);
        Some(p + 2 + rel)
    }

    /// Matches `\b([.A-Za-z]*Exception)\b`.
    fn match_exception_name(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let mut run_end = p;
        while self
            .s
            .get(run_end)
            .is_some_and(|&b| b == b'.' || b.is_ascii_alphabetic())
        {
            run_end += 1;
        }
        self.spend(run_end - p);
        let suffix = b"Exception";
        if run_end < p + suffix.len() {
            return None;
        }
        let mut end = run_end;
        while end >= p + suffix.len() {
            let start = end - suffix.len();
            if self.s.get(start..end) == Some(suffix) && self.boundary(end) {
                return Some(end);
            }
            end -= 1;
        }
        None
    }

    /// Matches `^[\t ]*at[\t ]`.
    fn match_stack_at(&self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let mut i = 0;
        while self.s.get(i).is_some_and(|&b| matches!(b, b'\t' | b' ')) {
            i += 1;
        }
        self.spend(i);
        let after = self.lit(i, b"at")?;
        self.s
            .get(after)
            .is_some_and(|&b| matches!(b, b'\t' | b' '))
            .then_some(after + 1)
    }

    /// Matches `\b[a-z]+://\S+\b/?`.
    fn match_url(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let mut i = p;
        while self.s.get(i).is_some_and(u8::is_ascii_lowercase) {
            i += 1;
        }
        if i == p {
            return None;
        }
        let after_scheme = self.lit(i, b"://")?;
        let mut run_end = after_scheme;
        while run_end < self.lim() && self.space_at(run_end) == 0 {
            let (_, next) = self.char_at(run_end)?;
            run_end = next;
        }
        self.spend(run_end - p);
        let mut q = run_end;
        while q > after_scheme {
            if self.boundary(q) {
                return Some(q + usize::from(self.s.get(q) == Some(&b'/')));
            }
            q = self.char_start_before(q);
        }
        None
    }

    /// Whether the character at `i` is `/` or `\` or `\w`.
    fn is_path_or_word_at(&self, i: usize) -> bool {
        match self.s.get(i) {
            Some(&b) if b < 0x80 => matches!(b, b'/' | b'\\') || classes::is_ascii_word(b),
            Some(_) => self.char_at(i).is_some_and(|(c, _)| classes::is_word(c)),
            None => false,
        }
    }

    /// Whether the character before `i` is `/` or `\` or `\w`.
    fn is_path_or_word_before(&self, i: usize) -> bool {
        match i.checked_sub(1).and_then(|k| self.s.get(k)) {
            Some(&b) if b < 0x80 => matches!(b, b'/' | b'\\') || classes::is_ascii_word(b),
            Some(_) => self.char_before(i).is_some_and(classes::is_word),
            None => false,
        }
    }

    /// Scans `[-\w]+` starting at `p`.
    fn scan_dash_word(&self, p: usize) -> Option<usize> {
        let mut i = p;
        while let Some(&b) = self.s.get(i) {
            if b < 0x80 {
                if b == b'-' || classes::is_ascii_word(b) {
                    i += 1;
                } else {
                    break;
                }
            } else if let Some(width) = self.word_at(i) {
                i += width;
            } else {
                break;
            }
        }
        (i > p).then_some(i)
    }

    /// Matches `(?<![/\\\w])([-\w]+\.)+([-\w])+(?![/\\\w])`.
    fn match_dotted_ident(&self, p: usize) -> Option<usize> {
        if self.is_path_or_word_before(p) {
            return None;
        }
        let first_dot = self.scan_dash_word(p)?;
        self.spend(first_dot - p);
        if self.s.get(first_dot) != Some(&b'.') {
            return None;
        }
        let mut end = self.scan_dash_word(first_dot + 1)?;
        while self.s.get(end) == Some(&b'.') {
            let Some(next) = self.scan_dash_word(end + 1) else {
                break;
            };
            end = next;
        }
        self.spend(end - first_dot);
        let mut q = end;
        while q > first_dot + 1 {
            if !self.prev_is(q, b'.') && !self.is_path_or_word_at(q) {
                return Some(q);
            }
            q = self.char_start_before(q);
        }
        None
    }
}
