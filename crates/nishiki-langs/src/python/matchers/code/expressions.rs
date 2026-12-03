//! Operators, builtins, names, indexing, calls and member access.

use super::Member;
use crate::classes;
use crate::python::engine::Lexer;
use crate::rules::Chars;

impl Lexer<'_> {
    /// The match of `operator`.
    ///
    /// The branches match, in order:
    /// - `(<<|>>|[\&^|~])`;
    /// - `(\*\*|[-%*+]|//|[/@])`;
    /// - `(!=|==|>=|<=|[<>])`;
    /// - `(:=)`.
    pub(super) fn operator(&mut self, p: usize) -> Option<usize> {
        if let Some(end) = self.keyword_operator(p) {
            return Some(end);
        }
        let b = self.at(p);
        if p >= self.lim() {
            return None;
        }
        let two = |me: &Self, text: &[u8]| me.starts(p, text);
        if two(self, b"<<") || two(self, b">>") {
            self.capture(3, p, p + 2);
            return Some(p + 2);
        }
        if matches!(b, b'&' | b'^' | b'|' | b'~') {
            self.capture(3, p, p + 1);
            return Some(p + 1);
        }
        if two(self, b"**") || two(self, b"//") {
            self.capture(4, p, p + 2);
            return Some(p + 2);
        }
        if matches!(b, b'-' | b'%' | b'*' | b'+' | b'/' | b'@') {
            self.capture(4, p, p + 1);
            return Some(p + 1);
        }
        if two(self, b"!=") || two(self, b"==") || two(self, b">=") || two(self, b"<=") {
            self.capture(5, p, p + 2);
            return Some(p + 2);
        }
        if matches!(b, b'<' | b'>') {
            self.capture(5, p, p + 1);
            return Some(p + 1);
        }
        if two(self, b":=") {
            self.capture(6, p, p + 2);
            return Some(p + 2);
        }
        None
    }

    /// The first alternative of `operator`:
    /// `\b(?<!\.)(?:(and|or|not|in|is)|(for|if|else|await|yield(?:\s+from)?))(?
    /// !\s*:)\b`.
    ///
    /// `(?:\s+from)?` is tried first, then without it.
    fn keyword_operator(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) || self.prev_is(p, b'.') {
            return None;
        }
        let end = self.word_end(p);
        let word = self.text(p, end);
        let not_before_colon = |me: &Self, at: usize| {
            let q = me.space_end(at);
            !(q < me.lim() && me.at(q) == b':')
        };
        if matches!(word, b"and" | b"or" | b"not" | b"in" | b"is") {
            if !not_before_colon(self, end) {
                return None;
            }
            self.capture(1, p, end);
            return Some(end);
        }
        if matches!(word, b"for" | b"if" | b"else" | b"await") {
            if !not_before_colon(self, end) {
                return None;
            }
            self.capture(2, p, end);
            return Some(end);
        }
        if word == b"yield" {
            let q = self.space_end(end);
            if q > end && self.starts(q, b"from") {
                let e = q + 4;
                if self.boundary(e) && not_before_colon(self, e) {
                    self.capture(2, p, e);
                    return Some(e);
                }
            }
            if !not_before_colon(self, end) {
                return None;
            }
            self.capture(2, p, end);
            return Some(end);
        }
        None
    }

    /// The match `<<=|>>=|//=|\*\*=|\+=|-=|/=|@=|\*=|%=|~=|\^=|&=|\|=|=(?!=)`.
    pub(super) fn assignment_operator(&self, p: usize) -> Option<usize> {
        for op in [
            &b"<<="[..],
            b">>=",
            b"//=",
            b"**=",
            b"+=",
            b"-=",
            b"/=",
            b"@=",
            b"*=",
            b"%=",
            b"~=",
            b"^=",
            b"&=",
            b"|=",
        ] {
            if self.starts(p, op) {
                return Some(p + op.len());
            }
        }
        self.equals_alone(p)
    }

    /// The begin `\b(?=[_[:alpha:]]\w*\s*\[)`.
    pub(super) fn item_access_begin(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let e = self.ident_end(p)?;
        let q = self.space_end(e);
        (self.at(q) == b'[' && q < self.lim()).then_some(p)
    }

    /// The match `\b(?<!\.)(?:(self)|(cls))\b`.
    pub(super) fn special_variables(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) || self.prev_is(p, b'.') {
            return None;
        }
        let end = self.word_end(p);
        match self.text(p, end) {
            b"self" => self.capture(1, p, end),
            b"cls" => self.capture(2, p, end),
            _ => return None,
        }
        Some(end)
    }

    /// A match `(?<!\.)\b(words)\b` of a builtin.
    pub(super) fn builtin(&mut self, p: usize, list: u8) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        let end = self.word_listed(p, list)?;
        self.capture(1, p, end);
        Some(end)
    }

    /// A match `\b(__(?:names)__)\b`.
    pub(super) fn magic(&mut self, p: usize, list: u8) -> Option<usize> {
        let end = self.word_listed(p, list)?;
        self.capture(1, p, end);
        Some(end)
    }

    /// The match `\b(_*\p{upper}[_\d]*\p{upper})[[:upper:]\d]*(_\w*)?\b`.
    ///
    /// It takes the first capital, then underscores and digits, then a second
    /// capital.
    /// Capitals and digits follow.
    /// An underscore then ends the match at the word's end.
    pub(super) fn special_names(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let end = self.word_end(p);
        let upper = classes::is_upper;
        let mut i = self.skip(p, |b| b == b'_');
        let (c, next) = self.char_at(i)?;
        if !upper(c) || next > end {
            return None;
        }
        i = next;
        while let Some((c, after)) = self.char_at(i)
            && (c == '_' || classes::is_digit(c))
        {
            self.spend(1);
            i = after;
        }
        let (c, next) = self.char_at(i)?;
        if !upper(c) || next > end {
            return None;
        }
        i = next;
        while i < end {
            self.spend(1);
            let (c, next) = self.char_at(i)?;
            if upper(c) || classes::is_digit(c) {
                i = next;
            } else {
                return (c == '_').then_some(end);
            }
        }
        Some(end)
    }

    /// The match `\b([_[:alpha:]]\w*)\b`.
    pub(super) fn bounded_ident(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let end = self.ident_end(p)?;
        self.capture(1, p, end);
        Some(end)
    }

    /// The begin `(?<=[])])\s*(?=\()`.
    pub(super) fn odd_call_begin(&self, p: usize) -> Option<usize> {
        if !(self.prev_is(p, b']') || self.prev_is(p, b')')) {
            return None;
        }
        let q = self.space_end(p);
        (self.at(q) == b'(' && q < self.lim()).then_some(q)
    }

    /// The begin `\b(?=([_[:alpha:]]\w*)\s*(\())`.
    pub(super) fn call_begin(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let e = self.ident_end(p)?;
        let q = self.space_end(e);
        (self.at(q) == b'(' && q < self.lim()).then_some(p)
    }

    /// The end `(?=\))(?!\)\s*\()`.
    pub(super) fn arguments_end(&self, p: usize) -> Option<usize> {
        if self.at(p) != b')' || p >= self.lim() {
            return None;
        }
        let q = self.space_end(p + 1);
        (!(self.at(q) == b'(' && q < self.lim())).then_some(p)
    }

    /// The match `(?:(?<=[(,])|^)\s*(\*{1,2})`.
    pub(super) fn argument_unpacking(&mut self, p: usize) -> Option<usize> {
        if !(self.prev_is(p, b'(') || self.prev_is(p, b',') || p == 0) {
            return None;
        }
        let q = self.space_end(p);
        let end = self.star_run(q)?;
        self.capture(1, q, end);
        Some(end)
    }

    /// The match `\s*(\))\s*(\()`.
    pub(super) fn close_open(&mut self, p: usize) -> Option<usize> {
        let q = self.space_end(p);
        if self.at(q) != b')' || q >= self.lim() {
            return None;
        }
        let r = self.space_end(q + 1);
        if self.at(r) != b'(' || r >= self.lim() {
            return None;
        }
        self.capture(1, q, q + 1);
        self.capture(2, r, r + 1);
        Some(r + 1)
    }

    /// The begin `(\.)\s*(?!\.)`.
    ///
    /// The spaces give one back, so that the lookahead sees a space.
    pub(super) fn member_access_begin(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'.' || p >= self.lim() {
            return None;
        }
        let q = self.space_end(p + 1);
        let end = if self.at(q) == b'.' && q < self.lim() {
            if q == p + 1 {
                return None;
            }
            q - 1
        } else {
            q
        };
        self.capture(1, p, p + 1);
        Some(end)
    }

    /// The end `(?<=\S)(?=\W)|(^|(?<=\s))(?=[^\\\w\s])|$` of `member-access`,
    /// or `(?<=\S)(?=\W)|$` of `member-access-class`.
    ///
    /// `(?=\W)` takes any character that is not a word character, the line
    /// feed included.
    pub(super) fn member_access_end(&self, p: usize, member: Member) -> Option<usize> {
        let prev_non_space = p > 0 && self.char_before(p).is_some_and(|c| !classes::is_space(c));
        let word = self.word_at(p).is_some();
        if prev_non_space && !word && p <= self.lim() {
            return Some(p);
        }
        if member == Member::Access && p < self.lim() {
            let prev_space = p == 0 || self.char_before(p).is_some_and(classes::is_space);
            if prev_space && !word && self.space_at(p) == 0 && self.at(p) != b'\\' {
                return Some(p);
            }
        }
        self.at_eol(p).then_some(p)
    }
}
