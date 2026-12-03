//! Matchers for type syntax inside Swift declarations.

use crate::classes::{is_digit, is_letter, is_mark, is_number, is_space};
use crate::rules::Chars;
use crate::swift::engine::Lexer;

impl Lexer<'_> {
    /// `(?<![set])(text)(?![set])`, the operators that must stand alone.
    fn lone_decl_operator(&mut self, p: usize, text: &[u8]) -> Option<usize> {
        let end = self.lit(p, text)?;
        if !(self.not_after_op_ascii(p) && self.not_before_op_ascii(end)) {
            return None;
        }
        self.capture(1, p, end);
        Some(end)
    }

    /// `(?<=\s)` before `p`.
    fn after_space(&self, p: usize) -> bool {
        self.char_before(p).is_some_and(is_space)
    }

    /// `[(\[_\p{L}\d\p{N}\p{M}]` at `i`.
    fn starts_argument(&self, i: usize) -> bool {
        self.char_at(i).is_some_and(|(c, _)| {
            matches!(c, '(' | '[' | '_')
                || is_letter(c)
                || is_digit(c)
                || is_number(c)
                || is_mark(c)
        })
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt3`.
    ///
    /// ```text
    /// \basync\b
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_3(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.keyword(p, b"async")
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt4`.
    ///
    /// ```text
    /// \b(?:|re)throws\b
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_4(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.keyword(p, b"throws")
            .or_else(|| self.keyword(p, b"rethrows"))
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt5`.
    ///
    /// ```text
    /// \bsome\b
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_5(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.keyword(p, b"some")
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt6`.
    ///
    /// ```text
    /// \bany\b
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_6(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.keyword(p, b"any")
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt7`.
    ///
    /// ```text
    /// \b(?:repeat|each)\b
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_7(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.word_in(p, &[b"repeat", b"each"])
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt8`.
    ///
    /// ```text
    /// \b(?:inout|isolated|borrowing|consuming)\b
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_8(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.word_in(p, &[b"inout", b"isolated", b"borrowing", b"consuming"])
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt9`.
    ///
    /// ```text
    /// \bnonisolated(?:\(nonsending\)|\b)
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_9(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let word = self.lit(p, b"nonisolated")?;
        if let Some(end) = self.lit(word, b"(nonsending)") {
            return Some(end);
        }
        self.word_at(word).is_none().then_some(word)
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt10`.
    ///
    /// ```text
    /// \bSelf\b
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_10(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.keyword(p, b"Self")
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt11`.
    ///
    /// ```text
    /// (?<![-!%\&*+./<=>^|~])(->)(?![-!%\&*+./<=>^|~])
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_11(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lone_decl_operator(p, b"->")
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt12`,
    /// `DeclarationsTypeOperatorsAt0`.
    ///
    /// ```text
    /// (?<![-!%\&*+./<=>^|~])(&)(?![-!%\&*+./<=>^|~])
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_12(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lone_decl_operator(p, b"&")
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt13`.
    ///
    /// ```text
    /// [!?]
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_13(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        matches!(self.at(p), b'!' | b'?').then_some(p + 1)
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt14`.
    ///
    /// ```text
    /// \.\.\.
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_14(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.lit(p, b"...")
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt15`.
    ///
    /// ```text
    /// \bprotocol\b
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_15(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.keyword(p, b"protocol")
    }

    /// Pattern ids: `DeclarationsAvailableTypesAt16`.
    ///
    /// ```text
    /// (?<=\.)(?:Protocol|Type)\b
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_at_16(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if !self.prev_is(p, b'.') {
            return None;
        }
        let end = self.lit(p, b"Protocol").or_else(|| self.lit(p, b"Type"))?;
        self.word_at(end).is_none().then_some(end)
    }

    /// Pattern ids: `DeclarationsAvailableTypesTupleTypeEnd`.
    ///
    /// ```text
    /// \)|(?=[]>{}])
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_tuple_type_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = if self.at(p) == b')' {
            p + 1
        } else if matches!(self.at(p), b']' | b'>' | b'{' | b'}') {
            p
        } else {
            return None;
        };
        self.capture(0, p, end);
        Some(end)
    }

    /// Pattern ids: `DeclarationsAvailableTypesCollectionType`.
    ///
    /// ```text
    /// \[
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_collection_type(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at(p) == b'[').then(|| {
            self.capture(0, p, p + 1);
            p + 1
        })
    }

    /// Pattern ids: `DeclarationsAvailableTypesCollectionTypeEnd`.
    ///
    /// ```text
    /// ]|(?=[)>{}])
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_collection_type_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = if self.at(p) == b']' {
            p + 1
        } else if matches!(self.at(p), b')' | b'>' | b'{' | b'}') {
            p
        } else {
            return None;
        };
        self.capture(0, p, end);
        Some(end)
    }

    /// Pattern ids: `DeclarationsAvailableTypesCollectionTypeAt2`,
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesAt18`.
    ///
    /// ```text
    /// \b_\b
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_collection_type_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at(p) == b'_' && self.boundary(p) && self.boundary(p + 1)).then_some(p + 1)
    }

    /// Pattern ids: `DeclarationsAvailableTypesCollectionTypeAt3`,
    /// `KeywordsAt3`.
    ///
    /// ```text
    /// (?<=\s)\bof\b(?=\s+[(\[_\p{L}\d\p{N}\p{M}])
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_collection_type_at_3(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if !self.after_space(p) {
            return None;
        }
        let end = self.keyword(p, b"of")?;
        let next = self.blank_end(end);
        (next > end && self.starts_argument(next)).then_some(end)
    }

    /// Pattern ids: `DeclarationsAvailableTypesCollectionTypeAt4`,
    /// `DeclarationsAvailableTypesCollectionTypeAt4At0`,
    /// `DeclarationsTypeEnumAssociatedValuesAt3At1`, `OperatorsAt2`,
    /// `DeclarationsParameterListAt2At2`.
    ///
    /// ```text
    /// :
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_collection_type_at_4(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at(p) == b':').then(|| {
            self.capture(0, p, p + 1);
            p + 1
        })
    }

    /// Pattern ids: `DeclarationsAvailableTypesCollectionTypeAt4End`.
    ///
    /// ```text
    /// (?=[])>{}])
    /// ```
    pub(in crate::swift) fn rx_declarations_available_types_collection_type_at_4_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        matches!(self.at(p), b']' | b')' | b'>' | b'{' | b'}').then_some(p)
    }
}
