//! Imports, statement keywords, type-hint comments, backticks and line
//! continuations.

use crate::python::engine::{Ahead, Lexer};
use crate::rules::Chars;

/// The keywords of `illegal-names` that name flow control.
const FLOW_KEYWORDS: &[&[u8]] = &[
    b"and",
    b"assert",
    b"async",
    b"await",
    b"break",
    b"class",
    b"continue",
    b"def",
    b"del",
    b"elif",
    b"else",
    b"except",
    b"finally",
    b"for",
    b"from",
    b"global",
    b"if",
    b"in",
    b"is",
    b"nonlocal",
    b"not",
    b"or",
    b"pass",
    b"raise",
    b"return",
    b"try",
    b"while",
    b"with",
    b"yield",
];

/// The words of the `statement-keyword` flow-control match.
const STATEMENT_FLOW: &[&[u8]] = &[
    b"assert",
    b"async",
    b"break",
    b"continue",
    b"del",
    b"elif",
    b"else",
    b"except",
    b"finally",
    b"for",
    b"from",
    b"if",
    b"pass",
    b"raise",
    b"return",
    b"try",
    b"while",
    b"with",
];

/// The typehint names a `# type:` comment scopes.
pub(super) const TYPEHINT_NAMES: &[&[u8]] = &[
    b"Any",
    b"Callable",
    b"Dict",
    b"FrozenSet",
    b"Iterable",
    b"List",
    b"None",
    b"Sequence",
    b"Set",
    b"Tuple",
    b"Union",
    b"bool",
    b"bytes",
    b"float",
    b"int",
    b"object",
    b"str",
];

/// The words of `codetags`.
pub(super) const CODETAGS: &[&[u8]] = &[b"BUG", b"FIXME", b"HACK", b"NOTE", b"TODO", b"XXX"];

impl Lexer<'_> {
    /// The regex `\b(?<!\.)(from)\b(?=.+import)`.
    ///
    /// `.+` takes at least one character before `import`.
    pub(super) fn import_from(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p)
            || self.prev_is(p, b'.')
            || !self.starts(p, b"from")
            || !self.boundary(p + 4)
        {
            return None;
        }
        if self.last(Ahead::Import)? < p + 5 {
            return None;
        }
        self.capture(1, p, p + 4);
        Some(p + 4)
    }

    /// The regex `\b(?<!\.)(import)\b`.
    pub(super) fn keyword_import(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.')
            || !self.boundary(p)
            || !self.starts(p, b"import")
            || !self.boundary(p + 6)
        {
            return None;
        }
        self.capture(1, p, p + 6);
        Some(p + 6)
    }

    /// The regex `\b(?<!\.)as\b`.
    pub(super) fn as_keyword(&self, p: usize) -> Option<usize> {
        (!self.prev_is(p, b'.')
            && self.boundary(p)
            && self.starts(p, b"as")
            && self.boundary(p + 2))
        .then_some(p + 2)
    }

    /// The regex `\b(?<!\.)as\b(?=.*[:\\])`.
    pub(super) fn as_flow(&self, p: usize) -> Option<usize> {
        let end = self.as_keyword(p)?;
        (self.last(Ahead::ColonOrBackslash)? >= end).then_some(end)
    }

    /// The regex `\b(?<!\.)(async|continue|...)\b`.
    pub(super) fn statement_flow(&self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        let end = self.word_in(p, STATEMENT_FLOW)?;
        Some(end)
    }

    /// A keyword with `\b` on both sides, as `\bfor\b`.
    pub(super) fn keyword_zero(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        let end = self.keyword(p, word)?;
        self.capture(0, p, end);
        Some(end)
    }

    /// The begin `#\s*(type:)\s*+(?!$|#)`.
    pub(super) fn typehint_begin(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'#' || p >= self.lim() {
            return None;
        }
        let q = self.space_end(p + 1);
        if !self.starts(q, b"type:") {
            return None;
        }
        let r = self.space_end(q + 5);
        if self.at_eol(r) || self.at(r) == b'#' {
            return None;
        }
        self.capture(1, q, q + 5);
        Some(r)
    }

    /// The match `\Gignore(?=\s*(?:$|#))`.
    pub(super) fn typehint_ignore(&self, p: usize) -> Option<usize> {
        if !(self.g && p == self.pos && self.starts(p, b"ignore")) {
            return None;
        }
        let q = self.space_end(p + 6);
        (self.at_eol(q) || self.at(q) == b'#').then_some(p + 6)
    }

    /// The match `([]()*,.=\[]|(->))`.
    pub(super) fn typehint_punctuation(&self, p: usize) -> Option<usize> {
        if p >= self.lim() {
            return None;
        }
        if matches!(
            self.at(p),
            b']' | b'(' | b')' | b'*' | b',' | b'.' | b'=' | b'['
        ) {
            return Some(p + 1);
        }
        self.lit(p, b"->")
    }

    /// The end `` `|(?<!\\)(\n) ``.
    pub(super) fn backtick_end(&self, p: usize) -> Option<usize> {
        if self.at(p) == b'`' && p < self.lim() {
            return Some(p + 1);
        }
        (p == self.lim() && !self.prev_is(p, b'\\')).then_some(p + 1)
    }

    /// The match of `illegal-names`.
    pub(super) fn illegal_names(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let end = self.word_end(p);
        let word = self.text(p, end);
        debug_assert!(FLOW_KEYWORDS.is_sorted(), "FLOW_KEYWORDS not sorted");
        if FLOW_KEYWORDS.binary_search(&word).is_ok() {
            self.capture(1, p, end);
            return Some(end);
        }
        if word == b"lambda" {
            let after = self.space_end(end);
            if self.prev_is(p, b'.') || matches!(self.at(after), b'.' | b'=') && after < self.lim()
            {
                self.capture(1, p, end);
                return Some(end);
            }
            return None;
        }
        if word == b"as" || word == b"import" {
            self.capture(2, p, end);
            return Some(end);
        }
        None
    }

    /// The match `(\\)\s*(\S.*$\n?)`.
    pub(super) fn continuation_junk(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'\\' || p >= self.lim() {
            return None;
        }
        let q = self.space_end(p + 1);
        if q >= self.lim() {
            return None;
        }
        self.capture(1, p, p + 1);
        self.capture(2, q, self.lim() + 1);
        Some(self.lim() + 1)
    }

    /// The begin `(\\)\s*$\n?`.
    pub(super) fn continuation_begin(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'\\' || p >= self.lim() {
            return None;
        }
        let q = self.space_end(p + 1);
        if q <= self.lim() {
            return None;
        }
        self.capture(1, p, p + 1);
        Some(self.lim() + 1)
    }

    /// The end `(?=^\s*$)|(?!(\s*[Rr]?('''|"""|["']))|\G()$)`.
    ///
    /// It checks `(\s*[Rr]?('''|"""|["']))`, then `\G()$`.
    /// `[Rr]?` is optional, so a quote may follow either way.
    pub(super) fn continuation_end(&self, p: usize) -> Option<usize> {
        if p == 0 && self.space_end(0) > self.lim() {
            return Some(p);
        }
        let q = self.space_end(p);
        if matches!(self.at(q), b'R' | b'r')
            && q < self.lim()
            && matches!(self.at(q + 1), b'\'' | b'"')
            && q + 1 < self.lim()
        {
            return None;
        }
        if matches!(self.at(q), b'\'' | b'"') && q < self.lim() {
            return None;
        }
        if self.g && p == self.pos && self.at_eol(p) {
            return None;
        }
        Some(p)
    }

    /// The match `\b((async\s+)?\s*def)\b`.
    ///
    /// Without `async`, the `\s*` can still take blanks after the boundary.
    pub(super) fn def_keyword(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let try_def =
            |me: &Self, q: usize| (me.starts(q, b"def") && me.boundary(q + 3)).then_some(q + 3);
        if self.starts(p, b"async") {
            let r = self.space_end(p + 5);
            if r > p + 5 {
                let r = self.space_end(r);
                if let Some(end) = try_def(self, r) {
                    return Some(end);
                }
            }
        }
        try_def(self, self.space_end(p))
    }

    /// The match `^\s*(case|match)(?=\s*([-"#'(+:\[{\w\d]|$))\b`.
    pub(super) fn case_match(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let q = self.space_end(0);
        let end = self.word_end(q);
        if !matches!(self.text(q, end), b"case" | b"match") {
            return None;
        }
        let r = self.space_end(end);
        let next = self.at(r);
        let ok = r >= self.lim() || br##"-"#'(+:[{"##.contains(&next) || self.word_at(r).is_some();
        if !ok {
            return None;
        }
        self.capture(1, q, end);
        Some(end)
    }
}
