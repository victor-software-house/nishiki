//! Functions, closures, arrow functions, constructors and methods.

use crate::{
    php::{engine::Lexer, matchers::ReturnEnd},
    php_family::matchers::Spaces,
    rules::Chars,
};

impl Lexer<'_> {
    /// `(?i)\b(word)\s*(?=&?\s*\()`, for `function` and `fn`.
    pub(in crate::php::matchers) fn function_keyword(
        &mut self,
        p: usize,
        word: &[u8],
    ) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let end = self.ilit(p, word)?;
        let at = self.space_end(end);
        let amp = at + usize::from(self.at(at) == b'&');
        if self.at(self.space_end(amp)) != b'(' {
            return None;
        }
        self.capture(1, p, end);
        Some(at)
    }

    /// `(&)?\s*(\()`.
    pub(in crate::php::matchers) fn parameters_open(&mut self, p: usize) -> Option<usize> {
        let amp = self.at(p) == b'&';
        let open = self.space_end(p + usize::from(amp));
        if self.at(open) != b'(' {
            return None;
        }
        if amp {
            self.capture(1, p, p + 1);
        }
        self.capture(2, open, open + 1);
        Some(open + 1)
    }

    /// `(?:(&)\s*)?(\()`.
    pub(in crate::php::matchers) fn arrow_parameters_open(&mut self, p: usize) -> Option<usize> {
        if self.at(p) == b'&' {
            let open = self.space_end(p + 1);
            if self.at(open) != b'(' {
                return None;
            }
            self.capture(1, p, p + 1);
            self.capture(2, open, open + 1);
            return Some(open + 1);
        }
        let end = self.lit(p, b"(")?;
        self.capture(2, p, end);
        Some(end)
    }

    /// `(?i)((?:(&)\s*)?(\$+)NAME)\s*(?=[),])`.
    pub(in crate::php::matchers) fn closure_use_variable(&mut self, p: usize) -> Option<usize> {
        let amp = self.at(p) == b'&';
        let dollars = if amp { self.space_end(p + 1) } else { p };
        let name_at = self.skip(dollars, |b| b == b'$');
        if name_at == dollars {
            return None;
        }
        let end = self.name(name_at)?;
        let after = self.space_end(end);
        if !matches!(self.at(after), b')' | b',') || after >= self.lim() {
            return None;
        }
        self.capture(1, p, end);
        if amp {
            self.capture(2, p, p + 1);
        }
        self.capture(3, dollars, name_at);
        Some(after)
    }

    /// `(?i)(:)\s*(T)(?=\s*(?:\{|/[*/]|#|$))` for a function, and with `=>`
    /// in place of `\{` for an arrow function.
    pub(in crate::php::matchers) fn return_type(
        &mut self,
        p: usize,
        follows: ReturnEnd,
    ) -> Option<usize> {
        if self.at(p) != b':' {
            return None;
        }
        let (at, end) = self.after_spaces(p + 1, Spaces::Any, |lexer, at| {
            lexer.each_type(at, &mut |lexer, end| {
                let next = lexer.space_end(end);
                let body = match follows {
                    ReturnEnd::Brace => lexer.at(next) == b'{' && next < lexer.lim(),
                    ReturnEnd::Arrow => lexer.starts(next, b"=>"),
                };
                let comment = lexer.starts(next, b"/*")
                    || lexer.starts(next, b"//")
                    || lexer.starts(next, b"#");
                (body || comment || lexer.at_eol(next)).then_some(end)
            })
        })?;
        self.capture(1, p, p + 1);
        self.capture(2, at, end);
        Some(end)
    }

    /// `((?:(?:a|b|…)\s+)*)`: case-sensitive modifiers before `function`, and
    /// where they end.
    fn modifiers(&self, p: usize, words: &[&[u8]]) -> usize {
        let mut at = p;
        while let Some(end) = words.iter().find_map(|word| self.lit(at, word)) {
            let next = self.space_end(end);
            if next == end {
                break;
            }
            at = next;
        }
        at
    }

    /// `((?:(?:final|abstract|public|private|protected)\s+)*)(function)\
    /// s+(__construct)\s*(\()`.
    pub(in crate::php::matchers) fn constructor(&mut self, p: usize) -> Option<usize> {
        let at = self.modifiers(
            p,
            &[b"final", b"abstract", b"public", b"private", b"protected"],
        );
        let function_end = self.lit(at, b"function")?;
        let name_at = self.space_end(function_end);
        if name_at == function_end {
            return None;
        }
        let name = self.lit(name_at, b"__construct")?;
        let open = self.space_end(name);
        if self.at(open) != b'(' {
            return None;
        }
        self.capture(1, p, at);
        self.capture(2, at, function_end);
        self.capture(3, name_at, name);
        self.capture(4, open, open + 1);
        Some(open + 1)
    }

    /// `(?=\s*(?:\{|/[*/]|#|$|;))`, after a signature.
    fn body_follows(&self, p: usize) -> bool {
        let at = self.space_end(p);
        (matches!(self.at(at), b'{' | b'#' | b';') && at < self.lim())
            || self.starts(at, b"/*")
            || self.starts(at, b"//")
            || self.at_eol(at)
    }

    /// The end of a constructor's parameters:
    ///
    /// ```text
    /// (?i)(\))\s*(:\s*(?:\?\s*)?(?!\s)[\&()0-9\\_a-z|\x7F-\x{10FFFF}\s]+(?<!\s))?(?=\s*(?:\{|/[*/]|#|$|;))
    /// ```
    ///
    /// The class run gives back one character at a time until it ends on a
    /// character that is not `\s` and a body follows.
    pub(in crate::php::matchers) fn constructor_close(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b')' || p >= self.lim() {
            return None;
        }
        let at = self.space_end(p + 1);
        if self.at(at) == b':' {
            let mut from = self.space_end(at + 1);
            if self.at(from) == b'?' {
                from = self.space_end(from + 1);
            }
            if self.space_at(from) == 0 {
                let in_class = |lexer: &Self, i: usize| {
                    let b = lexer.at(i);
                    lexer.space_at(i) > 0
                        || matches!(b, b'&' | b'(' | b')' | b'\\' | b'_' | b'|')
                        || b.is_ascii_alphanumeric()
                        || b >= 0x7f
                };
                let mut end = from;
                while self.avail(end) && in_class(self, end) {
                    end = if end == self.lim() { end + 1 } else { self.char_end(end) };
                }
                self.spend(end - from);
                while end > from {
                    let last_space = self.space_at(self.char_start_before(end)) > 0
                        && end <= self.lim()
                        || end == self.lim() + 1;
                    if !last_space && self.body_follows(end) {
                        self.capture(1, p, p + 1);
                        self.capture(2, at, end);
                        return Some(end);
                    }
                    end = self.char_start_before(end);
                }
            }
        }
        if !self.body_follows(at) {
            return None;
        }
        self.capture(1, p, p + 1);
        Some(at)
    }

    /// A method head:
    ///
    /// ```text
    /// ((?:(?:final|abstract|public|private|protected|static)\s+)*)(function)\s+
    /// (?i:(__(?:call|construct|…|unserialize))|(&)?\s*([A-Z_a-z\x7F-\x{10FFFF}][0-9A-Z_a-z\x7F-\x{10FFFF}]*))\s*(\()
    /// ```
    pub(in crate::php::matchers) fn method_head(&mut self, p: usize) -> Option<usize> {
        let at = self.modifiers(
            p,
            &[
                b"final",
                b"abstract",
                b"public",
                b"private",
                b"protected",
                b"static",
            ],
        );
        let function_end = self.lit(at, b"function")?;
        let name_at = self.space_end(function_end);
        if name_at == function_end {
            return None;
        }
        let magic: [&[u8]; 18] = [
            b"__call",
            b"__construct",
            b"__debugInfo",
            b"__destruct",
            b"__get",
            b"__set",
            b"__isset",
            b"__unset",
            b"__toString",
            b"__clone",
            b"__set_state",
            b"__sleep",
            b"__wakeup",
            b"__autoload",
            b"__invoke",
            b"__callStatic",
            b"__serialize",
            b"__unserialize",
        ];
        let opens = |lexer: &Self, end: usize| {
            let open = lexer.space_end(end);
            (lexer.at(open) == b'(').then_some(open)
        };
        for word in magic {
            if let Some(end) = self.ilit(name_at, word)
                && let Some(open) = opens(self, end)
            {
                self.capture(1, p, at);
                self.capture(2, at, function_end);
                self.capture(3, name_at, end);
                self.capture(6, open, open + 1);
                return Some(open + 1);
            }
        }
        let amp = self.at(name_at) == b'&';
        let (from, spaces) =
            if amp { (name_at + 1, Spaces::Any) } else { (function_end, Spaces::Some) };
        let (name_from, name) = self.after_spaces(from, spaces, Self::name)?;
        let open = opens(self, name)?;
        self.capture(1, p, at);
        self.capture(2, at, function_end);
        if amp {
            self.capture(4, name_at, name_at + 1);
        }
        self.capture(5, name_from, name);
        self.capture(6, open, open + 1);
        Some(open + 1)
    }

    /// `(?i)(\))(?:\s*(:)\s*(T))?(?=\s*(?:\{|/[*/]|#|$|;))`.
    pub(in crate::php::matchers) fn method_close(&mut self, p: usize) -> Option<usize> {
        (self.at(p) == b')' && p < self.lim()).then_some(())?;
        let colon = self.space_end(p + 1);
        if self.at(colon) == b':'
            && let Some((at, end)) = self.after_spaces(colon + 1, Spaces::Any, |lexer, at| {
                lexer.each_type(at, &mut |lexer, end| lexer.body_follows(end).then_some(end))
            })
        {
            self.capture(1, p, p + 1);
            self.capture(2, colon, colon + 1);
            self.capture(3, at, end);
            return Some(end);
        }
        self.body_follows(p + 1).then(|| {
            self.capture(1, p, p + 1);
            p + 1
        })
    }
}
