//! Classes, functions, lambdas, parameters and decorators.

use super::Equals;
use crate::classes::{self, is_alpha};
use crate::python::engine::Lexer;
use crate::rules::Chars;

impl Lexer<'_> {
    /// The match `((?<=\.)lambda|lambda(?=\s*[.=]))`.
    pub(super) fn lambda_member(&mut self, p: usize) -> Option<usize> {
        if !self.starts(p, b"lambda") {
            return None;
        }
        let after = self.space_end(p + 6);
        if self.prev_is(p, b'.') || matches!(self.at(after), b'.' | b'=') && after < self.lim() {
            self.capture(1, p, p + 6);
            return Some(p + 6);
        }
        None
    }

    /// The match `\b(lambda)\s*?(?=[\n,]|$)`.
    pub(super) fn lambda_bare(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) || !self.starts(p, b"lambda") {
            return None;
        }
        let mut q = p + 6;
        loop {
            self.spend(1);
            if self.at(q) == b'\n' && q == self.lim()
                || self.at(q) == b',' && q < self.lim()
                || self.at_eol(q)
            {
                self.capture(1, p, p + 6);
                return Some(q);
            }
            let width = self.space_at(q);
            if width == 0 {
                return None;
            }
            q += width;
        }
    }

    /// The begin `\b(lambda)\b`.
    pub(super) fn lambda_begin(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) || !self.starts(p, b"lambda") || !self.boundary(p + 6) {
            return None;
        }
        self.capture(1, p, p + 6);
        Some(p + 6)
    }

    /// The end `(:)|(\n)`.
    pub(super) fn lambda_end(&mut self, p: usize) -> Option<usize> {
        if self.at(p) == b':' && p < self.lim() {
            self.capture(1, p, p + 1);
            return Some(p + 1);
        }
        (p == self.lim()).then_some(p + 1)
    }

    /// The match `\blambda(?=\s*[),:])` for the set `closers`.
    pub(super) fn lambda_incomplete(&self, p: usize, closers: &[u8]) -> Option<usize> {
        if !self.boundary(p) || !self.starts(p, b"lambda") {
            return None;
        }
        let q = self.space_end(p + 6);
        (q < self.lim() && closers.contains(&self.at(q))).then_some(p + 6)
    }

    /// The match `([_[:alpha:]]\w*)\s*(?:(,)|(?=:|$))`.
    pub(super) fn lambda_parameter(&mut self, p: usize) -> Option<usize> {
        let e = self.ident_end(p)?;
        let q = self.space_end(e);
        self.capture(1, p, e);
        if q < self.lim() && self.at(q) == b',' {
            self.capture(2, q, q + 1);
            return Some(q + 1);
        }
        (q < self.lim() && self.at(q) == b':' || self.at_eol(q)).then_some(q)
    }

    /// The begin `\b([_[:alpha:]]\w*)\s*(=)`, followed by `(?!=)` for
    /// [`Equals::NotDouble`].
    pub(super) fn name_equals(&mut self, p: usize, equals: Equals) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let e = self.ident_end(p)?;
        let q = self.space_end(e);
        if self.at(q) != b'=' || q >= self.lim() {
            return None;
        }
        if equals == Equals::NotDouble && self.at(q + 1) == b'=' && q + 1 < self.lim() {
            return None;
        }
        self.capture(1, p, e);
        self.capture(2, q, q + 1);
        Some(q + 1)
    }

    /// The end `(,)|(?=:|$)`.
    pub(super) fn lambda_default_end(&mut self, p: usize) -> Option<usize> {
        if self.at(p) == b',' && p < self.lim() {
            self.capture(1, p, p + 1);
            return Some(p + 1);
        }
        (self.at(p) == b':' && p < self.lim() || self.at_eol(p)).then_some(p)
    }

    /// The begin `\s*(class)\s+(?=[_[:alpha:]]\w*\s*([(:]))`.
    pub(super) fn class_begin(&mut self, p: usize) -> Option<usize> {
        let class_at = self.space_end(p);
        if !self.starts(class_at, b"class") {
            return None;
        }
        let name_at = self.space_end(class_at + 5);
        if name_at == class_at + 5 {
            return None;
        }
        let name_end = self.ident_end(name_at)?;
        let after = self.space_end(name_end);
        if !(matches!(self.at(after), b'(' | b':') && after < self.lim()) {
            return None;
        }
        self.capture(1, class_at, class_at + 5);
        Some(name_at)
    }

    /// The end `(:)` of a class.
    pub(super) fn class_end(&mut self, p: usize) -> Option<usize> {
        self.colon_ahead(p)?;
        self.capture(1, p, p + 1);
        Some(p + 1)
    }

    /// The end `(?=:)` of a return annotation.
    pub(super) fn colon_ahead(&self, p: usize) -> Option<usize> {
        (self.at(p) == b':' && p < self.lim()).then_some(p)
    }

    /// The begin `\s*(?:\b(async)\s+)?\b(def)\s+(?=[_[:alpha:]]\p{word}*\s*\
    /// ()`.
    ///
    /// It tries the match with `async` first, then without it.
    pub(super) fn def_begin(&mut self, p: usize) -> Option<usize> {
        let q = self.space_end(p);
        if self.boundary(q)
            && self.starts(q, b"async")
            && let r = self.space_end(q + 5)
            && r > q + 5
            && let Some(end) = self.def_after(r)
        {
            self.capture(1, q, q + 5);
            self.capture(2, end.0, end.0 + 3);
            return Some(end.1);
        }
        let end = self.def_after(q)?;
        self.capture(2, end.0, end.0 + 3);
        Some(end.1)
    }

    /// `\b(def)\s+(?=[_[:alpha:]]\p{word}*\s*\()` at `q`: where `def` starts
    /// and where the match ends.
    fn def_after(&self, q: usize) -> Option<(usize, usize)> {
        if !self.boundary(q) || !self.starts(q, b"def") {
            return None;
        }
        let r = self.space_end(q + 3);
        if r == q + 3 {
            return None;
        }
        let e = self.ident_end(r)?;
        let t = self.space_end(e);
        (self.at(t) == b'(' && t < self.lim()).then_some((q, r))
    }

    /// The end `(:|(?=[\n"#']))` of a function declaration.
    pub(super) fn def_end(&mut self, p: usize) -> Option<usize> {
        if self.at(p) == b':' && p < self.lim() {
            self.capture(1, p, p + 1);
            return Some(p + 1);
        }
        let b = self.at(p);
        (p == self.lim() || matches!(b, b'"' | b'#' | b'\'')).then_some(p)
    }

    /// The match `\b((self)|(cls))\b\s*(?:(,)|(?=\)))`.
    pub(super) fn parameter_special(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let end = self.word_end(p);
        let which = match self.text(p, end) {
            b"self" => 2,
            b"cls" => 3,
            _ => return None,
        };
        let q = self.space_end(end);
        if self.at(q) == b',' && q < self.lim() {
            self.capture(4, q, q + 1);
        } else if !(self.at(q) == b')' && q < self.lim()) {
            return None;
        }
        self.capture(1, p, end);
        self.capture(which, p, end);
        Some(if self.at(q) == b',' { q + 1 } else { q })
    }

    /// The match `([_[:alpha:]]\w*)\s*(?:(,)|(?=[\n#)=]))`.
    ///
    /// When the spaces take the line feed, the lookahead sees it again.
    pub(super) fn parameter_name(&mut self, p: usize) -> Option<usize> {
        let e = self.ident_end(p)?;
        let q = self.space_end(e);
        self.capture(1, p, e);
        if q < self.lim() {
            match self.at(q) {
                b',' => {
                    self.capture(2, q, q + 1);
                    return Some(q + 1);
                }
                b'#' | b')' | b'=' => return Some(q),
                _ => return None,
            }
        }
        Some(self.lim())
    }

    /// The end `(,)|(?=\))`.
    pub(super) fn parameter_end(&mut self, p: usize) -> Option<usize> {
        if self.at(p) == b',' && p < self.lim() {
            self.capture(1, p, p + 1);
            return Some(p + 1);
        }
        (self.at(p) == b')' && p < self.lim()).then_some(p)
    }

    /// The begin `\b([_[:alpha:]]\w*)\s*(:)`.
    pub(super) fn annotated_begin(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let e = self.ident_end(p)?;
        let q = self.space_end(e);
        if self.at(q) != b':' || q >= self.lim() {
            return None;
        }
        self.capture(1, p, e);
        self.capture(2, q, q + 1);
        Some(q + 1)
    }

    /// The begin `(->)`.
    pub(super) fn arrow_begin(&mut self, p: usize) -> Option<usize> {
        if !self.starts(p, b"->") {
            return None;
        }
        self.capture(1, p, p + 2);
        Some(p + 2)
    }

    /// The begin `^\s*((@))\s*(?=[_[:alpha:]]\w*)`.
    pub(super) fn decorator_begin(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let q = self.space_end(0);
        if self.at(q) != b'@' || q >= self.lim() {
            return None;
        }
        let r = self.space_end(q + 1);
        let (c, _) = self.char_at(r)?;
        if c != '_' && !is_alpha(c) {
            return None;
        }
        self.capture(1, q, q + 1);
        self.capture(2, q, q + 1);
        Some(r)
    }

    /// The end `(\))(.*?)(?=\s*(?:#|$))|(?=[\n#])`.
    ///
    /// The lazy `.*?` stops at the first place that only white space
    /// separates from a `#` or the end of the line.
    /// That place is before the first `#`, or before the trailing white
    /// space.
    pub(super) fn decorator_end(&mut self, p: usize) -> Option<usize> {
        if self.at(p) == b')' && p < self.lim() {
            let from = p + 1;
            let back = |me: &Self, mut at: usize| {
                while at > from
                    && let Some(c) = me.char_before(at)
                    && classes::is_space(c)
                {
                    at -= c.len_utf8();
                }
                at
            };
            self.spend(self.lim() - from.min(self.lim()));
            let trailing = back(self, self.lim());
            let k = match memchr::memchr(b'#', self.text(from, self.lim())) {
                Some(hash) => back(self, from + hash).min(trailing),
                None => trailing,
            };
            self.capture(1, p, p + 1);
            self.capture(2, p + 1, k);
            return Some(k);
        }
        (p == self.lim() || self.at(p) == b'#').then_some(p)
    }

    /// The match `([_[:alpha:]]\w*)|(\.)` of a decorator's name.
    pub(super) fn decorator_name(&mut self, p: usize) -> Option<usize> {
        if let Some(end) = self.ident_end(p) {
            return Some(end);
        }
        if self.at(p) == b'.' && p < self.lim() {
            self.capture(2, p, p + 1);
            return Some(p + 1);
        }
        None
    }

    /// The match `\s*([^#(.\\_[:alpha:]\s].*?)(?=#|$)`.
    pub(super) fn decorator_junk(&mut self, p: usize) -> Option<usize> {
        let q = self.space_end(p);
        if q >= self.lim() {
            return None;
        }
        let (c, next) = self.char_at(q)?;
        if matches!(c, '#' | '(' | '.' | '\\' | '_') || is_alpha(c) || classes::is_space(c) {
            return None;
        }
        let lim = self.lim();
        let k = memchr::memchr(b'#', self.text(next, lim)).map_or(lim, |hash| next + hash);
        self.spend(k - next);
        self.capture(1, q, k);
        Some(k)
    }
}
