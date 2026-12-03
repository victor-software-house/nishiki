//! Svelte directives, attribute key-value pairs, values and attachments.

use crate::classes::is_alnum;
use crate::rules::Chars;
use crate::svelte::engine::Lexer;

/// The directive keywords of `attributes-directives`, in the grammar's order.
const DIRECTIVES: &[&[u8]] = &[
    b"on",
    b"use",
    b"bind",
    b"transition",
    b"in",
    b"out",
    b"animate",
    b"let",
    b"class",
    b"style",
];

impl Lexer<'_> {
    /// `(?<=(words):)`: one of `words` and a `:` end at `p`.
    pub(super) fn after_word(&self, p: usize, words: &[&[u8]]) -> bool {
        p > 0
            && self.at(p - 1) == b':'
            && words.iter().any(|word| self.text(0, p - 1).ends_with(word))
    }

    /// `(?<=bind:)this$` for `bind:this=...`.
    pub(super) fn directive_bind_this(&self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"this")?;
        (self.after_word(p, &[b"bind"]) && self.at_eol(end)).then_some(end)
    }

    /// `((?:--)?[$_[:alpha:]][-$_[:alnum:]]*)` at `p`.
    fn attribute_name(&self, p: usize) -> Option<usize> {
        let start = if self.starts(p, b"--") && self.ident_start(p + 2).is_some() {
            p + 2
        } else {
            p
        };
        let first = self.ident_start(start)?;
        Some(self.skip_chars(start + first, |c| {
            c == '-' || c == '$' || c == '_' || is_alnum(c)
        }))
    }

    /// `attributes-directives`' begin: the keyword (group 1), the `:` (2),
    /// the name before an `=` (3) or the name (4), and the modifiers (5).
    pub(super) fn directive(&mut self, p: usize) -> Option<usize> {
        if self.prev(p) == Some(b'<') {
            return None;
        }
        let (keyword, colon) = DIRECTIVES.iter().find_map(|word| {
            let end = self.lit(p, word)?;
            (self.at(end) == b':').then_some((end, end + 1))
        })?;
        let name = self.attribute_name(colon)?;
        self.capture(1, p, keyword);
        self.capture(2, keyword, colon);
        if self.at(self.space_end(name)) == b'=' {
            self.capture(3, colon, name);
        } else {
            self.capture(4, colon, name);
        }
        let mut end = name;
        while self.at(end) == b'|' {
            let word = self.word_end(end + 1);
            if word == end + 1 {
                break;
            }
            self.capture(6, end, word);
            end = word;
        }
        self.capture(5, name, end);
        Some(end)
    }

    /// End of a directive or attribute assignment right-hand side.
    pub(super) fn attribute_assign_end(&self, p: usize) -> Option<usize> {
        let ended = self
            .prev(p)
            .is_some_and(|b| b != b'=' && !b.is_ascii_whitespace())
            && self.at(self.space_end(p)) != b'=';
        (ended || self.starts(p, b"/>") || self.at(p) == b'>').then_some(p)
    }

    /// An unquoted HTML attribute value up to whitespace, quote or tag syntax.
    pub(super) fn attribute_unquoted(&self, p: usize) -> Option<usize> {
        let mut end = p;
        loop {
            let b = self.at(end);
            if end >= self.lim() {
                break;
            }
            if b == b'/' {
                if self.at(end + 1) == b'>' {
                    break;
                }
            } else if matches!(b, b'"' | b'\'' | b'<' | b'=' | b'>' | b'`')
                || self.space_at(end) > 0
            {
                break;
            }
            end = self.char_end(end);
        }
        (end > p).then_some(end)
    }

    /// `(["'])`, opening a quoted attribute value.
    pub(super) fn attribute_quote_open(&mut self, p: usize) -> Option<usize> {
        if !matches!(self.at(p), b'"' | b'\'') || p >= self.lim() {
            return None;
        }
        self.capture(1, p, p + 1);
        Some(p + 1)
    }

    /// An attribute name, recorded as group 1.
    pub(super) fn attribute_key(&mut self, p: usize) -> Option<usize> {
        let end = self.attribute_name(p)?;
        self.capture(1, p, end);
        Some(end)
    }

    /// `(?<![:=])\s*({@attach\s)`, opening an `@attach` attribute.
    pub(super) fn attribute_attach(&mut self, p: usize) -> Option<usize> {
        if self.prev(p).is_some_and(|b| b == b':' || b == b'=') {
            return None;
        }
        let start = self.space_end(p);
        let at = self.lit(start, b"{@attach")?;
        let width = self.space_at(at);
        (width > 0).then(|| {
            self.capture(1, start, at + width);
            at + width
        })
    }

    /// `(?<![:=])\s*(\{)`, opening a shorthand interpolated attribute.
    pub(super) fn attribute_interpolated(&mut self, p: usize) -> Option<usize> {
        if self.prev(p).is_some_and(|b| b == b':' || b == b'=') {
            return None;
        }
        let start = self.space_end(p);
        let end = self.lit(start, b"{")?;
        self.capture(1, start, end);
        Some(end)
    }

    /// `(["'])([.0-9_]+[%\w]{0,4})(\1)|([.0-9_]+[%\w]{0,4})(?=\s|/?>)`.
    /// The first run takes every `[.0-9_]`: a shorter one leaves the second
    /// run more to cover, and `.` is not in it.
    pub(super) fn number_value(&mut self, p: usize) -> Option<usize> {
        let quote = self.at(p);
        let quoted = matches!(quote, b'"' | b'\'') && p < self.lim();
        let start = if quoted { p + 1 } else { p };
        let digits = self.skip(start, |b| b == b'.' || b == b'_' || b.is_ascii_digit());
        if digits == start {
            return None;
        }
        let mut end = digits;
        for _ in 0..4 {
            match self.word_at(end) {
                Some(width) => end += width,
                None if self.at(end) == b'%' && end < self.lim() => end += 1,
                None => break,
            }
        }
        if quoted {
            if self.at(end) != quote || end >= self.lim() {
                return None;
            }
            self.capture(1, p, p + 1);
            self.capture(2, start, end);
            self.capture(3, end, end + 1);
            return Some(end + 1);
        }
        let follows = self.space_at(end) > 0 || self.at(end) == b'>' || self.starts(end, b"/>");
        follows.then(|| {
            self.capture(4, start, end);
            end
        })
    }
}
