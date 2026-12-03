//! Matchers for Swift enum declarations, cases, and associated values.

use super::Tail;
use crate::rules::Chars;
use crate::swift::engine::Lexer;

impl Lexer<'_> {
    /// `(?!\G)(?!/[*/])(?=[^,\s])`: something other than a comma or a blank
    /// follows.
    /// The line feed is a blank.
    fn case_continues(&self, p: usize) -> bool {
        !self.at_g(p)
            && !self.comment_at(p)
            && p < self.lim()
            && self.at(p) != b','
            && self.space_at(p) == 0
    }

    /// `` \b(enum)\s+((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>)) ``, for
    /// `DeclarationsTypeEnumEnum`.
    pub(in crate::swift) fn rx_declarations_type_enum_enum(&mut self, p: usize) -> Option<usize> {
        self.spaced_declaration(p, b"enum", Tail::Bare)
    }

    /// `\b(case)\b\s*`, for `DeclarationsTypeEnumEnumCaseClause`.
    pub(in crate::swift) fn rx_declarations_type_enum_enum_case_clause(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.keyword(p, b"case")?;
        self.capture(1, p, end);
        Some(self.space_end(end))
    }

    /// `(?=[;}])|(?!\G)(?!/[*/])(?=[^,\s])`, for
    /// `DeclarationsTypeEnumEnumCaseClauseEnd`.
    pub(in crate::swift) fn rx_declarations_type_enum_enum_case_clause_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at_in(p, b";}") || self.case_continues(p)).then_some(p)
    }

    /// `(?<=\))|(?![(=])`, for `DeclarationsTypeEnumEnumCaseEnd`.
    pub(in crate::swift) fn rx_declarations_type_enum_enum_case_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.prev_is(p, b')') || !self.at_in(p, b"(=")).then_some(p)
    }

    /// `\G\(`, for `DeclarationsTypeEnumAssociatedValues`.
    pub(in crate::swift) fn rx_declarations_type_enum_associated_values(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if !self.at_g(p) {
            return None;
        }
        let end = self.lit(p, b"(")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// ``
    /// (?:(_)|((?<q1>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*\k<q1>))\s+(((?<q2>`?)[_\
    /// p{L}][_\p{L}\p{N}\p{M}]*\k<q2>))\s*(:)
    /// ``, for `DeclarationsTypeEnumAssociatedValuesAt1`.
    ///
    /// A lone `_` is the first branch.
    /// When it fails, the second branch reads the same text and fails too.
    /// The identifier therefore decides which group contains the label.
    pub(in crate::swift) fn rx_declarations_type_enum_associated_values_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let label = self.ident_at(p)?;
        let name = self.space_end(label.end);
        if name == label.end {
            return None;
        }
        let local = self.ident_at(name)?;
        let colon = self.space_end(local.end);
        if colon >= self.lim() || self.at(colon) != b':' {
            return None;
        }
        let underscore = label.end == p + 1 && self.at(p) == b'_';
        self.capture(if underscore { 1 } else { 2 }, p, label.end);
        self.capture(5, name, local.end);
        self.capture(7, colon, colon + 1);
        Some(colon + 1)
    }

    /// `(?=[]),])`, for `DeclarationsTypeEnumAssociatedValuesAt1End`,
    /// `DeclarationsTypeEnumAssociatedValuesAt2End`,
    /// `DeclarationsTypeEnumAssociatedValuesAt3End`,
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesExpressionElementListAt1End`,
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesExpressionElementListAt2End`.
    pub(in crate::swift) fn rx_declarations_type_enum_associated_values_at_1_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.at_in(p, b"]),").then_some(p)
    }

    /// `` (((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*\k<q>))\s*(:) ``, for
    /// `DeclarationsTypeEnumAssociatedValuesAt2`.
    pub(in crate::swift) fn rx_declarations_type_enum_associated_values_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let id = self.ident_at(p)?;
        let colon = self.space_end(id.end);
        if colon >= self.lim() || self.at(colon) != b':' {
            return None;
        }
        self.capture_ident(p, id, &[1, 2], None);
        self.capture(4, colon, colon + 1);
        Some(colon + 1)
    }

    /// `(?![]),])(?=\S)`, for `DeclarationsTypeEnumAssociatedValuesAt3`,
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesExpressionElementListAt2`.
    pub(in crate::swift) fn rx_declarations_type_enum_associated_values_at_3(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (p < self.lim() && !self.at_in(p, b"]),") && self.space_at(p) == 0).then_some(p)
    }

    /// `(=)\s*`, for `DeclarationsTypeEnumRawValueAssignment`,
    /// `DeclarationsTypealiasAssignment`.
    pub(in crate::swift) fn rx_declarations_type_enum_raw_value_assignment(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"=")?;
        self.capture(1, p, end);
        Some(self.space_end(end))
    }

    /// `(?!\G)(?!/[*/])(?=[;}[^,\s]])`, for `DeclarationsTypeEnumMoreCasesEnd`.
    ///
    /// The class is `;`, `}` or anything but a comma or a blank.
    /// The third member already contains the first two.
    /// So the class is the case clause's lookahead.
    pub(in crate::swift) fn rx_declarations_type_enum_more_cases_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.case_continues(p).then_some(p)
    }
}
