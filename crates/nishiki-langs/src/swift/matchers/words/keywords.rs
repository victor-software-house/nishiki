//! Matchers for Swift control-flow, expression, and special keywords.

use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// The words of `KeywordsAt0`'s regex.
const KEYWORDS_AT0: &[&[u8]] = &[
    b"case",
    b"default",
    b"else",
    b"fallthrough",
    b"guard",
    b"if",
    b"switch",
    b"where",
];

/// The words of `KeywordsAt1`'s regex.
const KEYWORDS_AT1: &[&[u8]] = &[b"break", b"continue", b"fallthrough", b"return", b"yield"];

/// The words of `KeywordsAt2`'s regex.
const KEYWORDS_AT2: &[&[u8]] = &[b"each", b"for", b"in", b"while"];

/// The words of `KeywordsAt21`'s regex.
const KEYWORDS_AT21: &[&[u8]] = &[b"Self", b"self", b"super"];

impl Lexer<'_> {
    /// `(?<!\.)\b(?:if|else|guard|where|switch|case|default|fallthrough)\b`,
    /// for `KeywordsAt0`.
    pub(in crate::swift) fn rx_keywords_at_0(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        self.listed(p, KEYWORDS_AT0)
    }

    /// `(?<!\.)\b(?:continue|break|fallthrough|return|yield)\b`, for
    /// `KeywordsAt1`.
    pub(in crate::swift) fn rx_keywords_at_1(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        self.listed(p, KEYWORDS_AT1)
    }

    /// `(?<!\.)\b(?:while|for|in|each)\b`, for `KeywordsAt2`.
    pub(in crate::swift) fn rx_keywords_at_2(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        self.listed(p, KEYWORDS_AT2)
    }

    /// `` \bany\b(?=\s*`?[_\p{L}]) ``, for `KeywordsAt4`.
    pub(in crate::swift) fn rx_keywords_at_4(&mut self, p: usize) -> Option<usize> {
        let end = self.keyword(p, b"any")?;
        self.ahead_ident(self.space_end(end)).then_some(end)
    }

    /// `(?<!\.)\b(repeat)\b(\s*)`, for `KeywordsAt5`.
    pub(in crate::swift) fn rx_keywords_at_5(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        let end = self.keyword(p, b"repeat")?;
        self.capture(1, p, end);
        let after = self.space_end(end);
        self.capture(2, end, after);
        Some(after)
    }

    /// `(?<!\.)\bdefer\b`, for `KeywordsAt6`.
    pub(in crate::swift) fn rx_keywords_at_6(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        self.keyword(p, b"defer")
    }

    /// `(?<!\.)\b(?:(await\s+try)|(await))\b`, for `KeywordsAt7`.
    pub(in crate::swift) fn rx_keywords_at_7(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') || !self.boundary(p) {
            return None;
        }
        let end = self.lit(p, b"await")?;
        let blank = self.space_end(end);
        if blank > end
            && let Some(word) = self.lit(blank, b"try")
            && self.word_at(word).is_none()
        {
            self.capture(1, p, word);
            return Some(word);
        }
        if self.word_at(end).is_some() {
            return None;
        }
        self.capture(2, p, end);
        Some(end)
    }

    /// `(?<!\.)\b(?:catch|throw|try)\b|\btry[!?]\B`, for `KeywordsAt8`.
    pub(in crate::swift) fn rx_keywords_at_8(&mut self, p: usize) -> Option<usize> {
        if !self.prev_is(p, b'.') {
            const WORDS: &[&[u8]] = &[b"catch", b"throw", b"try"];
            if let Some(end) = self.listed(p, WORDS) {
                return Some(end);
            }
        }
        if !self.boundary(p) {
            return None;
        }
        let end = self.lit(p, b"try")?;
        (matches!(self.at(end), b'!' | b'?') && !self.boundary(end + 1)).then_some(end + 1)
    }

    /// `(?<!\.)\b(?:|re)throws\b`, for `KeywordsAt9`.
    pub(in crate::swift) fn rx_keywords_at_9(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        self.listed(p, &[b"rethrows", b"throws"])
    }

    /// `(?<!\.)\b(do)\b(\s*)`, for `KeywordsAt10`.
    pub(in crate::swift) fn rx_keywords_at_10(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        let end = self.keyword(p, b"do")?;
        self.capture(1, p, end);
        let after = self.space_end(end);
        self.capture(2, end, after);
        Some(after)
    }

    /// `(?<=\.)(?:(dynamicType|self)|(Protocol|Type))\b`, for `KeywordsAt20`.
    pub(in crate::swift) fn rx_keywords_at_20(&mut self, p: usize) -> Option<usize> {
        if !self.prev_is(p, b'.') {
            return None;
        }
        let end = self.word_end(p);
        match self.text(p, end) {
            b"dynamicType" | b"self" => self.capture(1, p, end),
            b"Protocol" | b"Type" => self.capture(2, p, end),
            _ => return None,
        }
        Some(end)
    }

    /// `(?<!\.)\b(?:super|self|Self)\b`, for `KeywordsAt21`.
    pub(in crate::swift) fn rx_keywords_at_21(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        self.listed(p, KEYWORDS_AT21)
    }

    /// `(?:\B#(?:file|filePath|fileID|line|column|function|dsohandle|isolation)|\b__(?:FILE|LINE|COLUMN|FUNCTION|DSO_HANDLE)__)\b`,
    /// for `KeywordsAt22`.
    pub(in crate::swift) fn rx_keywords_at_22(&mut self, p: usize) -> Option<usize> {
        const HASHED: &[&[u8]] = &[
            b"column",
            b"dsohandle",
            b"file",
            b"fileID",
            b"filePath",
            b"function",
            b"isolation",
            b"line",
        ];
        const DUNDER: &[&[u8]] = &[
            b"__COLUMN__",
            b"__DSO_HANDLE__",
            b"__FILE__",
            b"__FUNCTION__",
            b"__LINE__",
        ];
        if self.at(p) == b'#' {
            if self.boundary(p) {
                return None;
            }
            let end = self.word_end(p + 1);
            return HASHED
                .binary_search(&self.text(p + 1, end))
                .is_ok()
                .then_some(end);
        }
        self.listed(p, DUNDER)
    }

    /// `(?<!\.)\bimport\b`, for `KeywordsAt23`.
    pub(in crate::swift) fn rx_keywords_at_23(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        self.keyword(p, b"import")
    }

    /// `` (?<!\.)\bconsume(?=\s+`?[_\p{L}]) ``, for `KeywordsAt24`.
    pub(in crate::swift) fn rx_keywords_at_24(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') || !self.boundary(p) {
            return None;
        }
        let end = self.lit(p, b"consume")?;
        (self.space_end(end) > end && self.ahead_ident(self.space_end(end))).then_some(end)
    }

    /// `` (?<!\.)\bcopy(?=\s+`?[_\p{L}]) ``, for `KeywordsAt25`.
    pub(in crate::swift) fn rx_keywords_at_25(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') || !self.boundary(p) {
            return None;
        }
        let end = self.lit(p, b"copy")?;
        (self.space_end(end) > end && self.ahead_ident(self.space_end(end))).then_some(end)
    }
}
