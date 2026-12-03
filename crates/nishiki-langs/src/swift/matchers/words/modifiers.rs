//! Matchers for Swift declaration, accessibility, ownership, and accessor
//! keywords.

use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// The plain words of `KeywordsAt16`'s third alternative.
const KEYWORDS_AT_16: &[&[u8]] = &[
    b"deinit",
    b"didSet",
    b"func",
    b"set",
    b"subscript",
    b"willSet",
];

/// The words of `KeywordsAt12`'s regex.
const KEYWORDS_AT12: &[&[u8]] = &[b"associatedtype", b"operator", b"typealias"];

/// The words of `KeywordsAt14`'s regex.
const KEYWORDS_AT14: &[&[u8]] = &[
    b"borrowing",
    b"consuming",
    b"convenience",
    b"distributed",
    b"dynamic",
    b"final",
    b"indirect",
    b"infix",
    b"inout",
    b"lazy",
    b"mutating",
    b"nonmutating",
    b"optional",
    b"override",
    b"postfix",
    b"prefix",
    b"required",
    b"static",
];

/// The words of `KeywordsAt18`'s regex.
const KEYWORDS_AT18: &[&[u8]] = &[
    b"fileprivate",
    b"internal",
    b"open",
    b"package",
    b"private",
    b"public",
];

impl Lexer<'_> {
    /// `` (?<!\.)\bWORD\b(?=\s*`?[_\p{L}]) ``.
    fn declaration_keyword(&self, p: usize, word: &[u8]) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        let end = self.keyword(p, word)?;
        self.ahead_ident(self.space_end(end)).then_some(end)
    }

    /// `(let|var)\b`.
    fn let_or_var(&self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"let").or_else(|| self.lit(p, b"var"))?;
        self.word_at(end).is_none().then_some(end)
    }

    /// `(?<!\.)\b(?:(async)\s+)?(let|var)\b`, for `KeywordsAt11`.
    pub(in crate::swift) fn rx_keywords_at_11(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') || !self.boundary(p) {
            return None;
        }
        if let Some(word) = self.lit(p, b"async") {
            let start = self.space_end(word);
            if start > word
                && let Some(end) = self.let_or_var(start)
            {
                self.capture(1, p, word);
                self.capture(2, start, end);
                return Some(end);
            }
        }
        let end = self.let_or_var(p)?;
        self.capture(2, p, end);
        Some(end)
    }

    /// `(?<!\.)\b(?:associatedtype|operator|typealias)\b`, for `KeywordsAt12`.
    pub(in crate::swift) fn rx_keywords_at_12(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        self.listed(p, KEYWORDS_AT12)
    }

    /// `` (?<!\.)\b(class)\b(?=\s*`?[_\p{L}]) ``, for `KeywordsAt13Class`.
    pub(in crate::swift) fn rx_keywords_at_13_class(&mut self, p: usize) -> Option<usize> {
        self.declaration_keyword(p, b"class")
    }

    /// `` (?<!\.)\b(enum)\b(?=\s*`?[_\p{L}]) ``, for `KeywordsAt13Enum`.
    pub(in crate::swift) fn rx_keywords_at_13_enum(&mut self, p: usize) -> Option<usize> {
        self.declaration_keyword(p, b"enum")
    }

    /// `` (?<!\.)\b(extension)\b(?=\s*`?[_\p{L}]) ``, for
    /// `KeywordsAt13Extension`.
    pub(in crate::swift) fn rx_keywords_at_13_extension(&mut self, p: usize) -> Option<usize> {
        self.declaration_keyword(p, b"extension")
    }

    /// `` (?<!\.)\b(precedencegroup)\b(?=\s*`?[_\p{L}]) ``, for
    /// `KeywordsAt13Precedencegroup`.
    pub(in crate::swift) fn rx_keywords_at_13_precedencegroup(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.declaration_keyword(p, b"precedencegroup")
    }

    /// `` (?<!\.)\b(protocol)\b(?=\s*`?[_\p{L}]) ``, for
    /// `KeywordsAt13Protocol`.
    pub(in crate::swift) fn rx_keywords_at_13_protocol(&mut self, p: usize) -> Option<usize> {
        self.declaration_keyword(p, b"protocol")
    }

    /// `` (?<!\.)\b(struct)\b(?=\s*`?[_\p{L}]) ``, for `KeywordsAt13Struct`.
    pub(in crate::swift) fn rx_keywords_at_13_struct(&mut self, p: usize) -> Option<usize> {
        self.declaration_keyword(p, b"struct")
    }

    /// `` (?<!\.)\b(actor)\b(?=\s*`?[_\p{L}]) ``, for `KeywordsAt13Actor`.
    pub(in crate::swift) fn rx_keywords_at_13_actor(&mut self, p: usize) -> Option<usize> {
        self.declaration_keyword(p, b"actor")
    }

    /// `(?<!\.)\b(?:
    /// inout|static|final|lazy|mutating|nonmutating|optional|indirect|required|override|dynamic|convenience|infix|prefix|postfix|distributed|borrowing|consuming)\
    /// b`, for `KeywordsAt14`.
    pub(in crate::swift) fn rx_keywords_at_14(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        self.listed(p, KEYWORDS_AT14)
    }

    /// `(?<!\.)\bnonisolated(?:\(nonsending\)|\b)`, for `KeywordsAt15`.
    pub(in crate::swift) fn rx_keywords_at_15(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') || !self.boundary(p) {
            return None;
        }
        let end = self.lit(p, b"nonisolated")?;
        if let Some(group) = self.lit(end, b"(nonsending)") {
            return Some(group);
        }
        self.word_at(end).is_none().then_some(end)
    }

    /// `\binit[!?]|\binit\b|(?<!\.)\b(?:
    /// func|deinit|subscript|didSet|set|willSet|yielding\s+borrow|yielding\
    /// s+mutate)\b`, for `KeywordsAt16`.
    pub(in crate::swift) fn rx_keywords_at_16(&mut self, p: usize) -> Option<usize> {
        if self.boundary(p)
            && let Some(end) = self.lit(p, b"init")
        {
            if matches!(self.at(end), b'!' | b'?') {
                return Some(end + 1);
            }
            if self.word_at(end).is_none() {
                return Some(end);
            }
        }
        if self.prev_is(p, b'.') || !self.boundary(p) {
            return None;
        }
        let end = self.word_end(p);
        let word = self.text(p, end);
        if word == b"yielding" {
            let start = self.space_end(end);
            if start == end {
                return None;
            }
            return [&b"borrow"[..], b"mutate"]
                .into_iter()
                .filter_map(|tail| self.lit(start, tail))
                .find(|&tail_end| self.word_at(tail_end).is_none());
        }
        KEYWORDS_AT_16.binary_search(&word).is_ok().then_some(end)
    }

    /// `\b(get)(?:\s+(throws\s+async)|\s+(async)(?:\s+(throws))?)?\b`, for
    /// `KeywordsAt17`.
    pub(in crate::swift) fn rx_keywords_at_17(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let get = self.lit(p, b"get")?;
        let blank = self.space_end(get);
        if blank > get {
            if let Some(throws) = self.lit(blank, b"throws") {
                let start = self.space_end(throws);
                if start > throws
                    && let Some(end) = self.lit(start, b"async")
                    && self.word_at(end).is_none()
                {
                    self.capture(1, p, get);
                    self.capture(2, blank, end);
                    return Some(end);
                }
            }
            if let Some(word) = self.lit(blank, b"async") {
                let start = self.space_end(word);
                if start > word
                    && let Some(end) = self.lit(start, b"throws")
                    && self.word_at(end).is_none()
                {
                    self.capture(1, p, get);
                    self.capture(3, blank, word);
                    self.capture(4, start, end);
                    return Some(end);
                }
                if self.word_at(word).is_none() {
                    self.capture(1, p, get);
                    self.capture(3, blank, word);
                    return Some(word);
                }
            }
        }
        if self.word_at(get).is_some() {
            return None;
        }
        self.capture(1, p, get);
        Some(get)
    }

    /// `(?<!\.)\b(?:fileprivate|private|internal|public|open|package)\b`, for
    /// `KeywordsAt18`.
    pub(in crate::swift) fn rx_keywords_at_18(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        self.listed(p, KEYWORDS_AT18)
    }

    /// `(?<!\.)\bunowned\((?:|un)safe\)|(?<!\.)\b(?:weak|unowned)\b`, for
    /// `KeywordsAt19`.
    pub(in crate::swift) fn rx_keywords_at_19(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') || !self.boundary(p) {
            return None;
        }
        if let Some(open) = self.lit(p, b"unowned(") {
            let end = self
                .lit(open, b"safe)")
                .or_else(|| self.lit(open, b"unsafe)"));
            if end.is_some() {
                return end;
            }
        }
        self.listed(p, &[b"unowned", b"weak"])
    }
}
