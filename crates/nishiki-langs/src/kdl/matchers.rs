//! The matchers: for each regular expression of the KDL grammar, the
//! function that decides whether it matches at a position and where.
//! A matcher records the capture groups the grammar names with
//! [`Lexer::capture`]. The engine names them.

use memchr::memchr;

use super::{engine::Lexer, grammar::Pattern};
use crate::classes;

/// `"""` as a raw byte slice.
const TRIPLE_QUOTE: &[u8] = br#"""""#;

impl Lexer<'_> {
    /// Whether `pattern` matches at `p`, and where its match ends.
    pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        match pattern {
            Pattern::ForbiddenIdent => self.match_forbidden_ident(p),
            Pattern::Null => self.starts(p, b"#null").then_some(p + 5),
            Pattern::Boolean => self.match_boolean(p),
            Pattern::FloatKeyword => self.match_float_keyword(p),
            Pattern::FloatFraction => self.match_float_fraction(p),
            Pattern::FloatExp => self.match_float_exp(p),
            Pattern::Decimal => self.match_decimal(p),
            Pattern::Hexadecimal => self.match_hexadecimal(p),
            Pattern::Octal => self.match_octal(p),
            Pattern::Binary => self.match_binary(p),
            Pattern::RawString => self.match_raw_string_begin(p),
            Pattern::RawStringEnd => self.match_raw_string_end(p),
            Pattern::StringMultiLine | Pattern::StringMultiLineEnd => {
                self.starts(p, TRIPLE_QUOTE).then_some(p + 3)
            }
            Pattern::StringSingleLine | Pattern::StringSingleLineEnd => {
                (self.s.get(p) == Some(&b'"')).then_some(p + 1)
            }
            Pattern::StringMultiLineAt0 | Pattern::StringSingleLineAt0 => self.match_escape(p),
            Pattern::BlockComment => self.starts(p, b"/*").then_some(p + 2),
            Pattern::BlockCommentEnd | Pattern::BlockDocCommentEnd => {
                self.starts(p, b"*/").then_some(p + 2)
            }
            Pattern::BlockDocComment => self.match_block_doc_comment(p),
            Pattern::SlashdashBlockComment => self.match_slashdash_block(p),
            Pattern::SlashdashBlockCommentEnd | Pattern::SlashdashNodeWithChildrenCommentEnd => {
                (self.s.get(p) == Some(&b'}')).then_some(p + 1)
            }
            Pattern::SlashdashComment => self.match_slashdash_comment(p),
            Pattern::SlashdashCommentEnd => self.match_slashdash_comment_end(p),
            Pattern::SlashdashNodeComment => self.match_slashdash_node(p),
            Pattern::SlashdashNodeCommentEnd => self.match_slashdash_node_end(p),
            Pattern::SlashdashNodeWithChildrenComment => self.match_slashdash_node_children(p),
            Pattern::LineComment => self.starts(p, b"//").then_some(p + 2),
            Pattern::LineCommentEnd => self.at_eol(p).then_some(p),
            Pattern::Attribute => self.match_attribute(p),
            Pattern::NodeName => self.match_node_name(p),
            Pattern::IdentString => self.scan_ident(p),
        }
    }

    /// Matches `(?<!#)(?:true|false|null|nan|-?inf)`.
    fn match_forbidden_ident(&self, p: usize) -> Option<usize> {
        if p > 0 && self.s.get(p - 1) == Some(&b'#') {
            return None;
        }
        let len = match self.s.get(p).copied()? {
            b't' if self.starts(p, b"true") => 4,
            b'f' if self.starts(p, b"false") => 5,
            b'n' if self.starts(p, b"null") => 4,
            b'n' if self.starts(p, b"nan") => 3,
            b'-' if self.starts(p, b"-inf") => 4,
            b'i' if self.starts(p, b"inf") => 3,
            _ => return None,
        };
        Some(p + len)
    }

    /// Matches `#(?:true|false)`.
    fn match_boolean(&self, p: usize) -> Option<usize> {
        if self.starts(p, b"#true") {
            Some(p + 5)
        } else if self.starts(p, b"#false") {
            Some(p + 6)
        } else {
            None
        }
    }

    /// Matches `#(?:nan|inf|-inf)`.
    fn match_float_keyword(&self, p: usize) -> Option<usize> {
        if self.starts(p, b"#nan") || self.starts(p, b"#inf") {
            Some(p + 4)
        } else if self.starts(p, b"#-inf") {
            Some(p + 5)
        } else {
            None
        }
    }

    /// Matches `\b([-+0-9])[0-9_]*\.[0-9][0-9_]*([Ee][-+]?[0-9_]+)?\b`.
    fn match_float_fraction(&self, p: usize) -> Option<usize> {
        let first = *self.s.get(p)?;
        if !matches!(first, b'+' | b'-' | b'0'..=b'9') || !self.at_word_boundary(p) {
            return None;
        }
        let dot = self.skip_digits_or_underscore(p + 1);
        let frac = if self.s.get(dot) == Some(&b'.')
            && self.s.get(dot + 1).is_some_and(u8::is_ascii_digit)
        {
            self.skip_digits_or_underscore(dot + 2)
        } else {
            self.spend(dot - p);
            return None;
        };
        let end = if self.s.get(frac).is_some_and(|&b| matches!(b, b'E' | b'e')) {
            self.scan_exponent(frac, p)?
        } else {
            self.spend(frac - p);
            frac
        };
        (!self.is_word_at(end)).then_some(end)
    }

    /// Matches `\b[0-9][0-9_]*(\.[0-9][0-9_]*)?[Ee][-+]?[0-9_]+\b`.
    fn match_float_exp(&self, p: usize) -> Option<usize> {
        if !self.s.get(p).is_some_and(u8::is_ascii_digit) || self.is_word_before(p) {
            return None;
        }
        let mut i = self.skip_digits_or_underscore(p + 1);
        if self.s.get(i) == Some(&b'.') && self.s.get(i + 1).is_some_and(u8::is_ascii_digit) {
            i = self.skip_digits_or_underscore(i + 2);
        }
        if !self.s.get(i).is_some_and(|&b| matches!(b, b'E' | b'e')) {
            self.spend(i - p);
            return None;
        }
        let end = self.scan_exponent(i, p)?;
        (!self.is_word_at(end)).then_some(end)
    }

    /// Scans `[Ee][-+]?[0-9_]+` starting at `exp`, spending work from `origin`.
    fn scan_exponent(&self, exp: usize, origin: usize) -> Option<usize> {
        let mut i = exp + 1;
        if self.s.get(i).is_some_and(|&b| matches!(b, b'+' | b'-')) {
            i += 1;
        }
        let end = self.skip_digits_or_underscore(i);
        self.spend(end - origin);
        (end > i).then_some(end)
    }

    /// Matches `\b[-+0-9][0-9_]*\b`.
    fn match_decimal(&self, p: usize) -> Option<usize> {
        let first = *self.s.get(p)?;
        if !matches!(first, b'+' | b'-' | b'0'..=b'9') || !self.at_word_boundary(p) {
            return None;
        }
        let end = self.skip_digits_or_underscore(p + 1);
        self.spend(end - p);
        if self.at_word_boundary(end) {
            return Some(end);
        }
        // `[0-9_]*` can backtrack to empty: `\b` applies between a sign and a
        // digit.
        (matches!(first, b'+' | b'-') && end > p + 1).then_some(p + 1)
    }

    /// Matches `\b0x\h[_\h]*\b`.
    fn match_hexadecimal(&self, p: usize) -> Option<usize> {
        if self.is_word_before(p)
            || !self.starts(p, b"0x")
            || !self.s.get(p + 2).is_some_and(u8::is_ascii_hexdigit)
        {
            return None;
        }
        let end = self.skip(p + 3, |b| b.is_ascii_hexdigit() || b == b'_');
        self.spend(end - p);
        (!self.is_word_at(end)).then_some(end)
    }

    /// Matches `\b0o[0-7][0-7_]*\b`.
    fn match_octal(&self, p: usize) -> Option<usize> {
        if self.is_word_before(p)
            || !self.starts(p, b"0o")
            || !self.s.get(p + 2).is_some_and(|&b| matches!(b, b'0'..=b'7'))
        {
            return None;
        }
        let end = self.skip(p + 3, |b| matches!(b, b'0'..=b'7' | b'_'));
        self.spend(end - p);
        (!self.is_word_at(end)).then_some(end)
    }

    /// Matches `\b0b[01][01_]*\b`.
    fn match_binary(&self, p: usize) -> Option<usize> {
        if self.is_word_before(p)
            || !self.starts(p, b"0b")
            || !self.s.get(p + 2).is_some_and(|&b| matches!(b, b'0' | b'1'))
        {
            return None;
        }
        let end = self.skip(p + 3, |b| matches!(b, b'0' | b'1' | b'_'));
        self.spend(end - p);
        (!self.is_word_at(end)).then_some(end)
    }

    /// Matches `(#+)("(?:""|))`.
    fn match_raw_string_begin(&self, p: usize) -> Option<usize> {
        if self.s.get(p) != Some(&b'#') {
            return None;
        }
        let hashes_end = self.skip(p + 1, |b| b == b'#');
        self.spend(hashes_end - p);
        if self.starts(hashes_end, TRIPLE_QUOTE) {
            Some(hashes_end + 3)
        } else if self.s.get(hashes_end) == Some(&b'"') {
            Some(hashes_end + 1)
        } else {
            None
        }
    }

    /// Matches `\2\1`: the quotes and hashes that opened the raw string.
    fn match_raw_string_end(&self, p: usize) -> Option<usize> {
        let open = self.begin_text().as_bytes();
        if open.is_empty() {
            return None;
        }
        let hashes = open.iter().take_while(|&&b| b == b'#').count();
        let quotes = open.len() - hashes;
        let quote_slice = open.get(hashes..)?;
        let hash_slice = open.get(..hashes)?;
        self.spend(open.len());
        (self.starts(p, quote_slice) && self.starts(p + quotes, hash_slice))
            .then_some(p + open.len())
    }

    /// Matches `\\(:?["\\bfnrst]|u\{\h{1,6}})`.
    fn match_escape(&self, p: usize) -> Option<usize> {
        if self.s.get(p) != Some(&b'\\') {
            return None;
        }
        if self.starts(p + 1, b"u{") {
            let mut i = p + 3;
            while i < p + 9 && self.s.get(i).is_some_and(u8::is_ascii_hexdigit) {
                i += 1;
            }
            return (i > p + 3 && self.s.get(i) == Some(&b'}')).then_some(i + 1);
        }
        let letter_at = p + 1 + usize::from(self.s.get(p + 1) == Some(&b':'));
        let is_esc = self
            .s
            .get(letter_at)
            .is_some_and(|&b| matches!(b, b'"' | b'\\' | b'b' | b'f' | b'n' | b'r' | b's' | b't'));
        is_esc.then_some(letter_at + 1)
    }

    /// Matches `/\*[!*](?![*/])`.
    fn match_block_doc_comment(&self, p: usize) -> Option<usize> {
        let valid = self.starts(p, b"/*")
            && matches!(self.s.get(p + 2), Some(b'!' | b'*'))
            && !matches!(self.s.get(p + 3), Some(b'*' | b'/'));
        valid.then_some(p + 3)
    }

    /// Matches `/-\s*\{`.
    fn match_slashdash_block(&self, p: usize) -> Option<usize> {
        if !self.starts(p, b"/-") {
            return None;
        }
        let i = self.skip_spaces(p + 2);
        self.spend(i - p);
        (self.s.get(i) == Some(&b'{')).then_some(i + 1)
    }

    /// Matches `(?<!^)\s*/-\s*`.
    fn match_slashdash_comment(&self, p: usize) -> Option<usize> {
        if p == 0 || (p > 1 && p > self.pos && matches!(self.s.get(p - 1), Some(b' ' | b'\t'))) {
            return None;
        }
        let i = self.skip_spaces(p);
        if !self.starts(i, b"/-") {
            self.spend(i - p);
            return None;
        }
        let end = self.skip_spaces_including_nl(i + 2);
        self.spend(end - p);
        Some(end)
    }

    /// Matches `\s`.
    fn match_slashdash_comment_end(&self, p: usize) -> Option<usize> {
        match self.char_at(p) {
            Some((c, next)) if classes::is_space(c) => Some(next),
            None if p == self.lim() && self.nl => Some(p + 1),
            _ => None,
        }
    }

    /// Matches `(?<=^)\s*/-[^{]+$`.
    fn match_slashdash_node(&self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let i = self.skip_spaces(0);
        if !self.starts(i, b"/-") {
            self.spend(i);
            return None;
        }
        let after = i + 2;
        let rest = self.text(after, self.lim());
        self.spend(self.lim());
        let end = self.lim() + usize::from(self.nl);
        (end > after && memchr(b'{', rest).is_none()).then_some(end)
    }

    /// Matches `;|(?<!\\)$`.
    fn match_slashdash_node_end(&self, p: usize) -> Option<usize> {
        if self.s.get(p) == Some(&b';') {
            return Some(p + 1);
        }
        if p == self.lim() {
            let escaped = p > 0 && self.s.get(p - 1) == Some(&b'\\');
            return (!escaped).then_some(p);
        }
        (self.nl && p == self.lim() + 1).then_some(p)
    }

    /// Matches `(?<=^)\s*/-[^{]+\{`.
    fn match_slashdash_node_children(&self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let i = self.skip_spaces(0);
        if !self.starts(i, b"/-") {
            self.spend(i);
            return None;
        }
        let after = i + 2;
        let rest = self.text(after, self.lim());
        let brace = memchr(b'{', rest);
        self.spend(after + brace.unwrap_or(rest.len()));
        brace
            .filter(|&offset| offset > 0)
            .map(|offset| after + offset + 1)
    }

    /// Matches ``(?![]#/;=\[\\{}])[!$-.:<>?@^_`|~\w]+\d*[!$-.:<>?@^_`|~\w]*
    /// (=)``.
    fn match_attribute(&mut self, p: usize) -> Option<usize> {
        let eq = self.scan_ident(p)?;
        if self.s.get(eq) != Some(&b'=') {
            return None;
        }
        self.capture(1, eq, eq + 1);
        Some(eq + 1)
    }

    /// Matches a node name after `;`, `{`, or line start.
    fn match_node_name(&self, p: usize) -> Option<usize> {
        let anchored = p == 0 || matches!(self.s.get(p - 1), Some(b';' | b'{'));
        if !anchored {
            return None;
        }
        let i = self.skip_spaces(p);
        self.spend(i - p);
        self.scan_ident(i)
    }

    /// Scans ``[!$-.:<>?@^_`|~\w]+`` starting at `p`.
    fn scan_ident(&self, p: usize) -> Option<usize> {
        let mut i = p;
        while let Some((c, next)) = self.char_at(i) {
            if is_kdl_ident(c) {
                i = next;
            } else {
                break;
            }
        }
        self.spend(i - p);
        (i > p).then_some(i)
    }

    /// Skips `[0-9_]*` starting at `p`.
    fn skip_digits_or_underscore(&self, p: usize) -> usize {
        self.skip(p, |b| b.is_ascii_digit() || b == b'_')
    }

    /// Skips `\s*` on the current line starting at `p`.
    fn skip_spaces(&self, p: usize) -> usize {
        let mut i = p;
        while let Some((c, next)) = self.char_at(i) {
            if classes::is_space(c) {
                i = next;
            } else {
                break;
            }
        }
        i
    }

    /// Skips `\s*` starting at `p`, including the trailing line feed when
    /// reached.
    fn skip_spaces_including_nl(&self, p: usize) -> usize {
        let i = self.skip_spaces(p);
        if i == self.lim() && self.nl { i + 1 } else { i }
    }

    /// Whether a word boundary `\b` stands at `p`.
    fn at_word_boundary(&self, p: usize) -> bool {
        self.is_word_before(p) != self.is_word_at(p)
    }

    /// Whether the character immediately before `p` is a `\w` character.
    fn is_word_before(&self, p: usize) -> bool {
        self.char_before(p).is_some_and(classes::is_word)
    }

    /// Whether the character at `p` is a `\w` character.
    fn is_word_at(&self, p: usize) -> bool {
        self.char_at(p).is_some_and(|(c, _)| classes::is_word(c))
    }
}

/// Whether `c` matches ``[!$-.:<>?@^_`|~\w]``.
fn is_kdl_ident(c: char) -> bool {
    if c.is_ascii() {
        matches!(
            c,
            '!' | '$'
                ..='.'
                | '0'..='9'
                | ':'
                | '<'
                | '>'
                | '?'
                | '@'
                | 'A'..='Z'
                | '^'
                | '_'
                | '`'
                | 'a'..='z'
                | '|'
                | '~'
        )
    } else {
        classes::is_word(c)
    }
}
