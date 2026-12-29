//! The matchers: for each regular expression of the Systemd grammar, the
//! function that decides whether it matches at a position and where.
//! A matcher records the capture groups the grammar names with
//! [`Lexer::capture`]. The engine names them.

use memchr::memchr;

use super::{
    engine::Lexer,
    grammar::Pattern,
    tables::{
        BOOLEANS, CALENDAR_SHORTHANDS, CAPABILITIES, CAPABILITY_KEYS, DEPRECATED_KEYS, EXEC_KEYS,
        KNOWN_SECTIONS, RESTART_OPTIONS, TYPE_OPTIONS,
    },
};
use crate::classes;

impl Lexer<'_> {
    /// Whether `pattern` matches at `p`, and where its match ends.
    pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        match pattern {
            Pattern::CommentsAt0 => self.match_comment(p),
            Pattern::RootAt1 => self.match_named_assignment(p, DEPRECATED_KEYS),
            Pattern::RootAt2 => self.match_named_assignment(p, &[b"Environment"]),
            Pattern::RootAt3 => self.match_named_assignment(p, &[b"OnCalendar"]),
            Pattern::RootAt4 => self.match_named_assignment(p, CAPABILITY_KEYS),
            Pattern::RootAt5 => self.match_named_assignment(p, &[b"Restart"]),
            Pattern::RootAt6 => self.match_named_assignment(p, &[b"Type"]),
            Pattern::RootAt7 => self.match_named_assignment(p, EXEC_KEYS),
            Pattern::RootAt8 => self.match_generic_assignment(p),
            Pattern::RootAt1End
            | Pattern::RootAt2End
            | Pattern::RootAt3End
            | Pattern::RootAt4End
            | Pattern::RootAt5End
            | Pattern::RootAt6End
            | Pattern::RootAt7End
            | Pattern::RootAt8End => self.match_unescaped_eol(p),
            Pattern::RootAt2At1 => self.match_env_binding(p),
            Pattern::VariablesAt0 => self.match_dollar_var(p),
            Pattern::VariablesAt1 => self.match_braced_var(p),
            Pattern::VariablesAt2 => self.starts(p, b"%%").then_some(p + 2),
            Pattern::VariablesAt3 => self.match_specifier(p),
            Pattern::QuotedStringAt0 => self.match_quote_begin(p, b'\''),
            Pattern::QuotedStringAt0End => self.match_quote_end(p, b'\''),
            Pattern::QuotedStringAt1 => self.match_quote_begin(p, b'"'),
            Pattern::QuotedStringAt1End => self.match_quote_end(p, b'"'),
            Pattern::QuotedStringAt0At0 | Pattern::QuotedStringAt1At0 => self.match_escape(p),
            Pattern::BooleansAt0 => self.match_boolean(p),
            Pattern::TimeSpansAt0 => self.match_time_span(p),
            Pattern::SizesAt0 => self.match_size(p),
            Pattern::SizesAt1 => self.match_infinity(p),
            Pattern::NumbersAt0 => self.match_number(p),
            Pattern::CalendarShorthandsAt0 => self.match_word_from(p, CALENDAR_SHORTHANDS),
            Pattern::CapabilitiesAt0 => self.match_capability(p),
            Pattern::RestartOptionsAt0 => self.match_word_from(p, RESTART_OPTIONS),
            Pattern::TypeOptionsAt0 => self.match_word_from(p, TYPE_OPTIONS),
            Pattern::ExecutablePrefixesAt0 => self.match_exec_prefix(p),
            Pattern::SectionsAt0 => self.match_known_section(p),
            Pattern::SectionsAt1 => self.match_unknown_section(p),
        }
    }

    /// Matches `^\s*[#;].*\n`.
    fn match_comment(&self, p: usize) -> Option<usize> {
        if p != 0 || !self.nl {
            return None;
        }
        let i = self.skip_spaces(0);
        matches!(self.s.get(i), Some(b'#' | b';')).then_some(self.lim() + 1)
    }

    /// Matches `(?<!\\)\n`.
    fn match_unescaped_eol(&self, p: usize) -> Option<usize> {
        (p == self.lim() && self.nl && self.prev(p) != Some(b'\\')).then_some(p + 1)
    }

    /// Matches `^\s*(<keys>)\s*(=)[\t ]*`.
    fn match_named_assignment(&mut self, p: usize, keys: &[&[u8]]) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let key_start = self.skip_spaces(0);
        let key = keys.iter().find(|&&k| self.starts(key_start, k))?;
        let key_end = key_start + key.len();
        self.finish_assignment(key_start, key_end)
    }

    /// Matches `^\s*([-.\w]+)\s*(=)[\t ]*`.
    fn match_generic_assignment(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let key_start = self.skip_spaces(0);
        let key_end = self.scan_key_word(key_start)?;
        self.finish_assignment(key_start, key_end)
    }

    /// Finishes `\s*(=)[\t ]*` after a directive key and records groups 1 and
    /// 2.
    fn finish_assignment(&mut self, key_start: usize, key_end: usize) -> Option<usize> {
        let eq = self.skip_spaces(key_end);
        if self.s.get(eq) != Some(&b'=') {
            return None;
        }
        let end = self.skip_hws(eq + 1);
        self.capture(1, key_start, key_end);
        self.capture(2, eq, eq + 1);
        Some(end)
    }

    /// Matches `(?<=\G|["'\s])([0-9A-Z_a-z]+)(=)(?=[^"'\s])`.
    fn match_env_binding(&mut self, p: usize) -> Option<usize> {
        let ok_before = self.at_g(p)
            || self
                .char_before(p)
                .is_some_and(|c| matches!(c, '"' | '\'') || classes::is_space(c));
        let eq = if ok_before {
            self.skip(p, is_ascii_word)
        } else {
            return None;
        };
        let valid = eq > p
            && self.s.get(eq) == Some(&b'=')
            && self
                .char_at(eq + 1)
                .is_some_and(|(c, _)| !matches!(c, '"' | '\'') && !classes::is_space(c));
        valid.then(|| {
            self.capture(1, p, eq);
            self.capture(2, eq, eq + 1);
            eq + 1
        })
    }

    /// Matches `(\$)([0-9A-Z_a-z]+)\b`.
    fn match_dollar_var(&mut self, p: usize) -> Option<usize> {
        if self.s.get(p) != Some(&b'$') {
            return None;
        }
        let end = self.skip(p + 1, is_ascii_word);
        (end > p + 1 && !self.word_at(end)).then(|| {
            self.capture(1, p, p + 1);
            self.capture(2, p + 1, end);
            end
        })
    }

    /// Matches `(\$\{)([0-9A-Z_a-z]+)(})`.
    fn match_braced_var(&mut self, p: usize) -> Option<usize> {
        if !self.starts(p, b"${") {
            return None;
        }
        let end = self.skip(p + 2, is_ascii_word);
        (end > p + 2 && self.s.get(end) == Some(&b'}')).then(|| {
            self.capture(1, p, p + 2);
            self.capture(2, p + 2, end);
            self.capture(3, end, end + 1);
            end + 1
        })
    }

    /// Matches `%[ABCEG-JLMNPS-Wabf-jl-ps-w]\b`.
    fn match_specifier(&self, p: usize) -> Option<usize> {
        if self.s.get(p) != Some(&b'%') {
            return None;
        }
        let spec = *self.s.get(p + 1)?;
        let is_spec = matches!(
            spec,
            b'A'..=b'C'
                | b'E'
                | b'G'..=b'J'
                | b'L'..=b'N'
                | b'P'
                | b'S'..=b'W'
                | b'a'..=b'b'
                | b'f'..=b'j'
                | b'l'..=b'p'
                | b's'..=b'w'
        );
        (is_spec && !self.word_at(p + 2)).then_some(p + 2)
    }

    /// Matches `(?<=\G|\s)'` or `(?<=\G|\s)"`.
    fn match_quote_begin(&self, p: usize, quote: u8) -> Option<usize> {
        let ok = self.s.get(p) == Some(&quote)
            && (self.at_g(p) || self.char_before(p).is_some_and(classes::is_space));
        ok.then_some(p + 1)
    }

    /// Matches `[\n']` or `[\n"]`.
    fn match_quote_end(&self, p: usize, quote: u8) -> Option<usize> {
        (self.s.get(p) == Some(&quote) || (p == self.lim() && self.nl)).then_some(p + 1)
    }

    /// Matches `\\(?:[\n"'\\abfnrstv]|x\h{2}|[0-8]{3}|u\h{4}|U\h{8})`.
    fn match_escape(&self, p: usize) -> Option<usize> {
        if self.s.get(p) != Some(&b'\\') {
            return None;
        }
        if p + 1 == self.lim() && self.nl {
            return Some(p + 2);
        }
        match *self.s.get(p + 1)? {
            b'"' | b'\'' | b'\\' | b'a' | b'b' | b'f' | b'n' | b'r' | b's' | b't' | b'v' => {
                Some(p + 2)
            }
            b'x' => self.match_hex_digits(p + 2, 2),
            b'u' => self.match_hex_digits(p + 2, 4),
            b'U' => self.match_hex_digits(p + 2, 8),
            b'0'..=b'8' => self
                .s
                .get(p + 1..p + 4)
                .filter(|bytes| bytes.iter().all(|b| matches!(b, b'0'..=b'8')))
                .map(|_| p + 4),
            _ => None,
        }
    }

    /// Matches exactly `len` ASCII hexadecimal digits starting at `p`.
    fn match_hex_digits(&self, p: usize, len: usize) -> Option<usize> {
        self.s
            .get(p..p + len)
            .filter(|bytes| bytes.iter().all(u8::is_ascii_hexdigit))
            .map(|_| p + len)
    }

    /// Matches `\b(?<![-./])(true|false|on|off|yes|no)(?![-./])\b`.
    fn match_boolean(&self, p: usize) -> Option<usize> {
        let ok_before = !self.word_before(p)
            && !self
                .prev(p)
                .is_some_and(|b| matches!(b, b'-' | b'.' | b'/'));
        if !ok_before {
            return None;
        }
        let word = BOOLEANS.iter().find(|&&w| self.starts(p, w))?;
        let end = p + word.len();
        let ok_after = !self.word_at(end)
            && !self
                .s
                .get(end)
                .is_some_and(|b| matches!(b, b'-' | b'.' | b'/'));
        ok_after.then_some(end)
    }

    /// Matches `\b(?:\d+(?:[uμ]s(?:ec)?|ms(?:ec)?|...))+\b`.
    fn match_time_span(&self, p: usize) -> Option<usize> {
        if self.word_before(p) || !self.char_at(p).is_some_and(|(c, _)| classes::is_digit(c)) {
            return None;
        }
        let mut i = p;
        loop {
            let digits_end = self.skip_digits(i);
            if digits_end == i {
                break;
            }
            match self.match_time_unit(digits_end) {
                Some(unit_end) => i = unit_end,
                None => break,
            }
        }
        (i > p && !self.word_at(i)).then_some(i)
    }

    /// Matches one systemd time-span unit starting at `p`.
    fn match_time_unit(&self, p: usize) -> Option<usize> {
        let units: &[&[u8]] = match *self.s.get(p)? {
            b'u' => &[b"usec", b"us"],
            0xce => &["μsec".as_bytes(), "μs".as_bytes()],
            b'm' => &[
                b"msec", b"ms", b"minutes", b"minute", b"min", b"months", b"month", b"m",
            ],
            b's' => &[b"seconds", b"second", b"sec", b"s"],
            b'h' => &[b"hours", b"hour", b"hr", b"h"],
            b'd' => &[b"days", b"day", b"d"],
            b'w' => &[b"weeks", b"w"],
            b'M' => &[b"M"],
            b'y' => &[b"years", b"year", b"y"],
            _ => return None,
        };
        units
            .iter()
            .find(|&&u| self.starts(p, u))
            .map(|u| p + u.len())
    }

    /// Matches `(?<=[=\s])\d+(?:\.\d+)?[GKMT](?=[:\s]|$)`.
    fn match_size(&self, p: usize) -> Option<usize> {
        if !self.eq_or_space_before(p) {
            return None;
        }
        let num_end = self.scan_decimal(p)?;
        let unit = self
            .s
            .get(num_end)
            .is_some_and(|b| matches!(b, b'G' | b'K' | b'M' | b'T'));
        let end = num_end + 1;
        (unit && self.colon_space_or_eol(end)).then_some(end)
    }

    /// Matches `(?<==)infinity(?=[:\s]|$)`.
    fn match_infinity(&self, p: usize) -> Option<usize> {
        let ok = self.prev(p) == Some(b'=')
            && self.starts(p, b"infinity")
            && self.colon_space_or_eol(p + 8);
        ok.then_some(p + 8)
    }

    /// Matches `(?<=[=\s])\d+(?:\.\d+)?(?=[:\s]|$)`.
    fn match_number(&self, p: usize) -> Option<usize> {
        if !self.eq_or_space_before(p) {
            return None;
        }
        let end = self.scan_decimal(p)?;
        self.colon_space_or_eol(end).then_some(end)
    }

    /// Matches `\b(<words>)\b` where `words` is ordered longest-prefix-first.
    fn match_word_from(&self, p: usize, words: &[&[u8]]) -> Option<usize> {
        if self.word_before(p) {
            return None;
        }
        for &word in words {
            if self.starts(p, word) && !self.word_at(p + word.len()) {
                return Some(p + word.len());
            }
        }
        None
    }

    /// Matches `\bCAP_(?:...)\b`.
    fn match_capability(&self, p: usize) -> Option<usize> {
        if self.word_before(p) || !self.starts(p, b"CAP_") {
            return None;
        }
        let end = self.skip(p + 4, |b| b.is_ascii_uppercase() || b == b'_');
        let ok = end > p + 4
            && !self.word_at(end)
            && CAPABILITIES.binary_search(&self.text(p + 4, end)).is_ok();
        ok.then_some(end)
    }

    /// Matches `\G([-:@]+(?:\+|!!?)?|(?:\+|!!?)[-:@]*)`.
    fn match_exec_prefix(&self, p: usize) -> Option<usize> {
        if !self.at_g(p) {
            return None;
        }
        let after_flags = self.skip(p, is_exec_flag);
        if after_flags > p {
            let end = self.skip_exec_priv(after_flags).unwrap_or(after_flags);
            Some(end)
        } else {
            let after_priv = self.skip_exec_priv(p)?;
            Some(self.skip(after_priv, is_exec_flag))
        }
    }

    /// Consumes `+`, `!!`, or `!` at `p`, returning the end index.
    fn skip_exec_priv(&self, p: usize) -> Option<usize> {
        match self.s.get(p)? {
            b'!' if self.s.get(p + 1) == Some(&b'!') => Some(p + 2),
            b'+' | b'!' => Some(p + 1),
            _ => None,
        }
    }

    /// Matches `^\s*\[(<known-sections>)]`.
    fn match_known_section(&self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let i = self.skip_spaces(0);
        if self.s.get(i) != Some(&b'[') {
            return None;
        }
        let rest = self.text(i + 1, self.lim());
        let offset = memchr(b']', rest);
        self.spend(offset.map_or(rest.len(), |n| n + 1));
        let close = i + 1 + offset?;
        KNOWN_SECTIONS
            .binary_search(&self.text(i + 1, close))
            .is_ok()
            .then_some(close + 1)
    }

    /// Matches `\s*\[[-\w]+]`.
    fn match_unknown_section(&self, p: usize) -> Option<usize> {
        let i = self.skip_spaces(p);
        if self.s.get(i) != Some(&b'[') {
            return None;
        }
        let mut j = i + 1;
        while let Some((c, next)) = self.char_at(j) {
            if c == '-' || classes::is_word(c) {
                j = next;
            } else {
                break;
            }
        }
        self.spend(j - (i + 1));
        (j > i + 1 && self.s.get(j) == Some(&b']')).then_some(j + 1)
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

    /// Scans `\d+(?:\.\d+)?` starting at `p`.
    fn scan_decimal(&self, p: usize) -> Option<usize> {
        let int_end = self.skip_digits(p);
        if int_end == p {
            return None;
        }
        if self.s.get(int_end) == Some(&b'.') {
            let frac_end = self.skip_digits(int_end + 1);
            if frac_end > int_end + 1 {
                return Some(frac_end);
            }
        }
        Some(int_end)
    }

    /// Skips `\d*` (Unicode decimal digits) starting at `p`.
    fn skip_digits(&self, p: usize) -> usize {
        let mut i = p;
        while let Some((c, next)) = self.char_at(i) {
            if !classes::is_digit(c) {
                break;
            }
            i = next;
        }
        self.spend(i - p);
        i
    }

    /// Skips `\s*` (Unicode whitespace on the current line) starting at `p`.
    fn skip_spaces(&self, p: usize) -> usize {
        let mut i = p;
        while let Some((c, next)) = self.char_at(i) {
            if classes::is_space(c) {
                i = next;
            } else {
                break;
            }
        }
        self.spend(i - p);
        i
    }

    /// Skips `[\t ]*` starting at `p`.
    fn skip_hws(&self, p: usize) -> usize {
        self.skip(p, |b| matches!(b, b'\t' | b' '))
    }

    /// Whether the character before `p` is `=` or `\s`.
    fn eq_or_space_before(&self, p: usize) -> bool {
        self.char_before(p)
            .is_some_and(|c| c == '=' || classes::is_space(c))
    }

    /// Whether `p` is at `:`, `\s`, or end of line (`$`).
    fn colon_space_or_eol(&self, p: usize) -> bool {
        self.at_eol(p)
            || self
                .char_at(p)
                .is_some_and(|(c, _)| c == ':' || classes::is_space(c))
    }

    /// Whether the character before `p` is a `\w` character.
    fn word_before(&self, p: usize) -> bool {
        self.char_before(p).is_some_and(classes::is_word)
    }

    /// Whether the character at `p` is a `\w` character.
    fn word_at(&self, p: usize) -> bool {
        self.char_at(p).is_some_and(|(c, _)| classes::is_word(c))
    }
}

/// Whether `b` is an ASCII word byte `[0-9A-Z_a-z]`.
const fn is_ascii_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Whether `b` is one of the non-privilege Exec prefix flags `[-:@]`.
const fn is_exec_flag(b: u8) -> bool {
    matches!(b, b'-' | b':' | b'@')
}
