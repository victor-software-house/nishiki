//! Character-class and multi-token helper scanners for the CUE matchers.

use crate::{classes, cue::engine::Lexer};

/// Whether `c` is in `[#$\p{L}]`.
pub(super) fn is_ident_head(c: char) -> bool {
    matches!(c, '#' | '$') || classes::is_letter(c)
}

/// Whether `c` is in `[#$_\p{L}\d]`.
pub(super) fn is_ident_cont(c: char) -> bool {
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

impl Lexer<'_> {
    /// Whether `(?<![#$_\p{L}\d])` matches at `p`.
    pub(super) fn no_ident_before(&self, p: usize) -> bool {
        !self.char_before(p).is_some_and(is_ident_cont)
    }

    /// Whether `(?![#$_\p{L}\d])` matches at `p`.
    pub(super) fn no_ident_after(&self, p: usize) -> bool {
        !self.char_at(p).is_some_and(|(c, _)| is_ident_cont(c))
    }

    /// Whether `(?<![._\p{L}\d])` matches at `p`.
    pub(super) fn no_num_before(&self, p: usize) -> bool {
        !self.char_before(p).is_some_and(is_num_boundary)
    }

    /// Whether `(?![._\p{L}\d])` matches at `p`.
    pub(super) fn no_num_after(&self, p: usize) -> bool {
        !self.char_at(p).is_some_and(|(c, _)| is_num_boundary(c))
    }

    /// Matches `[#$\p{L}][#$_\p{L}\d]*`.
    pub(super) fn scan_pkg_ident(&self, p: usize) -> Option<usize> {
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
    pub(super) fn scan_ident(&self, p: usize) -> Option<usize> {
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
    pub(super) fn skip_hspace(&self, p: usize) -> usize {
        self.skip(p, |b| matches!(b, b'\t' | b' '))
    }

    /// Matches a decimal digit run `[0-9](?:_?[0-9])*`.
    pub(super) fn scan_dec_digits(&self, p: usize) -> Option<usize> {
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
    pub(super) fn scan_nonzero_or_zero(&self, p: usize) -> Option<usize> {
        let b = self.avail(p).then(|| self.at(p))?;
        match b {
            b'0' => Some(p + 1),
            b'1'..=b'9' => self.scan_dec_digits(p),
            _ => None,
        }
    }

    /// Matches an exponent `[Ee][-+]?[0-9](?:_?[0-9])*`.
    pub(super) fn scan_exponent(&self, p: usize) -> Option<usize> {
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
    pub(super) fn scan_si_suffix(&self, p: usize) -> Option<usize> {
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
    pub(super) fn scan_string_escape(&self, p: usize, quote: &[u8]) -> Option<usize> {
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
    pub(super) fn scan_byte_escape(&self, p: usize) -> Option<usize> {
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
    pub(super) fn match_import_spec(&mut self, p: usize, base_group: usize) -> Option<usize> {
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
    pub(super) fn match_for_in(&mut self, p: usize) -> Option<usize> {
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
}
