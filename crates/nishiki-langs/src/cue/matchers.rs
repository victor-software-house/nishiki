//! The matchers: for each regular expression of the CUE grammar, the function
//! that decides whether it matches at a position and where.
//! A matcher records the capture groups the grammar names with
//! [`Lexer::capture`]. The engine names them.

use super::{engine::Lexer, grammar::Pattern};
use crate::classes;

/// Whether `c` is in `[#$\p{L}]`.
fn is_ident_head(c: char) -> bool {
    matches!(c, '#' | '$') || classes::is_letter(c)
}

/// Whether `c` is in `[#$_\p{L}\d]`.
fn is_ident_cont(c: char) -> bool {
    matches!(c, '#' | '$' | '_') || classes::is_letter(c) || classes::is_digit(c)
}

/// Whether `c` is in `[._\p{L}\d]`.
fn is_num_boundary(c: char) -> bool {
    matches!(c, '.' | '_') || classes::is_letter(c) || classes::is_digit(c)
}

/// Whether `b` is a CUE SI multiplier letter `[EGKMPTYZ]`.
const fn is_si_unit(b: u8) -> bool {
    matches!(b, b'E' | b'G' | b'K' | b'M' | b'P' | b'T' | b'Y' | b'Z')
}

/// Whether `b` is a simple escape char `[/\\abfnrtv]`.
const fn is_common_escape(b: u8) -> bool {
    matches!(
        b,
        b'/' | b'\\' | b'a' | b'b' | b'f' | b'n' | b'r' | b't' | b'v'
    )
}

/// Built-in type names matched by `ExpressionAt3At6`.
const SUPPORT_TYPES: &[&[u8]] = &[
    b"bool", b"uint8", b"uint16", b"uint32", b"uint64", b"uint128", b"uint", b"int8", b"int16",
    b"int32", b"int64", b"int128", b"int", b"float32", b"float64", b"float", b"string", b"bytes",
    b"number", b"rune",
];

impl Lexer<'_> {
    /// Whether `(?<![#$_\p{L}\d])` holds at `p`.
    fn no_ident_before(&self, p: usize) -> bool {
        !self.char_before(p).is_some_and(is_ident_cont)
    }

    /// Whether `(?![#$_\p{L}\d])` holds at `p`.
    fn no_ident_after(&self, p: usize) -> bool {
        !self.char_at(p).is_some_and(|(c, _)| is_ident_cont(c))
    }

    /// Whether `(?<![._\p{L}\d])` holds at `p`.
    fn no_num_before(&self, p: usize) -> bool {
        !self.char_before(p).is_some_and(is_num_boundary)
    }

    /// Whether `(?![._\p{L}\d])` holds at `p`.
    fn no_num_after(&self, p: usize) -> bool {
        !self.char_at(p).is_some_and(|(c, _)| is_num_boundary(c))
    }

    /// Matches `[#$\p{L}][#$_\p{L}\d]*`.
    fn scan_pkg_ident(&self, p: usize) -> Option<usize> {
        let (c, mut i) = self.char_at(p)?;
        if !is_ident_head(c) {
            return None;
        }
        while let Some((ch, next)) = self.char_at(i) {
            if is_ident_cont(ch) {
                i = next;
            } else {
                break;
            }
        }
        Some(i)
    }

    /// Matches `[#$\p{L}][#$_\p{L}\d]*|_[#$_\p{L}\d]+`.
    fn scan_ident(&self, p: usize) -> Option<usize> {
        let (c, mut i) = self.char_at(p)?;
        if is_ident_head(c) {
            while let Some((ch, next)) = self.char_at(i) {
                if is_ident_cont(ch) {
                    i = next;
                } else {
                    break;
                }
            }
            return Some(i);
        }
        if c == '_' {
            let (second, mut j) = self.char_at(i)?;
            if !is_ident_cont(second) {
                return None;
            }
            while let Some((ch, next)) = self.char_at(j) {
                if is_ident_cont(ch) {
                    j = next;
                } else {
                    break;
                }
            }
            return Some(j);
        }
        None
    }

    /// Skips horizontal whitespace `[\t ]*`.
    fn skip_hspace(&self, p: usize) -> usize {
        self.skip(p, |b| matches!(b, b'\t' | b' '))
    }

    /// Matches a decimal digit run `[0-9](?:_?[0-9])*`.
    fn scan_dec_digits(&self, p: usize) -> Option<usize> {
        if !self.avail(p) || !self.at(p).is_ascii_digit() {
            return None;
        }
        let mut i = p + 1;
        while self.avail(i) {
            let b = self.at(i);
            if b.is_ascii_digit() {
                i += 1;
            } else if b == b'_' && self.avail(i + 1) && self.at(i + 1).is_ascii_digit() {
                i += 2;
            } else {
                break;
            }
        }
        Some(i)
    }

    /// Matches `(?:0|[1-9](?:_?[0-9])*)`.
    fn scan_nonzero_or_zero(&self, p: usize) -> Option<usize> {
        let b = self.avail(p).then(|| self.at(p))?;
        match b {
            b'0' => Some(p + 1),
            b'1'..=b'9' => self.scan_dec_digits(p),
            _ => None,
        }
    }

    /// Matches an exponent `[Ee][-+]?[0-9](?:_?[0-9])*`.
    fn scan_exponent(&self, p: usize) -> Option<usize> {
        if !self.avail(p) || !matches!(self.at(p), b'E' | b'e') {
            return None;
        }
        let mut i = p + 1;
        if self.avail(i) && matches!(self.at(i), b'+' | b'-') {
            i += 1;
        }
        self.scan_dec_digits(i)
    }

    /// Matches an optional SI unit suffix `[EGKMPTYZ]i?`.
    fn scan_si_suffix(&self, p: usize) -> Option<usize> {
        if !self.avail(p) || !is_si_unit(self.at(p)) {
            return None;
        }
        let i = p + 1;
        Some(if self.avail(i) && self.at(i) == b'i' { i + 1 } else { i })
    }

    /// Matches a hex digit run of exact length `n`.
    fn scan_hex_exact(&self, p: usize, n: usize) -> Option<usize> {
        let mut i = p;
        for _ in 0..n {
            if !self.avail(i) || !self.at(i).is_ascii_hexdigit() {
                return None;
            }
            i += 1;
        }
        Some(i)
    }

    /// Matches a string escape after the `\` or `\#` prefix:
    /// `(?:<quote>|[/\\abfnrtv]|u\h{4}|U\h{8})`.
    fn scan_string_escape(&self, p: usize, quote: &[u8]) -> Option<usize> {
        if self.starts(p, quote) {
            return Some(p + quote.len());
        }
        let b = self.avail(p).then(|| self.at(p))?;
        match b {
            b if is_common_escape(b) => Some(p + 1),
            b'u' => self.scan_hex_exact(p + 1, 4),
            b'U' => self.scan_hex_exact(p + 1, 8),
            _ => None,
        }
    }

    /// Matches `(?:[0-7]{3}|x\h{2})` after `\` or `\#`.
    fn scan_byte_escape(&self, p: usize) -> Option<usize> {
        if !self.avail(p) {
            return None;
        }
        if self.at(p) == b'x' {
            return self.scan_hex_exact(p + 1, 2);
        }
        for offset in 0..3 {
            let idx = p + offset;
            if !self.avail(idx) || !matches!(self.at(idx), b'0'..=b'7') {
                return None;
            }
        }
        Some(p + 3)
    }

    /// Matches an import spec body starting at `p`, recording captures starting
    /// at `base_group` (1 for `RootAt3At0At2`, 2 for `RootAt3At1`).
    fn match_import_spec(&mut self, p: usize, base_group: usize) -> Option<usize> {
        let mut i = p;
        let mut alias: Option<(usize, usize)> = None;
        if let Some(ident_end) = self.scan_pkg_ident(i) {
            let after_ws = self.skip_hspace(ident_end);
            if after_ws > ident_end && self.avail(after_ws) && self.at(after_ws) == b'"' {
                alias = Some((i, ident_end));
                i = after_ws;
            }
        }
        let open_q = (self.avail(i) && self.at(i) == b'"').then_some(i)?;
        i = open_q + 1;
        let path_start = i;
        while self.avail(i) && !matches!(self.at(i), b'"' | b':') {
            i += 1;
        }
        let path_end = (i > path_start).then_some(i)?;
        let mut colon: Option<(usize, usize)> = None;
        let mut pkg: Option<(usize, usize)> = None;
        if self.avail(i) && self.at(i) == b':' {
            let pkg_end = self.scan_pkg_ident(i + 1)?;
            colon = Some((i, i + 1));
            pkg = Some((i + 1, pkg_end));
            i = pkg_end;
        }
        let close_q = (self.avail(i) && self.at(i) == b'"').then_some(i)?;
        if let Some((s, e)) = alias {
            self.capture(base_group, s, e);
        }
        self.capture(base_group + 1, open_q, open_q + 1);
        self.capture(base_group + 2, path_start, path_end);
        if let Some((s, e)) = colon {
            self.capture(base_group + 3, s, e);
        }
        if let Some((s, e)) = pkg {
            self.capture(base_group + 4, s, e);
        }
        self.capture(base_group + 5, close_q, close_q + 1);
        Some(close_q + 1)
    }

    /// Matches `for <ident> [, <ident>] in`.
    fn match_for_in(&mut self, p: usize) -> Option<usize> {
        let ws1 = (self.no_ident_before(p) && self.starts(p, b"for"))
            .then(|| self.skip_hspace(p + 3))
            .filter(|&ws| ws > p + 3)?;
        let v1_end = self.scan_ident(ws1)?;
        let mut i = v1_end;
        let mut comma: Option<(usize, usize)> = None;
        let mut v2: Option<(usize, usize)> = None;
        let after_ws = self.skip_hspace(i);
        if self.avail(after_ws) && self.at(after_ws) == b',' {
            let v2_start = self.skip_hspace(after_ws + 1);
            let v2_end = self.scan_ident(v2_start)?;
            comma = Some((after_ws, after_ws + 1));
            v2 = Some((v2_start, v2_end));
            i = v2_end;
        }
        let ws_in = self.skip_hspace(i);
        let in_end = (ws_in > i && self.starts(ws_in, b"in") && self.no_ident_after(ws_in + 2))
            .then_some(ws_in + 2)?;
        self.capture(1, p, p + 3);
        self.capture(2, ws1, v1_end);
        if let Some((s, e)) = comma {
            self.capture(3, s, e);
        }
        if let Some((s, e)) = v2 {
            self.capture(4, s, e);
        }
        self.capture(5, ws_in, in_end);
        Some(in_end)
    }

    /// Whether `pattern` matches at `p`, and where its match ends.
    #[expect(clippy::too_many_lines, reason = "one arm per pattern of the grammar")]
    pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        match pattern {
            Pattern::Whitespace => {
                let end = self.skip(p, |b| matches!(b, b'\t' | b'\n' | b'\r' | b' '));
                (end > p).then_some(end)
            }
            Pattern::CommentAt0 => {
                if !self.starts(p, b"//") {
                    return None;
                }
                self.capture(1, p, p + 2);
                Some(self.lim())
            }
            Pattern::CommentAt1 => self.starts(p, b"/*").then_some(p + 2),
            Pattern::CommentAt1End => self.starts(p, b"*/").then_some(p + 2),
            Pattern::RootAt2 => {
                let ws = (self.no_ident_before(p) && self.starts(p, b"package"))
                    .then(|| self.skip_hspace(p + 7))
                    .filter(|&ws| ws > p + 7)?;
                let end = self
                    .scan_pkg_ident(ws)
                    .filter(|&end| self.no_ident_after(end))?;
                self.capture(1, p, p + 7);
                self.capture(2, ws, end);
                Some(end)
            }
            Pattern::RootAt3At0 => {
                if !self.no_ident_before(p) || !self.starts(p, b"import") {
                    return None;
                }
                let ws = self.skip_hspace(p + 6);
                if ws == p + 6 || !self.avail(ws) || self.at(ws) != b'(' {
                    return None;
                }
                self.capture(1, p, p + 6);
                self.capture(2, ws, ws + 1);
                Some(ws + 1)
            }
            Pattern::RootAt3At0At2 => self.match_import_spec(p, 1),
            Pattern::RootAt3At1 => {
                if !self.no_ident_before(p) || !self.starts(p, b"import") {
                    return None;
                }
                let ws = self.skip_hspace(p + 6);
                if ws == p + 6 {
                    return None;
                }
                let end = self.match_import_spec(ws, 2)?;
                self.capture(1, p, p + 6);
                Some(end)
            }
            Pattern::RootAt3At0At3 => (self.avail(p) && self.at(p) == b';').then_some(p + 1),
            Pattern::PunctuationComma => (self.avail(p) && self.at(p) == b',').then_some(p + 1),
            Pattern::DeclarationAt0 => {
                if !self.avail(p) || self.at(p) != b'@' {
                    return None;
                }
                let ident_end = self.scan_ident(p + 1)?;
                if !self.avail(ident_end) || self.at(ident_end) != b'(' {
                    return None;
                }
                self.capture(1, p, p + 1);
                self.capture(2, p + 1, ident_end);
                self.capture(3, ident_end, ident_end + 1);
                Some(ident_end + 1)
            }
            Pattern::AttributeElementAt0 => {
                let ident_end = self.scan_ident(p)?;
                if !self.avail(ident_end) || self.at(ident_end) != b'=' {
                    return None;
                }
                self.capture(1, p, ident_end);
                self.capture(2, ident_end, ident_end + 1);
                Some(ident_end + 1)
            }
            Pattern::AttributeElementAt0End => {
                (self.avail(p) && matches!(self.at(p), b')' | b',')).then_some(p)
            }
            Pattern::AttributeElementAt1 => {
                let ident_end = self.scan_ident(p)?;
                if !self.avail(ident_end) || self.at(ident_end) != b'(' {
                    return None;
                }
                self.capture(1, p, ident_end);
                self.capture(2, ident_end, ident_end + 1);
                Some(ident_end + 1)
            }
            Pattern::AttributeStringAt1 => {
                let end = self.skip(p, |b| {
                    !matches!(b, b'\n' | b'"' | b'#' | b'\'' | b'(' | b')' | b',' | b'=')
                });
                (end > p).then_some(end)
            }
            Pattern::AttributeStringAt2 => {
                let end = self.skip(p, |b| !matches!(b, b')' | b','));
                (end > p).then_some(end)
            }
            Pattern::RootAt3At0End
            | Pattern::DeclarationAt0End
            | Pattern::AttributeElementAt1End
            | Pattern::StringAt0At2End
            | Pattern::StringAt1At2End
            | Pattern::StringAt2At2End
            | Pattern::StringAt3At2End
            | Pattern::StringAt4At2End
            | Pattern::StringAt5At2End
            | Pattern::StringAt6At2End
            | Pattern::StringAt7At2End
            | Pattern::ExpressionAt3At7At0End
            | Pattern::ExpressionAt3At7At1End
            | Pattern::ExpressionAt3At11End => {
                (self.avail(p) && self.at(p) == b')').then_some(p + 1)
            }
            Pattern::InvalidInParens => {
                let end = self.skip(p, |b| b != b')');
                (end > p).then_some(end)
            }
            Pattern::InvalidInBraces => {
                let end = self.skip(p, |b| b != b'}');
                (end > p).then_some(end)
            }
            Pattern::ExpressionAt3At10At7 => {
                let end = self.skip(p, |b| b != b']');
                (end > p).then_some(end)
            }
            Pattern::ExpressionAt0At0 => self.match_for_in(p),
            Pattern::ExpressionAt0At1 => {
                (self.no_ident_before(p) && self.starts(p, b"if") && self.no_ident_after(p + 2))
                    .then_some(p + 2)
            }
            Pattern::ExpressionAt0At2 => {
                let ws = (self.no_ident_before(p) && self.starts(p, b"let"))
                    .then(|| self.skip_hspace(p + 3))
                    .filter(|&ws| ws > p + 3)?;
                let ident_end = self.scan_ident(ws)?;
                let eq = self.skip_hspace(ident_end);
                let eq_end = (self.avail(eq)
                    && self.at(eq) == b'='
                    && !(self.avail(eq + 1) && self.at(eq + 1) == b'='))
                    .then_some(eq + 1)?;
                self.capture(1, p, p + 3);
                self.capture(2, ws, ident_end);
                self.capture(3, eq, eq_end);
                Some(eq_end)
            }
            Pattern::ExpressionAt1At0 => {
                if !self.avail(p) {
                    return None;
                }
                match self.at(p) {
                    b'-' | b'*' | b'+' => Some(p + 1),
                    b'/' if !(self.avail(p + 1) && matches!(self.at(p + 1), b'*' | b'/')) => {
                        Some(p + 1)
                    }
                    _ => None,
                }
            }
            Pattern::ExpressionAt1At1 => {
                if !self.no_ident_before(p) {
                    return None;
                }
                for word in [b"div", b"mod", b"quo", b"rem"] {
                    if self.starts(p, word) && self.no_ident_after(p + 3) {
                        return Some(p + 3);
                    }
                }
                None
            }
            Pattern::ExpressionAt1At2 => {
                if !self.avail(p) {
                    return None;
                }
                let next = self.avail(p + 1).then(|| self.at(p + 1));
                match (self.at(p), next) {
                    (b'=' | b'!', Some(b'=' | b'~')) | (b'<' | b'>', Some(b'=')) => Some(p + 2),
                    (b'<', next) if !matches!(next, Some(b'-' | b'=')) => Some(p + 1),
                    (b'>', next) if next != Some(b'=') => Some(p + 1),
                    _ => None,
                }
            }
            Pattern::ExpressionAt1At3 => {
                if self.starts(p, b"&&") || self.starts(p, b"||") {
                    return Some(p + 2);
                }
                (self.avail(p)
                    && self.at(p) == b'!'
                    && !(self.avail(p + 1) && matches!(self.at(p + 1), b'=' | b'~')))
                .then_some(p + 1)
            }
            Pattern::ExpressionAt1At4 => {
                if !self.avail(p) {
                    return None;
                }
                let b = self.at(p);
                (matches!(b, b'&' | b'|') && !(self.avail(p + 1) && self.at(p + 1) == b))
                    .then_some(p + 1)
            }
            Pattern::ExpressionAt2 => {
                if !self.avail(p) || self.at(p) != b'.' || self.prev(p) == Some(b'.') {
                    return None;
                }
                let end = self.scan_ident(p + 1)?;
                if !self.no_ident_after(end) {
                    return None;
                }
                self.capture(1, p, p + 1);
                self.capture(2, p + 1, end);
                Some(end)
            }
            Pattern::ExpressionAt3At0 => (self.no_ident_before(p)
                && self.avail(p)
                && self.at(p) == b'_'
                && !(self.avail(p + 1) && self.at(p + 1) == b'|')
                && self.no_ident_after(p + 1))
            .then_some(p + 1),
            Pattern::ExpressionAt3At1 => {
                (self.no_ident_before(p) && self.starts(p, b"_|_") && self.no_ident_after(p + 3))
                    .then_some(p + 3)
            }
            Pattern::ExpressionAt3At2 => {
                (self.no_ident_before(p) && self.starts(p, b"null") && self.no_ident_after(p + 4))
                    .then_some(p + 4)
            }
            Pattern::ExpressionAt3At3 => {
                if !self.no_ident_before(p) {
                    return None;
                }
                if self.starts(p, b"true") && self.no_ident_after(p + 4) {
                    return Some(p + 4);
                }
                (self.starts(p, b"false") && self.no_ident_after(p + 5)).then_some(p + 5)
            }
            Pattern::ExpressionAt3At4At0At0 => {
                if !self.no_num_before(p) {
                    return None;
                }
                let mut i = self.scan_dec_digits(p)?;
                if !self.avail(i) || self.at(i) != b'.' {
                    return None;
                }
                i += 1;
                if let Some(frac_end) = self.scan_dec_digits(i) {
                    i = frac_end;
                }
                if let Some(exp_end) = self.scan_exponent(i) {
                    i = exp_end;
                }
                self.no_num_after(i).then_some(i)
            }
            Pattern::ExpressionAt3At4At0At1 => {
                if !self.no_num_before(p) {
                    return None;
                }
                let i = self.scan_dec_digits(p)?;
                let end = self.scan_exponent(i)?;
                self.no_num_after(end).then_some(end)
            }
            Pattern::ExpressionAt3At4At0At2 => {
                if !self.no_num_before(p) || !self.avail(p) || self.at(p) != b'.' {
                    return None;
                }
                let mut i = self.scan_dec_digits(p + 1)?;
                if let Some(exp_end) = self.scan_exponent(i) {
                    i = exp_end;
                }
                self.no_num_after(i).then_some(i)
            }
            Pattern::ExpressionAt3At4At1At0At0 => {
                if !self.no_num_before(p) {
                    return None;
                }
                let mut i = self.scan_nonzero_or_zero(p)?;
                if self.avail(i) && self.at(i) == b'.' {
                    i = self.scan_dec_digits(i + 1)?;
                }
                let end = self.scan_si_suffix(i)?;
                self.no_num_after(end).then_some(end)
            }
            Pattern::ExpressionAt3At4At1At0At1 => {
                if !self.no_num_before(p) || !self.avail(p) || self.at(p) != b'.' {
                    return None;
                }
                let i = self.scan_dec_digits(p + 1)?;
                let end = self.scan_si_suffix(i)?;
                self.no_num_after(end).then_some(end)
            }
            Pattern::ExpressionAt3At4At1At1 => {
                if !self.no_num_before(p) {
                    return None;
                }
                let end = self.scan_nonzero_or_zero(p)?;
                self.no_num_after(end).then_some(end)
            }
            Pattern::ExpressionAt3At4At1At2 => {
                if !self.no_num_before(p) || !self.starts(p, b"0b") {
                    return None;
                }
                let mut i = p + 2;
                if !self.avail(i) || !matches!(self.at(i), b'0' | b'1') {
                    return None;
                }
                i += 1;
                while self.avail(i) {
                    let b = self.at(i);
                    if matches!(b, b'0' | b'1') {
                        i += 1;
                    } else if b == b'_'
                        && self.avail(i + 1)
                        && matches!(self.at(i + 1), b'0' | b'1')
                    {
                        i += 2;
                    } else {
                        break;
                    }
                }
                self.no_num_after(i).then_some(i)
            }
            Pattern::ExpressionAt3At4At1At3 => {
                if !self.no_num_before(p)
                    || !self.avail(p)
                    || self.at(p) != b'0'
                    || !self.avail(p + 1)
                    || !matches!(self.at(p + 1), b'X' | b'x')
                {
                    return None;
                }
                let mut i = p + 2;
                if !self.avail(i) || !self.at(i).is_ascii_hexdigit() {
                    return None;
                }
                i += 1;
                while self.avail(i) {
                    let b = self.at(i);
                    if b.is_ascii_hexdigit() {
                        i += 1;
                    } else if b == b'_' && self.avail(i + 1) && self.at(i + 1).is_ascii_hexdigit() {
                        i += 2;
                    } else {
                        break;
                    }
                }
                self.no_num_after(i).then_some(i)
            }
            Pattern::ExpressionAt3At4At1At4 => {
                if !self.no_num_before(p) || !self.avail(p) || self.at(p) != b'0' {
                    return None;
                }
                let mut i = p + 1;
                if self.avail(i) && self.at(i) == b'o' {
                    i += 1;
                }
                if !self.avail(i) || !matches!(self.at(i), b'0'..=b'7') {
                    return None;
                }
                i += 1;
                while self.avail(i) {
                    let b = self.at(i);
                    if matches!(b, b'0'..=b'7') {
                        i += 1;
                    } else if b == b'_'
                        && self.avail(i + 1)
                        && matches!(self.at(i + 1), b'0'..=b'7')
                    {
                        i += 2;
                    } else {
                        break;
                    }
                }
                self.no_num_after(i).then_some(i)
            }
            Pattern::StringAt0 => self.starts(p, br#"#""""#).then_some(p + 4),
            Pattern::StringAt0End => self.starts(p, br##""""#"##).then_some(p + 4),
            Pattern::StringAt1 => self.starts(p, br#"#""#).then_some(p + 2),
            Pattern::StringAt1End => self.starts(p, br##""#"##).then_some(p + 2),
            Pattern::StringAt2 => self.starts(p, b"#'''").then_some(p + 4),
            Pattern::StringAt2End => self.starts(p, b"'''#").then_some(p + 4),
            Pattern::StringAt3 => self.starts(p, b"#'").then_some(p + 2),
            Pattern::StringAt3End => self.starts(p, b"'#").then_some(p + 2),
            Pattern::StringAt4 | Pattern::StringAt4End => {
                self.starts(p, br#"""""#).then_some(p + 3)
            }
            Pattern::StringAt5 | Pattern::StringAt5End => {
                (self.avail(p) && self.at(p) == b'"').then_some(p + 1)
            }
            Pattern::StringAt6 | Pattern::StringAt6End => self.starts(p, b"'''").then_some(p + 3),
            Pattern::StringAt7 | Pattern::StringAt7End => {
                (self.avail(p) && self.at(p) == b'\'').then_some(p + 1)
            }
            Pattern::StringAt8 | Pattern::StringAt8End => {
                (self.avail(p) && self.at(p) == b'`').then_some(p + 1)
            }
            Pattern::StringAt0At0 => self
                .starts(p, b"\\#")
                .then(|| self.scan_string_escape(p + 2, br#"""""#))?,
            Pattern::StringAt1At0 => self
                .starts(p, b"\\#")
                .then(|| self.scan_string_escape(p + 2, br#"""#))?,
            Pattern::StringAt2At0 => self
                .starts(p, b"\\#")
                .then(|| self.scan_string_escape(p + 2, b"'''"))?,
            Pattern::StringAt3At0 => self
                .starts(p, b"\\#")
                .then(|| self.scan_string_escape(p + 2, b"'"))?,
            Pattern::StringAt4At0 => (self.avail(p) && self.at(p) == b'\\')
                .then(|| self.scan_string_escape(p + 1, br#"""""#))?,
            Pattern::StringAt5At0 => (self.avail(p) && self.at(p) == b'\\')
                .then(|| self.scan_string_escape(p + 1, br#"""#))?,
            Pattern::StringAt6At0 => (self.avail(p) && self.at(p) == b'\\')
                .then(|| self.scan_string_escape(p + 1, b"'''"))?,
            Pattern::StringAt7At0 => (self.avail(p) && self.at(p) == b'\\')
                .then(|| self.scan_string_escape(p + 1, b"'"))?,
            Pattern::StringAt0At1
            | Pattern::StringAt1At1
            | Pattern::StringAt2At1
            | Pattern::StringAt3At1 => self
                .starts(p, b"\\#")
                .then(|| self.scan_byte_escape(p + 2))?,
            Pattern::StringAt4At1
            | Pattern::StringAt5At1
            | Pattern::StringAt6At1
            | Pattern::StringAt7At1 => {
                (self.avail(p) && self.at(p) == b'\\').then(|| self.scan_byte_escape(p + 1))?
            }
            Pattern::StringAt0At2
            | Pattern::StringAt1At2
            | Pattern::StringAt2At2
            | Pattern::StringAt3At2 => self.starts(p, b"\\#(").then_some(p + 3),
            Pattern::StringAt4At2
            | Pattern::StringAt5At2
            | Pattern::StringAt6At2
            | Pattern::StringAt7At2 => self.starts(p, b"\\(").then_some(p + 2),
            Pattern::StringAt0At3
            | Pattern::StringAt1At3
            | Pattern::StringAt2At3
            | Pattern::StringAt3At3 => {
                if !self.starts(p, b"\\#") {
                    return None;
                }
                let (c, next) = self.char_at(p + 2)?;
                (c != '\n').then_some(next)
            }
            Pattern::StringAt4At3
            | Pattern::StringAt5At3
            | Pattern::StringAt6At3
            | Pattern::StringAt7At3 => {
                if !self.avail(p) || self.at(p) != b'\\' {
                    return None;
                }
                let (c, next) = self.char_at(p + 1)?;
                (c != '\n').then_some(next)
            }
            Pattern::ExpressionAt3At6 => {
                if !self.no_ident_before(p) {
                    return None;
                }
                for word in SUPPORT_TYPES {
                    if self.starts(p, word) && self.no_ident_after(p + word.len()) {
                        return Some(p + word.len());
                    }
                }
                None
            }
            Pattern::ExpressionAt3At7At0 => {
                if !self.no_ident_before(p) {
                    return None;
                }
                for word in [b"len".as_slice(), b"close", b"and", b"or"] {
                    let after = p + word.len();
                    if self.starts(p, word) && self.avail(after) && self.at(after) == b'(' {
                        self.capture(1, p, after);
                        self.capture(2, after, after + 1);
                        return Some(after + 1);
                    }
                }
                None
            }
            Pattern::ExpressionAt3At7At1 => {
                let mod_end = self
                    .no_ident_before(p)
                    .then(|| self.scan_pkg_ident(p))?
                    .filter(|&m| self.avail(m) && self.at(m) == b'.')?;
                let (first_fn, after_first) = self.char_at(mod_end + 1)?;
                let mut fn_end = classes::is_upper(first_fn).then_some(after_first)?;
                while let Some((ch, next)) = self.char_at(fn_end) {
                    if is_ident_cont(ch) {
                        fn_end = next;
                    } else {
                        break;
                    }
                }
                let paren_end =
                    (self.avail(fn_end) && self.at(fn_end) == b'(').then_some(fn_end + 1)?;
                self.capture(1, p, mod_end);
                self.capture(2, mod_end, mod_end + 1);
                self.capture(3, mod_end + 1, fn_end);
                self.capture(4, fn_end, paren_end);
                Some(paren_end)
            }
            Pattern::ExpressionAt3At8 => {
                if !self.no_ident_before(p) {
                    return None;
                }
                let end = self.scan_ident(p)?;
                self.no_ident_after(end).then_some(end)
            }
            Pattern::ExpressionAt3At9 => (self.avail(p) && self.at(p) == b'{').then_some(p + 1),
            Pattern::ExpressionAt3At9End => (self.avail(p) && self.at(p) == b'}').then_some(p + 1),
            Pattern::PunctuationEllipsis => (self.prev(p) != Some(b'.')
                && self.starts(p, b"...")
                && !(self.avail(p + 3) && self.at(p + 3) == b'.'))
                .then_some(p + 3),
            Pattern::DeclarationAt1 => (self.prev(p) != Some(b':')
                && self.starts(p, b"::")
                && !(self.avail(p + 2) && self.at(p + 2) == b':'))
                .then_some(p + 2),
            Pattern::PunctuationColon => (self.prev(p) != Some(b':')
                && self.avail(p)
                && self.at(p) == b':'
                && !(self.avail(p + 1) && self.at(p + 1) == b':'))
                .then_some(p + 1),
            Pattern::DeclarationAt3 => (self.avail(p) && self.at(p) == b'?').then_some(p + 1),
            Pattern::DeclarationAt4 => (self.avail(p)
                && self.at(p) == b'='
                && !matches!(self.prev(p), Some(b'!' | b'<' | b'=' | b'>'))
                && !(self.avail(p + 1) && matches!(self.at(p + 1), b'=' | b'~')))
            .then_some(p + 1),
            Pattern::DeclarationAt5 => self.starts(p, b"<-").then_some(p + 2),
            Pattern::ExpressionAt3At10 => (self.avail(p) && self.at(p) == b'[').then_some(p + 1),
            Pattern::ExpressionAt3At10End => (self.avail(p) && self.at(p) == b']').then_some(p + 1),
            Pattern::ExpressionAt3At10At5 => {
                let ident_end = self.scan_ident(p)?;
                let eq = self.skip_hspace(ident_end);
                if !self.avail(eq) || self.at(eq) != b'=' {
                    return None;
                }
                self.capture(1, p, ident_end);
                self.capture(2, eq, eq + 1);
                Some(eq + 1)
            }
            Pattern::ExpressionAt3At11 => (self.avail(p) && self.at(p) == b'(').then_some(p + 1),
        }
    }
}
