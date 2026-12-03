//! Matchers for Swift attribute syntax.

use super::is_platform;
use crate::rules::Chars;
use crate::swift::engine::Lexer;

impl Lexer<'_> {
    /// `((@)name)(\()`.
    fn attribute_open(&mut self, p: usize, name: &[u8]) -> Option<usize> {
        let e = self.lit(p, name)?;
        if self.at(e) != b'(' {
            return None;
        }
        self.capture(1, p, e);
        self.capture(2, p, p + 1);
        self.capture(3, e, e + 1);
        Some(e + 1)
    }

    /// `((@)available)(\()`, for `AttributesAt0`.
    pub(in crate::swift) fn rx_attributes_at_0(&mut self, p: usize) -> Option<usize> {
        self.attribute_open(p, b"@available")
    }

    /// `\b(swift|(?:iOS|macOS|OSX|watchOS|tvOS|visionOS|UIKitForMac)(?:
    /// ApplicationExtension)?)\b(?:\s+([0-9]+(?:\.[0-9]+)*)\b)?`, for
    /// `AttributesAt0At0`.
    pub(in crate::swift) fn rx_attributes_at_0_at_0(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let e = self.word_end(p);
        let word = self.text(p, e);
        if word != b"swift" && !is_platform(word) {
            return None;
        }
        self.capture(1, p, e);
        let q = self.spaces(e);
        if q > e
            && let Some(v) = self.version_end(q)
        {
            self.capture(2, q, v);
            return Some(v);
        }
        Some(e)
    }

    /// `\b(introduced|deprecated|obsoleted)\s*(:)\s*`, for `AttributesAt0At1`.
    /// The grammar spells the three words with a shared suffix.
    /// This matcher accepts the same words.
    pub(in crate::swift) fn rx_attributes_at_0_at_1(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let word = [b"introduced".as_slice(), b"deprecated", b"obsoleted"]
            .iter()
            .find_map(|w| self.lit(p, w))?;
        let colon = self.spaces(word);
        if self.at(colon) != b':' {
            return None;
        }
        self.capture(1, p, word);
        self.capture(2, colon, colon + 1);
        Some(self.spaces(colon + 1))
    }

    /// `\b(message|renamed)\s*(:)\s*(?=")`, for `AttributesAt0At2`.
    pub(in crate::swift) fn rx_attributes_at_0_at_2(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let word = self
            .lit(p, b"message")
            .or_else(|| self.lit(p, b"renamed"))?;
        let colon = self.spaces(word);
        if self.at(colon) != b':' {
            return None;
        }
        let end = self.spaces(colon + 1);
        if self.at(end) != b'"' {
            return None;
        }
        self.capture(1, p, word);
        self.capture(2, colon, colon + 1);
        Some(end)
    }

    /// `(?:(\*)|\b(deprecated|unavailable|noasync)\b)\s*(.*?)(?=[),])`, for
    /// `AttributesAt0At3`.
    pub(in crate::swift) fn rx_attributes_at_0_at_3(&mut self, p: usize) -> Option<usize> {
        let after = if self.at(p) == b'*' {
            p + 1
        } else {
            self.word_in(p, &[b"deprecated", b"unavailable", b"noasync"])?
        };
        let e = self.spaces(after);
        let q = self.close_from(e)?;
        if self.at(p) == b'*' {
            self.capture(1, p, p + 1);
        } else {
            self.capture(2, p, after);
        }
        self.capture(3, e, q);
        Some(q)
    }

    /// `((@)objc)(\()`, for `AttributesAt1`.
    pub(in crate::swift) fn rx_attributes_at_1(&mut self, p: usize) -> Option<usize> {
        self.attribute_open(p, b"@objc")
    }

    /// `\w*(?::(?:\w*:)*(\w*))?`, for `AttributesAt1At0`.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "every matcher answers with an optional end, and this pattern always matches"
    )]
    pub(in crate::swift) fn rx_attributes_at_1_at_0(&mut self, p: usize) -> Option<usize> {
        let mut end = self.word_run(p);
        if self.at(end) == b':' {
            let mut start = end + 1;
            let mut word = self.word_run(start);
            while self.at(word) == b':' {
                start = word + 1;
                word = self.word_run(start);
            }
            self.capture(1, start, word);
            end = word;
        }
        Some(end)
    }

    /// ``(@)(?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>)``, for `AttributesAt2`.
    pub(in crate::swift) fn rx_attributes_at_2(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'@' {
            return None;
        }
        let id = self.ident_at(p + 1)?;
        self.capture(0, p, id.end);
        self.capture(1, p, p + 1);
        self.capture_expr_quotes(p + 1, id, 2, 3);
        Some(id.end)
    }

    /// `(?!\G\()`, for `AttributesAt2End`.
    pub(in crate::swift) fn rx_attributes_at_2_end(&mut self, p: usize) -> Option<usize> {
        (!(self.g && p == self.pos && self.at(p) == b'(')).then_some(p)
    }

    /// `\(`, for `AttributesAt2At0`, `DeclarationsAvailableTypesTupleType`,
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesParenthesizedExpression`,
    /// `LiteralsStringRawStringGutsAt2At1`, `LiteralsStringStringGutsAt2At1`.
    pub(in crate::swift) fn rx_attributes_at_2_at_0(&mut self, p: usize) -> Option<usize> {
        if self.at(p) == b'(' {
            self.capture(0, p, p + 1);
            Some(p + 1)
        } else {
            None
        }
    }
}
