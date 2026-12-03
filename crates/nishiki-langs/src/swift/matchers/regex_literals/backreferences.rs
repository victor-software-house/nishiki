//! Matchers for Swift regex backreferences and subpattern calls.

use super::Spans;
use crate::rules::Chars;
use crate::swift::engine::Lexer;

impl Lexer<'_> {
    /// `(\\g\{)(?:((?!\d)\w+)(?:([-+])(\d+))?|([-+]?\d+)(?:([-+])(\d+))?)(})`,
    /// for `LiteralsRegularExpressionLiteralBackreferenceOrSubpatternAt0`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_backreference_or_subpattern_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if !self.starts(p, b"\\g{") {
            return None;
        }
        self.reference(p, b'}')
    }

    /// `(\\g)([-+]?\d+)(?:([-+])(\d+))?`, for
    /// `LiteralsRegularExpressionLiteralBackreferenceOrSubpatternAt1`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_backreference_or_subpattern_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let a = self.lit(p, b"\\g")?;
        let number = self.number_end(a)?;
        let mut spans = Spans::default();
        spans.push(1, p, a);
        spans.push(2, a, number);
        let end = self.offset(number, 3, &mut spans);
        self.record(&spans);
        Some(end)
    }

    /// `(\\[gk]<)(?:((?!\d)\w+)(?:([-+])(\d+))?|([-+]?\d+)(?:([-+])(\d+))?
    /// )(>)`, for
    /// `LiteralsRegularExpressionLiteralBackreferenceOrSubpatternAt2`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_backreference_or_subpattern_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b'\\' || !matches!(self.at(p + 1), b'g' | b'k') || self.at(p + 2) != b'<' {
            return None;
        }
        self.reference(p, b'>')
    }

    /// `(\\[gk]')(?:((?!\d)\w+)(?:([-+])(\d+))?|([-+]?\d+)(?:([-+])(\d+))?)('
    /// )`, for `LiteralsRegularExpressionLiteralBackreferenceOrSubpatternAt3`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_backreference_or_subpattern_at_3(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b'\\' || !matches!(self.at(p + 1), b'g' | b'k') || self.at(p + 2) != b'\''
        {
            return None;
        }
        self.reference(p, b'\'')
    }

    /// `(\\k\{)((?!\d)\w+)(?:([-+])(\d+))?(})`, for
    /// `LiteralsRegularExpressionLiteralBackreferenceOrSubpatternAt4`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_backreference_or_subpattern_at_4(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let open = self.lit(p, b"\\k{")?;
        self.named_reference(p, open, b'}')
    }

    /// `\\[1-9][0-9]+`, for
    /// `LiteralsRegularExpressionLiteralBackreferenceOrSubpatternAt5`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_backreference_or_subpattern_at_5(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b'\\' || !matches!(self.at(p + 1), b'1'..=b'9') {
            return None;
        }
        let end = self.skip(p + 2, |b| b.is_ascii_digit());
        (end > p + 2).then_some(end)
    }

    /// `(\(\?(?:P[=>]|&))((?!\d)\w+)(?:([-+])(\d+))?(\))`, for
    /// `LiteralsRegularExpressionLiteralBackreferenceOrSubpatternAt6`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_backreference_or_subpattern_at_6(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let q = self.lit(p, b"(?")?;
        let open = match self.at(q) {
            b'P' if matches!(self.at(q + 1), b'=' | b'>') => q + 2,
            b'&' => q + 1,
            _ => return None,
        };
        self.named_reference(p, open, b')')
    }

    /// `\(\?R\)`, for
    /// `LiteralsRegularExpressionLiteralBackreferenceOrSubpatternAt7`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_backreference_or_subpattern_at_7(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lit(p, b"(?R)")
    }

    /// `(\(\?)([-+]?\d+)(?:([-+])(\d+))?(\))`, for
    /// `LiteralsRegularExpressionLiteralBackreferenceOrSubpatternAt8`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_backreference_or_subpattern_at_8(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let a = self.lit(p, b"(?")?;
        let number = self.number_end(a)?;
        let mut spans = Spans::default();
        spans.push(1, p, a);
        spans.push(2, a, number);
        let end = self.offset(number, 3, &mut spans);
        if self.at(end) != b')' {
            return None;
        }
        spans.push(5, end, end + 1);
        self.record(&spans);
        Some(end + 1)
    }

    /// `(open)(?:(name)(?:([-+])(\d+))?|([-+]?\d+)(?:([-+])(\d+))?)(close)`
    /// with an opener of three characters.
    fn reference(&mut self, p: usize, close: u8) -> Option<usize> {
        let a = p + 3;
        let mut spans = Spans::default();
        spans.push(1, p, a);
        let end = if let Some(name) = self.name_end(a) {
            spans.push(2, a, name);
            self.offset(name, 3, &mut spans)
        } else {
            let number = self.number_end(a)?;
            spans.push(5, a, number);
            self.offset(number, 6, &mut spans)
        };
        if self.at(end) != close {
            return None;
        }
        spans.push(8, end, end + 1);
        self.record(&spans);
        Some(end + 1)
    }

    /// `(open)((?!\d)\w+)(?:([-+])(\d+))?(close)`, with the opener up to
    /// `open`.
    fn named_reference(&mut self, p: usize, open: usize, close: u8) -> Option<usize> {
        let name = self.name_end(open)?;
        let mut spans = Spans::default();
        spans.push(1, p, open);
        spans.push(2, open, name);
        let end = self.offset(name, 3, &mut spans);
        if self.at(end) != close {
            return None;
        }
        spans.push(5, end, end + 1);
        self.record(&spans);
        Some(end + 1)
    }
}
