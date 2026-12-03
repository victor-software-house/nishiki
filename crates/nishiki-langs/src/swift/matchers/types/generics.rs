//! Matchers for Swift generic clauses, inheritance clauses, and type
//! identifiers.

use crate::classes::{is_digit, is_letter};
use crate::rules::Chars;
use crate::swift::engine::Lexer;

impl Lexer<'_> {
    /// `<`, for `DeclarationsGenericParameterClause`,
    /// `DeclarationsGenericArgumentClause`.
    pub(in crate::swift) fn rx_declarations_generic_parameter_clause(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"<")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `` >|(?=[^\&,:<=>`\w\d\s]) ``, for
    /// `DeclarationsGenericParameterClauseEnd`.
    ///
    /// The line feed is a `\s`.
    /// The second branch therefore never matches at the end of the line.
    pub(in crate::swift) fn rx_declarations_generic_parameter_clause_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if let Some(end) = self.lit(p, b">") {
            self.capture(0, p, end);
            return Some(end);
        }
        if p >= self.lim() || self.at_in(p, b"&,:<=>`") {
            return None;
        }
        let (c, _) = self.char_at(p)?;
        if self.word_at(p).is_some() || is_digit(c) || self.space_at(p) > 0 {
            return None;
        }
        self.capture(0, p, p);
        Some(p)
    }

    /// `\b(where)\b\s*`, for `DeclarationsGenericWhereClause`.
    pub(in crate::swift) fn rx_declarations_generic_where_clause(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.keyword(p, b"where")?;
        self.capture(1, p, end);
        Some(self.space_end(end))
    }

    /// `(?!\G)$|(?=[\n;>{}]|//|/\*)`, for `DeclarationsGenericWhereClauseEnd`.
    pub(in crate::swift) fn rx_declarations_generic_where_clause_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let stop =
            (!self.at_g(p) && self.at_eol(p)) || self.at_in(p, b";>{}\n") || self.comment_at(p);
        stop.then_some(p)
    }

    /// `\G|,\s*`, for `DeclarationsGenericWhereClauseRequirementList`.
    pub(in crate::swift) fn rx_declarations_generic_where_clause_requirement_list(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at_g(p) {
            return Some(p);
        }
        let comma = self.lit(p, b",")?;
        Some(self.space_end(comma))
    }

    /// `(?=[\n,;>{}]|//|/\*)`, for
    /// `DeclarationsGenericWhereClauseRequirementListEnd`.
    pub(in crate::swift) fn rx_declarations_generic_where_clause_requirement_list_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at_in(p, b",;>{}\n") || self.comment_at(p)).then_some(p)
    }

    /// `>|(?=[]){}])`, for `DeclarationsGenericArgumentClauseEnd`.
    pub(in crate::swift) fn rx_declarations_generic_argument_clause_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if let Some(end) = self.lit(p, b">") {
            self.capture(0, p, end);
            return Some(end);
        }
        if self.at_in(p, b"]){}") {
            self.capture(0, p, p);
            return Some(p);
        }
        None
    }

    /// `(:)(?=\s*\{)|(:)\s*`, for `DeclarationsInheritanceClause`.
    pub(in crate::swift) fn rx_declarations_inheritance_clause(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let colon = self.lit(p, b":")?;
        let blanks = self.space_end(colon);
        if self.at_in(blanks, b"{") && blanks < self.lim() {
            self.capture(1, p, colon);
            return Some(colon);
        }
        self.capture(2, p, colon);
        Some(blanks)
    }

    /// `(?!\G)$|(?=[={}]|(?!\G)\bwhere\b)`, for
    /// `DeclarationsInheritanceClauseEnd`,
    /// `DeclarationsInheritanceClauseAt1End`.
    pub(in crate::swift) fn rx_declarations_inheritance_clause_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        ((!self.at_g(p) && self.at_eol(p)) || self.clause_stop(p)).then_some(p)
    }

    /// `\bclass\b`, for `DeclarationsInheritanceClauseAt0`.
    pub(in crate::swift) fn rx_declarations_inheritance_clause_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.keyword(p, b"class")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `(?=[={}]|(?!\G)\bwhere\b)`, for `DeclarationsInheritanceClauseAt0End`.
    pub(in crate::swift) fn rx_declarations_inheritance_clause_at_0_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.clause_stop(p).then_some(p)
    }

    /// `,\s*`, for `DeclarationsInheritanceClauseMoreTypes`,
    /// `DeclarationsTypeEnumMoreCases`.
    pub(in crate::swift) fn rx_declarations_inheritance_clause_more_types(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let comma = self.lit(p, b",")?;
        Some(self.space_end(comma))
    }

    /// `(?!\G)(?!/[*/])|(?=[,={}]|(?!\G)\bwhere\b)`, for
    /// `DeclarationsInheritanceClauseMoreTypesEnd`.
    pub(in crate::swift) fn rx_declarations_inheritance_clause_more_types_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        ((!self.at_g(p) && !self.comment_at(p)) || self.at_in(p, b",") || self.clause_stop(p))
            .then_some(p)
    }

    /// `` (?=[_`\p{L}]) ``, for `DeclarationsInheritanceClauseInheritedType`.
    pub(in crate::swift) fn rx_declarations_inheritance_clause_inherited_type(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if p >= self.lim() {
            return None;
        }
        let (c, _) = self.char_at(p)?;
        (c == '_' || c == '`' || is_letter(c)).then_some(p)
    }

    /// `` ((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))\s* ``, for
    /// `DeclarationsTypeIdentifier`, `DeclarationsTypeEnumEnumCase`.
    pub(in crate::swift) fn rx_declarations_type_identifier(&mut self, p: usize) -> Option<usize> {
        let id = self.ident_at(p)?;
        self.capture_ident(p, id, &[1], Some((2, 3)));
        Some(self.space_end(id.end))
    }

    /// `(?!<)`, for `DeclarationsTypeIdentifierEnd`.
    pub(in crate::swift) fn rx_declarations_type_identifier_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (!self.at_in(p, b"<")).then_some(p)
    }

    /// `(?=<)`, for `DeclarationsTypeIdentifierAt0`.
    pub(in crate::swift) fn rx_declarations_type_identifier_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.at_in(p, b"<").then_some(p)
    }

    /// `(?<![-!%\&*+./<=>^|~])(~)(?![-!%\&*+./<=>^|~])`, for
    /// `DeclarationsTypeOperatorsAt1`.
    pub(in crate::swift) fn rx_declarations_type_operators_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lone_operator(p, b"~")
    }

    /// `\G`, for `DeclarationsInheritanceClauseAt1`,
    /// `DeclarationsGenericParameterClauseAt6At0`.
    pub(in crate::swift) fn rx_declarations_inheritance_clause_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.at_g(p).then_some(p)
    }

    /// `(?<![-!%\&*+./<=>^|~])(==)(?![-!%\&*+./<=>^|~])`, for
    /// `DeclarationsGenericWhereClauseRequirementListAt3`.
    pub(in crate::swift) fn rx_declarations_generic_where_clause_requirement_list_at_3(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lone_operator(p, b"==")
    }

    /// `(?=\s*[\n,;>{}]|//|/\*)`, for
    /// `DeclarationsGenericWhereClauseRequirementListAt3End`,
    /// `DeclarationsGenericWhereClauseRequirementListAt4End`,
    /// `DeclarationsGenericWhereClauseRequirementListAt4At0End`.
    pub(in crate::swift) fn rx_declarations_generic_where_clause_requirement_list_at_3_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.blanks_then(p, b",;>{}") || self.comment_at(p)).then_some(p)
    }

    /// `(?<![-!%\&*+./<=>^|~])(:)(?![-!%\&*+./<=>^|~])`, for
    /// `DeclarationsGenericWhereClauseRequirementListAt4`.
    pub(in crate::swift) fn rx_declarations_generic_where_clause_requirement_list_at_4(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lone_operator(p, b":")
    }

    /// `\G\s*`, for `DeclarationsGenericWhereClauseRequirementListAt4At0`.
    pub(in crate::swift) fn rx_declarations_generic_where_clause_requirement_list_at_4_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.at_g(p).then(|| self.space_end(p))
    }

    /// `\blet\b`, for `DeclarationsGenericParameterClauseAt2`.
    pub(in crate::swift) fn rx_declarations_generic_parameter_clause_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.keyword(p, b"let")
    }

    /// `\beach\b`, for `DeclarationsGenericParameterClauseAt3`.
    pub(in crate::swift) fn rx_declarations_generic_parameter_clause_at_3(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.keyword(p, b"each")
    }

    /// `\b((?!\d)\w[\w\d]*)\b`, for `DeclarationsGenericParameterClauseAt4`.
    ///
    /// Giving characters back would end the run inside a word, where `\b`
    /// fails.
    /// The whole run is therefore the answer.
    pub(in crate::swift) fn rx_declarations_generic_parameter_clause_at_4(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let (c, _) = self.char_at(p)?;
        if is_digit(c) || self.word_at(p).is_none() {
            return None;
        }
        let end = self.word_end(p);
        self.capture(1, p, end);
        Some(end)
    }

    /// `,`, for `DeclarationsGenericParameterClauseAt5`, `Nested1At2`.
    pub(in crate::swift) fn rx_declarations_generic_parameter_clause_at_5(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lit(p, b",")
    }

    /// `(:)\s*`, for `DeclarationsGenericParameterClauseAt6`.
    pub(in crate::swift) fn rx_declarations_generic_parameter_clause_at_6(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b":")?;
        self.capture(1, p, end);
        Some(self.space_end(end))
    }

    /// `(?=[,>]|(?!\G)\bwhere\b)`, for
    /// `DeclarationsGenericParameterClauseAt6End`,
    /// `DeclarationsGenericParameterClauseAt6At0End`.
    pub(in crate::swift) fn rx_declarations_generic_parameter_clause_at_6_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at_in(p, b",>") || self.where_ahead(p)).then_some(p)
    }
}
