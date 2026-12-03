//! Matchers for Swift regex escapes, properties, quantifiers, and character
//! classes.

use crate::rules::Chars;
use crate::swift::engine::Lexer;

impl Lexer<'_> {
    /// `\(\?#`, for `LiteralsRegularExpressionLiteralRegexGutsAt1`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_regex_guts_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"(?#")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `<\{`, for `LiteralsRegularExpressionLiteralRegexGutsAt2`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_regex_guts_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"<{")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `}>`, for `LiteralsRegularExpressionLiteralRegexGutsAt2End`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_regex_guts_at_2_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"}>")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `\\(?:u\{\s*(?:\h+\s*)+}|u\h{4}|x\{\h+}|x\h{0,2}|U\h{8}|o\
    /// {[0-7]+}|0[0-7]{0,3}|N\{(?:U\+\h{1,8}|[-\s\w]+)})`, for
    /// `LiteralsRegularExpressionLiteralUnicodeScalars`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_unicode_scalars(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b'\\' {
            return None;
        }
        let q = p + 2;
        match self.at(p + 1) {
            b'u' => self.unicode_braced(q).or_else(|| self.exact_hex(q, 4)),
            b'x' => self
                .braced(q, |b| b.is_ascii_hexdigit())
                .or_else(|| Some(q + self.hex_count(q, 2))),
            b'U' => self.exact_hex(q, 8),
            b'o' => self.braced(q, |b| matches!(b, b'0'..=b'7')),
            b'0' => Some(
                q + (0..3)
                    .take_while(|k| matches!(self.at(q + k), b'0'..=b'7'))
                    .count(),
            ),
            b'N' => self.named_scalar(q),
            _ => None,
        }
    }

    /// `\\[Pp]\{([-\s\w]+(?:=[-\s\w]+)?)}|(\[:)([-\s\w]+(?:=[-\s\w]+)?)(:])`,
    /// for `LiteralsRegularExpressionLiteralCharacterProperties`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_character_properties(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) == b'\\' && matches!(self.at(p + 1), b'P' | b'p') && self.at(p + 2) == b'{' {
            let body = self.property_end(p + 3)?;
            if self.at(body) != b'}' {
                return None;
            }
            self.capture(1, p + 3, body);
            return Some(body + 1);
        }
        let body = self
            .lit(p, b"[:")
            .and_then(|open| self.property_end(open))?;
        let end = self.lit(body, b":]")?;
        self.capture(2, p, p + 2);
        self.capture(3, p + 2, body);
        self.capture(4, body, end);
        Some(end)
    }

    /// `[$^]|\\[ABGYZbyz]|\\K`, for
    /// `LiteralsRegularExpressionLiteralRegexGutsAt5`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_regex_guts_at_5(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        match self.at(p) {
            b'$' | b'^' => Some(p + 1),
            b'\\'
                if matches!(self.at(p + 1), b'A' | b'B' | b'G' | b'Y' | b'Z' | b'K')
                    || matches!(self.at(p + 1), b'b' | b'y' | b'z') =>
            {
                Some(p + 2)
            }
            _ => None,
        }
    }

    /// `\.|\\[CDHNORSVWXdhsvw]`, for
    /// `LiteralsRegularExpressionLiteralRegexGutsAt9`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_regex_guts_at_9(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        match self.at(p) {
            b'.' => Some(p + 1),
            b'\\' if b"CDHNORSVWXdhsvw".contains(&self.at(p + 1)) => Some(p + 2),
            _ => None,
        }
    }

    /// `\\c.`, for `LiteralsRegularExpressionLiteralRegexGutsAt10`.
    ///
    /// `.` takes no line feed.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_regex_guts_at_10(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let a = self.lit(p, b"\\c")?;
        (a < self.lim()).then(|| self.char_end(a))
    }

    /// `\\[^c]`, for `LiteralsRegularExpressionLiteralRegexGutsAt11`.
    ///
    /// `[^c]` takes the line feed.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_regex_guts_at_11(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b'\\' || p + 1 > self.lim() || self.at(p + 1) == b'c' {
            return None;
        }
        Some(if p + 1 == self.lim() {
            p + 2
        } else {
            self.char_end(p + 1)
        })
    }

    /// `\|`, for `LiteralsRegularExpressionLiteralRegexGutsAt12`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_regex_guts_at_12(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lit(p, b"|")
    }

    /// `[*+?]`, for `LiteralsRegularExpressionLiteralRegexGutsAt13`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_regex_guts_at_13(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        matches!(self.at(p), b'*' | b'+' | b'?').then_some(p + 1)
    }

    /// `\{(?:\s*\d+\s*(?:,\s*\d*\s*)?}|\s*,\s*\d+\s*})`, for
    /// `LiteralsRegularExpressionLiteralRegexGutsAt14`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_regex_guts_at_14(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let a = self.lit(p, b"{")?;
        let first = self.space_end(a);
        let closer = if self.at(first) == b',' {
            let digits = self.space_end(first + 1);
            let end = self.digit_end(digits);
            (end > digits).then(|| self.space_end(end))?
        } else {
            let end = self.digit_end(first);
            if end == first {
                return None;
            }
            let after = self.space_end(end);
            if self.at(after) == b',' {
                let digits = self.space_end(after + 1);
                self.space_end(self.digit_end(digits))
            } else {
                after
            }
        };
        (self.at(closer) == b'}').then_some(closer + 1)
    }

    /// `(\[)(\^)?`, for `LiteralsRegularExpressionLiteralCustomCharClassAt0`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_custom_char_class_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let a = self.lit(p, b"[")?;
        self.capture(1, p, a);
        if self.at(a) == b'^' {
            self.capture(2, a, a + 1);
            return Some(a + 1);
        }
        Some(a)
    }

    /// `]`, for `LiteralsRegularExpressionLiteralCustomCharClassAt0End`,
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesSubscriptExpressionEnd`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_custom_char_class_at_0_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"]")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `\\b`, for `LiteralsRegularExpressionLiteralCustomCharClassMembersAt0`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_custom_char_class_members_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lit(p, b"\\b")
    }

    /// `&&`, for `LiteralsRegularExpressionLiteralSetOperatorsAt0`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_set_operators_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lit(p, b"&&")
    }

    /// `--`, for `LiteralsRegularExpressionLiteralSetOperatorsAt1`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_set_operators_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lit(p, b"--")
    }

    /// `~~`, for `LiteralsRegularExpressionLiteralSetOperatorsAt2`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_set_operators_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lit(p, b"~~")
    }

    /// The width of `count` hexadecimal digits at most, from `i`.
    fn hex_count(&self, i: usize, count: usize) -> usize {
        (0..count)
            .take_while(|k| self.at(i + k).is_ascii_hexdigit())
            .count()
    }

    /// The end of exactly `count` hexadecimal digits at `i`.
    fn exact_hex(&self, i: usize, count: usize) -> Option<usize> {
        (self.hex_count(i, count) == count).then_some(i + count)
    }

    /// The end of `\{<class>+}` at `i`.
    fn braced(&self, i: usize, class: impl Fn(u8) -> bool) -> Option<usize> {
        if self.at(i) != b'{' {
            return None;
        }
        let end = self.skip(i + 1, class);
        (end > i + 1 && self.at(end) == b'}').then_some(end + 1)
    }

    /// The end of `\{\s*(?:\h+\s*)+}` at `i`: blanks, then at least one hex
    /// digit among hex digits and blanks, then `}`.
    fn unicode_braced(&self, i: usize) -> Option<usize> {
        if self.at(i) != b'{' {
            return None;
        }
        let mut j = self.space_end(i + 1);
        if !self.at(j).is_ascii_hexdigit() {
            return None;
        }
        loop {
            let width = if self.at(j).is_ascii_hexdigit() {
                1
            } else {
                self.space_at(j)
            };
            if width == 0 {
                break;
            }
            j += width;
        }
        self.spend(j - i);
        (self.at(j) == b'}').then_some(j + 1)
    }

    /// The end of `N\{(?:U\+\h{1,8}|[-\s\w]+)}` after the `N`, at `i`.
    fn named_scalar(&self, i: usize) -> Option<usize> {
        if self.at(i) != b'{' {
            return None;
        }
        if self.at(i + 1) == b'U' && self.at(i + 2) == b'+' {
            let count = self.hex_count(i + 3, 8);
            if count > 0 && self.at(i + 3 + count) == b'}' {
                return Some(i + 4 + count);
            }
        }
        let end = self.property_run(i + 1);
        (end > i + 1 && self.at(end) == b'}').then_some(end + 1)
    }

    /// The end of the run of `[-\s\w]` from `i`.
    fn property_run(&self, mut i: usize) -> usize {
        let from = i;
        loop {
            let width = if self.at(i) == b'-' {
                1
            } else if self.space_at(i) > 0 {
                self.space_at(i)
            } else if let Some(width) = self.word_at(i) {
                width
            } else {
                break;
            };
            i += width;
        }
        self.spend(i - from);
        i
    }

    /// The end of `[-\s\w]+(?:=[-\s\w]+)?` at `i`.
    fn property_end(&self, i: usize) -> Option<usize> {
        let end = self.property_run(i);
        if end == i {
            return None;
        }
        if self.at(end) == b'=' {
            let value = self.property_run(end + 1);
            if value > end + 1 {
                return Some(value);
            }
        }
        Some(end)
    }
}
