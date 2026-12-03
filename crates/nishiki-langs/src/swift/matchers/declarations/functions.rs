//! Matchers for Swift function, initializer, subscript, and parameter
//! declarations, and code-block braces.

use super::super::names::Dots;
use crate::rules::Chars;
use crate::swift::engine::Lexer;

impl Lexer<'_> {
    /// The `(?=[(<])` after `\s*`.
    fn open_paren_or_angle(&self, i: usize) -> Option<usize> {
        let next = self.blank_end(i);
        matches!(self.at(next), b'(' | b'<').then_some(next)
    }

    /// `(?<!\.)\b(word)\s*(?=[(<])`.
    fn declaration_word(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        let end = self.keyword(p, word)?;
        let next = self.open_paren_or_angle(end)?;
        self.capture(1, p, end);
        Some(next)
    }

    /// Pattern ids: `DeclarationsFunction`,
    /// `DeclarationsProtocolProtocolMethod`.
    ///
    /// ```text
    /// \b(func)\s+((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>)|(?:((?<oph>[-!%\&*+/<-?^|~¡-§©«¬®°±¶»¿×÷‖‗†-‧‰-‾⁁-⁓⁕-⁞←-⏿─-❵➔-⯿⸀-⹿、。〃〈-〰])(\g<oph>|(?<opc>[̀-ͯ᷀-᷿⃐-⃿︀-️︠-︯\x{E0100}-\x{E01EF}]))*)|(\.(\g<oph>|\g<opc>|\.)+)))\s*(?=[(<])
    /// ```
    ///
    /// No operator starts with an identifier character.
    /// A failed lookahead therefore ends the match.
    ///
    /// An operator gives back one character at a time.
    /// Before the end of the run, only a `<` can follow it, since the next
    /// character is an operator one.
    pub(in crate::swift) fn rx_declarations_function(&mut self, p: usize) -> Option<usize> {
        let keyword = self.keyword(p, b"func")?;
        self.capture(1, p, keyword);
        let name = self.blank_end(keyword);
        if name == keyword {
            return None;
        }
        if let Some(id) = self.ident_at(name) {
            let next = self.open_paren_or_angle(id.end)?;
            self.capture(2, name, id.end);
            self.capture_quotes(3, name, id);
            return Some(next);
        }
        let (min, max) = if let Some(width) = self.op_head_at(name) {
            (name + width, self.op_run_end(name + width, Dots::Refused))
        } else if self.at(name) == b'.' {
            let max = self.op_run_end(name + 1, Dots::Taken);
            let width = self.op_elem_at(name + 1)?;
            (name + 1 + width, max)
        } else {
            return None;
        };
        let (end, next) = self.operator_then(min, max, Self::open_paren_or_angle)?;
        self.capture(2, name, end);
        Some(next)
    }

    /// Pattern ids: `DeclarationsFunctionEnd`,
    /// `DeclarationsFunctionInitializerEnd`,
    /// `DeclarationsFunctionSubscriptEnd`.
    ///
    /// ```text
    /// (?<=})|$
    /// ```
    pub(in crate::swift) fn rx_declarations_function_end(&mut self, p: usize) -> Option<usize> {
        (self.prev_is(p, b'}') || self.at_eol(p)).then_some(p)
    }

    /// Pattern ids: `DeclarationsFunctionInitializer`,
    /// `DeclarationsProtocolProtocolInitializer`.
    ///
    /// ```text
    /// (?<!\.)\b(init[!?]*)\s*(?=[(<])
    /// ```
    pub(in crate::swift) fn rx_declarations_function_initializer(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.prev_is(p, b'.') || !self.boundary(p) {
            return None;
        }
        let word = self.lit(p, b"init")?;
        let mut end = word;
        while matches!(self.at(end), b'!' | b'?') {
            end += 1;
        }
        let next = self.open_paren_or_angle(end)?;
        self.capture(1, p, end);
        Some(next)
    }

    /// Pattern ids: `DeclarationsParameterClause`.
    ///
    /// ```text
    /// (\()
    /// ```
    pub(in crate::swift) fn rx_declarations_parameter_clause(&mut self, p: usize) -> Option<usize> {
        (self.at(p) == b'(').then(|| {
            self.capture(1, p, p + 1);
            p + 1
        })
    }

    /// Pattern ids: `DeclarationsParameterClauseEnd`.
    ///
    /// ```text
    /// (\))(?:\s*(async)\b)?
    /// ```
    pub(in crate::swift) fn rx_declarations_parameter_clause_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b')' {
            return None;
        }
        self.capture(1, p, p + 1);
        let word = self.blank_end(p + 1);
        if let Some(end) = self.keyword(word, b"async") {
            self.capture(2, word, end);
            return Some(end);
        }
        Some(p + 1)
    }

    /// Pattern ids: `DeclarationsParameterListAt0`.
    ///
    /// ```text
    /// ((?<q1>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q1>))\s+((?<q2>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q2>))(?=\s*:)
    /// ```
    pub(in crate::swift) fn rx_declarations_parameter_list_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let first = self.ident_at(p)?;
        let from = self.blank_end(first.end);
        if from == first.end {
            return None;
        }
        let second = self.ident_at(from)?;
        let colon = self.blank_end(second.end);
        if self.at(colon) != b':' {
            return None;
        }
        self.capture(1, p, first.end);
        self.capture_quotes(2, p, first);
        self.capture(4, from, second.end);
        self.capture_quotes(5, from, second);
        Some(second.end)
    }

    /// Pattern ids: `DeclarationsParameterListAt1`.
    ///
    /// ```text
    /// (((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>)))(?=\s*:)
    /// ```
    pub(in crate::swift) fn rx_declarations_parameter_list_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let id = self.ident_at(p)?;
        let colon = self.blank_end(id.end);
        if self.at(colon) != b':' {
            return None;
        }
        self.capture(1, p, id.end);
        self.capture(2, p, id.end);
        self.capture_quotes(3, p, id);
        Some(id.end)
    }

    /// Pattern ids: `DeclarationsParameterListAt2`.
    ///
    /// ```text
    /// :\s*(?!\s)
    /// ```
    ///
    /// `\s*` takes every blank.
    /// `(?!\s)` therefore contains where it stops.
    pub(in crate::swift) fn rx_declarations_parameter_list_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b':' {
            return None;
        }
        Some(self.blank_end(p + 1))
    }

    /// Pattern ids: `DeclarationsParameterListAt2End`,
    /// `DeclarationsParameterListAt2At3End`.
    ///
    /// ```text
    /// (?=[),])
    /// ```
    pub(in crate::swift) fn rx_declarations_parameter_list_at_2_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        matches!(self.at(p), b')' | b',').then_some(p)
    }

    /// Pattern ids: `DeclarationsParameterListAt2At0`,
    /// `DeclarationsFunctionResultAt0`.
    ///
    /// ```text
    /// \bsending\b
    /// ```
    pub(in crate::swift) fn rx_declarations_parameter_list_at_2_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.keyword(p, b"sending")
    }

    /// Pattern ids: `DeclarationsParameterListAt2At3`.
    ///
    /// ```text
    /// =
    /// ```
    pub(in crate::swift) fn rx_declarations_parameter_list_at_2_at_3(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at(p) == b'=').then(|| {
            self.capture(0, p, p + 1);
            p + 1
        })
    }

    /// Pattern ids: `CodeBlock`, `DeclarationsPrecedencegroupAt0`,
    /// `DeclarationsProtocolProtocolAt3`,
    /// `DeclarationsProtocolProtocolMethodAt6`, `DeclarationsTypeAt0ClassAt4`,
    /// `DeclarationsTypeAt0StructAt4`, `DeclarationsTypeAt0ActorAt4`,
    /// `DeclarationsTypeEnumEnumAt4`, `DeclarationsExtensionExtensionAt4`,
    /// `DeclarationsProtocolProtocolInitializerAt5`.
    ///
    /// ```text
    /// \{
    /// ```
    pub(in crate::swift) fn rx_code_block(&mut self, p: usize) -> Option<usize> {
        (self.at(p) == b'{').then(|| {
            self.capture(0, p, p + 1);
            p + 1
        })
    }

    /// Pattern ids: `CodeBlockEnd`, `DeclarationsPrecedencegroupAt0End`,
    /// `DeclarationsProtocolProtocolAt3End`,
    /// `DeclarationsProtocolProtocolMethodAt6End`,
    /// `DeclarationsTypeAt0ClassAt4End`, `DeclarationsTypeAt0StructAt4End`,
    /// `DeclarationsTypeAt0ActorAt4End`, `DeclarationsTypeEnumEnumAt4End`,
    /// `DeclarationsExtensionExtensionAt4End`,
    /// `DeclarationsProtocolProtocolInitializerAt5End`.
    ///
    /// ```text
    /// }
    /// ```
    pub(in crate::swift) fn rx_code_block_end(&mut self, p: usize) -> Option<usize> {
        (self.at(p) == b'}').then(|| {
            self.capture(0, p, p + 1);
            p + 1
        })
    }

    /// Pattern ids: `DeclarationsFunctionSubscript`.
    ///
    /// ```text
    /// (?<!\.)\b(subscript)\s*(?=[(<])
    /// ```
    pub(in crate::swift) fn rx_declarations_function_subscript(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.declaration_word(p, b"subscript")
    }

    /// Pattern ids: `DeclarationsFunctionResult`.
    ///
    /// ```text
    /// (?<![-!%\&*+./<=>^|~])(->)(?![-!%\&*+./<=>^|~])\s*
    /// ```
    pub(in crate::swift) fn rx_declarations_function_result(&mut self, p: usize) -> Option<usize> {
        if !self.not_after_op_ascii(p) {
            return None;
        }
        let arrow = self.lit(p, b"->")?;
        if !self.not_before_op_ascii(arrow) {
            return None;
        }
        self.capture(1, p, arrow);
        Some(self.blank_end(arrow))
    }

    /// Pattern ids: `DeclarationsFunctionResultEnd`.
    ///
    /// ```text
    /// (?!\G)(?=\{|\bwhere\b|[;=])|$
    /// ```
    pub(in crate::swift) fn rx_declarations_function_result_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if !(self.g && p == self.pos)
            && (matches!(self.at(p), b'{' | b';' | b'=') || self.keyword(p, b"where").is_some())
        {
            return Some(p);
        }
        self.at_eol(p).then_some(p)
    }

    /// Pattern ids: `DeclarationsFunctionSubscriptAt6`,
    /// `DeclarationsFunctionInitializerAt5`, `DeclarationsFunctionAt6`.
    ///
    /// ```text
    /// (\{)
    /// ```
    pub(in crate::swift) fn rx_declarations_function_subscript_at_6(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at(p) == b'{').then(|| {
            self.capture(1, p, p + 1);
            p + 1
        })
    }

    /// Pattern ids: `DeclarationsFunctionSubscriptAt6End`,
    /// `DeclarationsOperatorSwift2End`,
    /// `DeclarationsFunctionInitializerAt5End`, `DeclarationsFunctionAt6End`.
    ///
    /// ```text
    /// (})
    /// ```
    pub(in crate::swift) fn rx_declarations_function_subscript_at_6_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        (self.at(p) == b'}').then(|| {
            self.capture(1, p, p + 1);
            p + 1
        })
    }
}
