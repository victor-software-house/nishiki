//! Matchers for Swift call, subscript, closure, availability, and member
//! expressions.

use super::super::names::Ident;
use super::is_platform;
use crate::classes::{is_letter, is_mark, is_number};
use crate::rules::Chars;
use crate::swift::engine::Lexer;

impl Lexer<'_> {
    /// The end of the `[^),\s]*` from `i`, kept for the run it ends.
    fn plain_end(&self, i: usize) -> usize {
        let memo = &self.x.expressions.plain;
        if let Some((from, end)) = memo.get()
            && from <= i
            && i < end
        {
            return end;
        }
        let mut end = i;
        while end < self.lim() && !matches!(self.at(end), b')' | b',') && self.space_at(end) == 0 {
            end = self.char_end(end);
        }
        self.spend(end - i);
        if end > i {
            memo.set(Some((i, end)));
        }
        end
    }

    /// An identifier after an optional `#`: the name and where its own text
    /// starts.
    fn hashed_ident(&self, i: usize) -> Option<(Ident, usize)> {
        let start = i + usize::from(self.at(i) == b'#');
        self.ident_at(start).map(|id| (id, start))
    }

    /// `\$[0-9]+`, for
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesClosureParameter`.
    pub(in crate::swift) fn rx_expressions_without_trailing_closures_or_member_references_closure_parameter(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b'$' {
            return None;
        }
        let end = self.skip(p + 1, |b| b.is_ascii_digit());
        (end > p + 1).then_some(end)
    }

    /// ``((?<q1>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q1>))\(((((?<q2>`?)[_\
    /// p{L}][_\ p{L}\p{N}\p{M}]*(\k<q2>)):)+)\)``, for
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesCompoundName`.
    pub(in crate::swift) fn rx_expressions_without_trailing_closures_or_member_references_compound_name(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let id = self.ident_at(p)?;
        let open = id.end;
        if self.at(open) != b'(' {
            return None;
        }
        let mut i = open + 1;
        let mut count = 0;
        while let Some(part) = self.ident_at(i)
            && self.at(part.end) == b':'
        {
            count += 1;
            i = part.end + 1;
        }
        if count == 0 || self.at(i) != b')' {
            return None;
        }
        self.capture(1, p, id.end);
        self.capture_expr_quotes(p, id, 2, 3);
        self.capture(4, open + 1, i);
        Some(i + 1)
    }

    /// `\B(#(?:un)?available)(\()`, for
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesAvailabilityCondition`.
    pub(in crate::swift) fn rx_expressions_without_trailing_closures_or_member_references_availability_condition(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.boundary(p) {
            return None;
        }
        let word = self
            .lit(p, b"#unavailable")
            .or_else(|| self.lit(p, b"#available"))?;
        if self.at(word) != b'(' {
            return None;
        }
        self.capture(1, p, word);
        self.capture(2, word, word + 1);
        Some(word + 1)
    }

    /// `\s*\b((?:iOS|macOS|OSX|watchOS|tvOS|visionOS|UIKitForMac)(?:
    /// ApplicationExtension)?)\b\s+([0-9]+(?:\.[0-9]+)*)\b`, for
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesAvailabilityConditionAt0`.
    pub(in crate::swift) fn rx_expressions_without_trailing_closures_or_member_references_availability_condition_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let start = self.spaces(p);
        if !self.boundary(start) {
            return None;
        }
        let e = self.word_end(start);
        if !is_platform(self.text(start, e)) {
            return None;
        }
        let q = self.spaces(e);
        if q == e {
            return None;
        }
        let v = self.version_end(q)?;
        self.capture(1, start, e);
        self.capture(2, q, v);
        Some(v)
    }

    /// `(\*)\s*(.*?)(?=[),])`, for
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesAvailabilityConditionAt1`.
    pub(in crate::swift) fn rx_expressions_without_trailing_closures_or_member_references_availability_condition_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b'*' {
            return None;
        }
        let e = self.spaces(p + 1);
        let q = self.close_from(e)?;
        self.capture(1, p, p + 1);
        self.capture(2, e, q);
        Some(q)
    }

    /// `[^),\s]+`, for
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesAvailabilityConditionAt2`.
    pub(in crate::swift) fn rx_expressions_without_trailing_closures_or_member_references_availability_condition_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.plain_end(p);
        (end > p).then_some(end)
    }

    /// ``(#?(?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))\s*(\()``, for
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesFunctionOrMacroCallExpressionAt0`.
    pub(in crate::swift) fn rx_expressions_without_trailing_closures_or_member_references_function_or_macro_call_expression_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let (id, s) = self.hashed_ident(p)?;
        let open = self.spaces(id.end);
        if self.at(open) != b'(' {
            return None;
        }
        self.capture(1, p, id.end);
        self.capture_expr_quotes(s, id, 2, 3);
        self.capture(4, open, open + 1);
        Some(open + 1)
    }

    /// ``((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))\s*(:)``, for
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesExpressionElementListAt1`.
    pub(in crate::swift) fn rx_expressions_without_trailing_closures_or_member_references_expression_element_list_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let id = self.ident_at(p)?;
        let colon = self.spaces(id.end);
        if self.at(colon) != b':' {
            return None;
        }
        self.capture(1, p, id.end);
        self.capture_expr_quotes(p, id, 2, 3);
        self.capture(4, colon, colon + 1);
        Some(colon + 1)
    }

    /// ``(?<=[])>_`}\p{L}\p{N}\p{M}])\s*(\()``, for
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesFunctionOrMacroCallExpressionAt1`.
    pub(in crate::swift) fn rx_expressions_without_trailing_closures_or_member_references_function_or_macro_call_expression_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let c = self.char_before(p)?;
        if !(matches!(c, ']' | ')' | '>' | '_' | '`' | '}')
            || is_letter(c)
            || is_number(c)
            || is_mark(c))
        {
            return None;
        }
        let open = self.spaces(p);
        if self.at(open) != b'(' {
            return None;
        }
        self.capture(1, open, open + 1);
        Some(open + 1)
    }

    /// ``(#(?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))``, for
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesMacroExpansion`.
    pub(in crate::swift) fn rx_expressions_without_trailing_closures_or_member_references_macro_expansion(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b'#' {
            return None;
        }
        self.ident_at(p + 1).map(|id| id.end)
    }

    /// ``(?<=[_`\p{L}\p{N}\p{M}])\s*(\[)``, for
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesSubscriptExpression`.
    pub(in crate::swift) fn rx_expressions_without_trailing_closures_or_member_references_subscript_expression(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let c = self.char_before(p)?;
        if !(matches!(c, '_' | '`') || is_letter(c) || is_number(c) || is_mark(c)) {
            return None;
        }
        let open = self.spaces(p);
        if self.at(open) != b'[' {
            return None;
        }
        self.capture(1, open, open + 1);
        Some(open + 1)
    }

    /// `(\))\s*((?:\b(?:async|throws|rethrows)\s)*)`, for
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesParenthesizedExpressionEnd`.
    pub(in crate::swift) fn rx_expressions_without_trailing_closures_or_member_references_parenthesized_expression_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b')' {
            return None;
        }
        let mut end = self.spaces(p + 1);
        let from = end;
        while self.boundary(end) {
            let Some(word) = [b"async".as_slice(), b"throws", b"rethrows"]
                .iter()
                .find_map(|w| self.lit(end, w))
            else {
                break;
            };
            let width = self.space_at(word);
            if width == 0 {
                break;
            }
            end = word + width;
        }
        self.capture(1, p, p + 1);
        self.capture(2, from, end);
        Some(end)
    }

    /// ``(#?(?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))(?=\s*\{)``, for
    /// `ExpressionsTrailingClosureAt0`.
    pub(in crate::swift) fn rx_expressions_trailing_closure_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let (id, s) = self.hashed_ident(p)?;
        let brace = self.spaces(id.end);
        if self.at(brace) != b'{' {
            return None;
        }
        self.capture(1, p, id.end);
        self.capture_expr_quotes(s, id, 2, 3);
        Some(id.end)
    }

    /// ``((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))\s*(:)(?=\s*\{)``, for
    /// `ExpressionsTrailingClosureAt1`.
    pub(in crate::swift) fn rx_expressions_trailing_closure_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let id = self.ident_at(p)?;
        let colon = self.spaces(id.end);
        if self.at(colon) != b':' {
            return None;
        }
        let brace = self.spaces(colon + 1);
        if self.at(brace) != b'{' {
            return None;
        }
        self.capture(1, p, id.end);
        self.capture_expr_quotes(p, id, 2, 3);
        self.capture(4, colon, colon + 1);
        Some(colon + 1)
    }

    /// ``(?<=\.)((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))``, for
    /// `MemberReferenceAt0`.
    pub(in crate::swift) fn rx_member_reference_at_0(&mut self, p: usize) -> Option<usize> {
        if !self.prev_is(p, b'.') {
            return None;
        }
        let id = self.ident_at(p)?;
        self.capture(1, p, id.end);
        self.capture_expr_quotes(p, id, 2, 3);
        Some(id.end)
    }
}
