//! Operators, builtins, names, indexing, calls and member access.

use super::Member;
use crate::{classes, python::engine::Lexer, rules::Chars};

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
        (p < self.lim()).then_some(())?;
        let (slot, len) = match (self.at(p), self.at(p + 1)) {
            (b'<', b'<') | (b'>', b'>') if p + 1 < self.lim() => (3, 2),
            (b'&' | b'^' | b'|' | b'~', _) => (3, 1),
            (b'*', b'*') | (b'/', b'/') if p + 1 < self.lim() => (4, 2),
            (b'-' | b'%' | b'*' | b'+' | b'/' | b'@', _) => (4, 1),
            (b'!' | b'=' | b'>' | b'<', b'=') if p + 1 < self.lim() => (5, 2),
            (b'<' | b'>', _) => (5, 1),
            (b':', b'=') if p + 1 < self.lim() => (6, 2),
            _ => return None,
        };
        self.capture(slot, p, p + len);
        Some(p + len)
    }

    /// The first alternative of `operator`:
    /// `\b(?<!\.)(?:(and|or|not|in|is)|(for|if|else|await|yield(?:\s+from)?))(?
    /// !\s*:)\b`.
    ///
    /// `(?:\s+from)?` is tried first, then without it.
    fn keyword_operator(&mut self, p: usize) -> Option<usize> {
        (self.boundary(p) && !self.prev_is(p, b'.')).then_some(())?;
        let end = self.word_end(p);
        let not_before_colon = |me: &Self, at: usize| {
            let q = me.space_end(at);
            !(q < me.lim() && me.at(q) == b':')
        };
        let (slot, matched_end) = match self.text(p, end) {
            b"and" | b"or" | b"not" | b"in" | b"is" if not_before_colon(self, end) => (1, end),
            b"for" | b"if" | b"else" | b"await" if not_before_colon(self, end) => (2, end),
            b"yield" => {
                let q = self.space_end(end);
                let yield_from = (q > end && self.starts(q, b"from"))
                    .then_some(q + 4)
                    .filter(|&e| self.boundary(e) && not_before_colon(self, e));
                let target = yield_from.or_else(|| not_before_colon(self, end).then_some(end))?;
                (2, target)
            }
            _ => return None,
        };
        self.capture(slot, p, matched_end);
        Some(matched_end)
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
        self.boundary(p).then_some(())?;
        let end = self.word_end(p);
        let upper = classes::is_upper;
        let next_upper = |at: usize| {
            self.char_at(at)
                .filter(|&(c, next)| upper(c) && next <= end)
                .map(|(_, next)| next)
        };
        let mut i = next_upper(self.skip(p, |b| b == b'_'))?;
        while let Some((c, after)) = self.char_at(i)
            && (c == '_' || classes::is_digit(c))
        {
            self.spend(1);
            i = after;
        }
        i = next_upper(i)?;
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
