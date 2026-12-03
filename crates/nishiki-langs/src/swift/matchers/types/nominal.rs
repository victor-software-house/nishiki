//! Matchers for Swift nominal type declarations, extensions, and typed
//! variables.

use super::{Gap, Tail};
use crate::rules::Chars;
use crate::swift::engine::Lexer;

impl Lexer<'_> {
    /// `` \b(?:(async)\s+)?(let|var)\b\s+(?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\
    /// k<q>)\s*: ``, for `DeclarationsTypedVariableDeclaration`.
    ///
    /// Without the `async` branch the keyword would have to start at `p`,
    /// where `async` stands.
    /// One path therefore decides.
    pub(in crate::swift) fn rx_declarations_typed_variable_declaration(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let mut at = p;
        let mut asynchronous = None;
        if let Some(end) = self.lit(p, b"async") {
            let blanks = self.space_end(end);
            if blanks > end {
                asynchronous = Some((p, end));
                at = blanks;
            }
        }
        let end = self
            .keyword_here(at, b"let")
            .or_else(|| self.keyword_here(at, b"var"))?;
        let blanks = self.space_end(end);
        if blanks == end {
            return None;
        }
        let id = self.ident_at(blanks)?;
        let colon = self.space_end(id.end);
        if !self.at_in(colon, b":") || colon >= self.lim() {
            return None;
        }
        if let Some((a, b)) = asynchronous {
            self.capture(1, a, b);
        }
        self.capture(2, at, end);
        Some(colon + 1)
    }

    /// `(?=$|[={])`, for `DeclarationsTypedVariableDeclarationEnd`.
    pub(in crate::swift) fn rx_declarations_typed_variable_declaration_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at_eol(p) || self.at_in(p, b"={")).then_some(p)
    }

    /// `\b(?:BitwiseShift|Assignment|RangeFormation|Casting|Addition|NilCoalescing|Comparison|LogicalConjunction|LogicalDisjunction|Default|Ternary|Multiplication|FunctionArrow)Precedence\b`,
    /// for `DeclarationsTypesPrecedencegroupAt0`.
    ///
    /// No name is a prefix of another, and `\b` ends the word.
    /// The whole word must therefore be one of the names.
    pub(in crate::swift) fn rx_declarations_types_precedencegroup_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.word_in(
            p,
            &[
                b"BitwiseShiftPrecedence",
                b"AssignmentPrecedence",
                b"RangeFormationPrecedence",
                b"CastingPrecedence",
                b"AdditionPrecedence",
                b"NilCoalescingPrecedence",
                b"ComparisonPrecedence",
                b"LogicalConjunctionPrecedence",
                b"LogicalDisjunctionPrecedence",
                b"DefaultPrecedence",
                b"TernaryPrecedence",
                b"MultiplicationPrecedence",
                b"FunctionArrowPrecedence",
            ],
        )
    }

    /// `` \b(protocol)\s+((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>)) ``, for
    /// `DeclarationsProtocolProtocol`.
    pub(in crate::swift) fn rx_declarations_protocol_protocol(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.spaced_declaration(p, b"protocol", Tail::Bare)
    }

    /// `(?<=})`, for `DeclarationsProtocolProtocolEnd`,
    /// `DeclarationsTypeAt0ClassEnd`, `DeclarationsTypeAt0StructEnd`,
    /// `DeclarationsTypeAt0ActorEnd`, `DeclarationsTypeEnumEnumEnd`,
    /// `DeclarationsExtensionExtensionEnd`.
    pub(in crate::swift) fn rx_declarations_protocol_protocol_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.prev_is(p, b'}').then_some(p)
    }

    /// `$|(?=;|//|/\*|})`, for `DeclarationsProtocolProtocolMethodEnd`,
    /// `DeclarationsProtocolProtocolInitializerEnd`.
    pub(in crate::swift) fn rx_declarations_protocol_protocol_method_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at_eol(p) || self.at_in(p, b";}") || self.comment_at(p)).then_some(p)
    }

    /// `` \b(class(?!\s+(?:func|var|let)\b))\b\s*((?<q>`?)[_\p{L}][_\p{L}\p{N}\
    /// p{M}]*(\k<q>)) ``, for `DeclarationsTypeAt0Class`.
    pub(in crate::swift) fn rx_declarations_type_at_0_class(&mut self, p: usize) -> Option<usize> {
        let end = self.keyword(p, b"class")?;
        let next = self.space_end(end);
        if next > end
            && [b"func".as_slice(), b"var", b"let"]
                .iter()
                .any(|word| self.keyword_here(next, word).is_some())
        {
            return None;
        }
        self.declaration(p, end, Gap::Optional, Tail::Bare)
    }

    /// `` \b(struct)\b\s*((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>)) ``, for
    /// `DeclarationsTypeAt0Struct`.
    pub(in crate::swift) fn rx_declarations_type_at_0_struct(&mut self, p: usize) -> Option<usize> {
        self.word_declaration(p, b"struct")
    }

    /// `` \b(actor)\b\s*((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>)) ``, for
    /// `DeclarationsTypeAt0Actor`.
    pub(in crate::swift) fn rx_declarations_type_at_0_actor(&mut self, p: usize) -> Option<usize> {
        self.word_declaration(p, b"actor")
    }

    /// `\b(extension)\s+`, for `DeclarationsExtensionExtension`.
    pub(in crate::swift) fn rx_declarations_extension_extension(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"extension").filter(|_| self.boundary(p))?;
        let blanks = self.space_end(end);
        if blanks == end {
            return None;
        }
        self.capture(1, p, end);
        Some(blanks)
    }

    /// `\G(?!\s*[\n:{])`, for `DeclarationsExtensionExtensionAt0`.
    pub(in crate::swift) fn rx_declarations_extension_extension_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at_g(p) && !self.blanks_then(p, b":{")).then_some(p)
    }

    /// `(?=\s*[\n:{])|(?!\G)(?=\s*where\b)`, for
    /// `DeclarationsExtensionExtensionAt0End`.
    pub(in crate::swift) fn rx_declarations_extension_extension_at_0_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let found = self.blanks_then(p, b":{")
            || (!self.at_g(p) && self.keyword_here(self.blanks_end(p), b"where").is_some());
        found.then_some(p)
    }

    /// `` \b(typealias)\s+((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))\s* ``,
    /// for `DeclarationsTypealias`.
    pub(in crate::swift) fn rx_declarations_typealias(&mut self, p: usize) -> Option<usize> {
        self.spaced_declaration(p, b"typealias", Tail::Blanks)
    }

    /// `(?!\G)$|(?=;|//|/\*|$)`, for `DeclarationsTypealiasEnd`,
    /// `DeclarationsTypealiasAssignmentEnd`.
    ///
    /// The first branch is part of the second.
    pub(in crate::swift) fn rx_declarations_typealias_end(&mut self, p: usize) -> Option<usize> {
        (self.at_eol(p) || self.at_in(p, b";") || self.comment_at(p)).then_some(p)
    }

    /// `\G(?=<)`, for `DeclarationsTypealiasAt0`.
    pub(in crate::swift) fn rx_declarations_typealias_at_0(&mut self, p: usize) -> Option<usize> {
        (self.at_g(p) && self.at_in(p, b"<")).then_some(p)
    }

    /// `` \b(associatedtype)\s+((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))\s*
    /// ``, for `DeclarationsProtocolAssociatedType`.
    pub(in crate::swift) fn rx_declarations_protocol_associated_type(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.spaced_declaration(p, b"associatedtype", Tail::Blanks)
    }

    /// `(?!\G)$|(?=[;}]|$)`, for `DeclarationsProtocolAssociatedTypeEnd`.
    ///
    /// The first branch is part of the second.
    pub(in crate::swift) fn rx_declarations_protocol_associated_type_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at_eol(p) || self.at_in(p, b";}")).then_some(p)
    }
}
