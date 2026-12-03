//! Matchers for Swift operator, precedence-group, and macro declarations.

use super::super::names::Dots;
use crate::classes::is_space;
use crate::rules::Chars;
use crate::swift::engine::Lexer;

impl Lexer<'_> {
    /// The `\b(word)\s+` that several declarations start with.
    fn word_and_blank(&self, p: usize, word: &[u8]) -> Option<usize> {
        let end = self.keyword(p, word)?;
        let next = self.blank_end(end);
        (next > end).then_some(next)
    }

    /// `(?:left|right|none)`-style words after `\s*:\s*`, with `\b` after.
    fn colon_word(&self, p: usize, words: &[&[u8]]) -> Option<(usize, usize)> {
        let colon = self.blank_end(p);
        if self.at(colon) != b':' {
            return None;
        }
        let from = self.blank_end(colon + 1);
        let end = self.word_in(from, words)?;
        Some((from, end))
    }

    /// `\b(word)\b(?:\s*:\s*(a|b)\b)?`.
    fn word_with_value(&mut self, p: usize, word: &[u8], values: &[&[u8]]) -> Option<usize> {
        let end = self.keyword(p, word)?;
        self.capture(1, p, end);
        match self.colon_word(end, values) {
            Some((from, to)) => {
                self.capture(2, from, to);
                Some(to)
            }
            None => Some(end),
        }
    }

    /// The rest of the operator declaration after its optional fixity word:
    /// `\b(operator)\s+(name)\s*`.
    /// The name's repetition is possessive.
    /// It takes every operator character, dots included, and never gives one
    /// back.
    fn operator_rest(&mut self, p: usize, fix: Option<(usize, usize)>) -> Option<usize> {
        let word_end = self.keyword(p, b"operator")?;
        let name = self.blank_end(word_end);
        if name == word_end {
            return None;
        }
        let (end, alt_one) = if let Some(width) = self.op_head_at(name) {
            (self.op_run_end(name + width, Dots::Taken), true)
        } else if self.at(name) == b'.' {
            let end = self.op_run_end(name + 1, Dots::Taken);
            if end == name + 1 {
                return None;
            }
            (end, false)
        } else {
            return None;
        };
        if let Some((from, to)) = fix {
            self.capture(1, from, to);
        }
        self.capture(2, p, word_end);
        self.capture(3, name, end);
        if alt_one {
            self.capture(4, name, end);
        }
        Some(self.blank_end(end))
    }

    /// Pattern ids: `DeclarationsOperator`.
    ///
    /// ```text
    /// (?:\b((?:pre|in|post)fix)\s+)?\b(operator)\s+(((?<oph>[-!%\&*+/<-?^|~¡-§©«¬®°±¶»¿×÷‖‗†-‧‰-‾⁁-⁓⁕-⁞←-⏿─-❵➔-⯿⸀-⹿、。〃〈-〰])(\g<oph>|\.|(?<opc>[̀-ͯ᷀-᷿⃐-⃿︀-️︠-︯\x{E0100}-\x{E01EF}]))*+)|(\.(\g<oph>|\g<opc>|\.)++))\s*
    /// ```
    pub(in crate::swift) fn rx_declarations_operator(&mut self, p: usize) -> Option<usize> {
        let fix = if self.boundary(p) {
            [&b"prefix"[..], b"infix", b"postfix"]
                .into_iter()
                .find_map(|word| self.lit(p, word))
        } else {
            None
        };
        if let Some(fix_end) = fix {
            let word = self.blank_end(fix_end);
            if word > fix_end
                && let Some(end) = self.operator_rest(word, Some((p, fix_end)))
            {
                return Some(end);
            }
        }
        self.operator_rest(p, None)
    }

    /// Pattern ids: `DeclarationsOperatorSwift2`.
    ///
    /// ```text
    /// \G(\{)
    /// ```
    pub(in crate::swift) fn rx_declarations_operator_swift_2(&mut self, p: usize) -> Option<usize> {
        (self.g && p == self.pos && self.at(p) == b'{').then(|| {
            self.capture(1, p, p + 1);
            p + 1
        })
    }

    /// Pattern ids: `DeclarationsOperatorSwift2At1`.
    ///
    /// ```text
    /// \b(associativity)\s+(left|right)\b
    /// ```
    pub(in crate::swift) fn rx_declarations_operator_swift_2_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let word = self.keyword(p, b"associativity")?;
        let from = self.blank_end(word);
        if from == word {
            return None;
        }
        let end = self.word_in(from, &[b"left", b"right"])?;
        self.capture(1, p, word);
        self.capture(2, from, end);
        Some(end)
    }

    /// Pattern ids: `DeclarationsOperatorSwift2At2`.
    ///
    /// ```text
    /// \b(precedence)\s+([0-9]+)\b
    /// ```
    ///
    /// Fewer digits would leave a digit after the number, where `\b` fails.
    pub(in crate::swift) fn rx_declarations_operator_swift_2_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let word = self.keyword(p, b"precedence")?;
        let from = self.blank_end(word);
        if from == word {
            return None;
        }
        let mut end = from;
        while self.at(end).is_ascii_digit() && end < self.lim() {
            end += 1;
        }
        if end == from || self.word_at(end).is_some() {
            return None;
        }
        self.capture(1, p, word);
        self.capture(2, from, end);
        Some(end)
    }

    /// Pattern ids: `DeclarationsOperatorSwift2At3`.
    ///
    /// ```text
    /// \b(assignment)\b
    /// ```
    pub(in crate::swift) fn rx_declarations_operator_swift_2_at_3(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.keyword(p, b"assignment")?;
        self.capture(1, p, end);
        Some(end)
    }

    /// Pattern ids: `DeclarationsOperatorSwift3`.
    ///
    /// ```text
    /// \G(:)\s*((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))
    /// ```
    pub(in crate::swift) fn rx_declarations_operator_swift_3(&mut self, p: usize) -> Option<usize> {
        if !(self.g && p == self.pos) || self.at(p) != b':' {
            return None;
        }
        let from = self.blank_end(p + 1);
        let id = self.ident_at(from)?;
        self.capture(1, p, p + 1);
        self.capture(2, from, id.end);
        self.capture_quotes(3, from, id);
        Some(id.end)
    }

    /// Pattern ids: `DeclarationsOperatorAt2`.
    ///
    /// ```text
    /// ((?!$|;|//|/\*)\S)+
    /// ```
    pub(in crate::swift) fn rx_declarations_operator_at_2(&mut self, p: usize) -> Option<usize> {
        let mut i = p;
        while let Some((c, end)) = self.char_at(i) {
            if c == ';' || is_space(c) || (c == '/' && matches!(self.at(i + 1), b'/' | b'*')) {
                break;
            }
            i = end;
        }
        self.spend(i - p);
        (i > p).then_some(i)
    }

    /// Pattern ids: `DeclarationsPrecedencegroup`.
    ///
    /// ```text
    /// \b(precedencegroup)\s+((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))\s*(?=\{)
    /// ```
    pub(in crate::swift) fn rx_declarations_precedencegroup(&mut self, p: usize) -> Option<usize> {
        let from = self.word_and_blank(p, b"precedencegroup")?;
        let id = self.ident_at(from)?;
        let brace = self.blank_end(id.end);
        if self.at(brace) != b'{' {
            return None;
        }
        self.capture(1, p, p + b"precedencegroup".len());
        self.capture(2, from, id.end);
        self.capture_quotes(3, from, id);
        Some(brace)
    }

    /// Pattern ids: `DeclarationsPrecedencegroupAt0At1`.
    ///
    /// ```text
    /// \b((?:high|low)erThan)\s*:\s*((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))
    /// ```
    pub(in crate::swift) fn rx_declarations_precedencegroup_at_0_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let word = self
            .lit(p, b"higherThan")
            .or_else(|| self.lit(p, b"lowerThan"))?;
        let colon = self.blank_end(word);
        if self.at(colon) != b':' {
            return None;
        }
        let from = self.blank_end(colon + 1);
        let id = self.ident_at(from)?;
        self.capture(1, p, word);
        self.capture(2, from, id.end);
        self.capture_quotes(3, from, id);
        Some(id.end)
    }

    /// Pattern ids: `DeclarationsPrecedencegroupAt0At2`.
    ///
    /// ```text
    /// \b(associativity)\b(?:\s*:\s*(right|left|none)\b)?
    /// ```
    pub(in crate::swift) fn rx_declarations_precedencegroup_at_0_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.word_with_value(p, b"associativity", &[b"right", b"left", b"none"])
    }

    /// Pattern ids: `DeclarationsPrecedencegroupAt0At3`.
    ///
    /// ```text
    /// \b(assignment)\b(?:\s*:\s*(true|false)\b)?
    /// ```
    pub(in crate::swift) fn rx_declarations_precedencegroup_at_0_at_3(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.word_with_value(p, b"assignment", &[b"true", b"false"])
    }

    /// Pattern ids: `DeclarationsMacro`.
    ///
    /// ```text
    /// \b(macro)\s+((?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>))\s*(?=[(<=])
    /// ```
    pub(in crate::swift) fn rx_declarations_macro(&mut self, p: usize) -> Option<usize> {
        let from = self.word_and_blank(p, b"macro")?;
        let id = self.ident_at(from)?;
        let next = self.blank_end(id.end);
        if !matches!(self.at(next), b'(' | b'<' | b'=') {
            return None;
        }
        self.capture(1, p, p + b"macro".len());
        self.capture(2, from, id.end);
        self.capture_quotes(3, from, id);
        Some(next)
    }

    /// Pattern ids: `DeclarationsMacroEnd`.
    ///
    /// ```text
    /// $|(?=;|//|/\*|[=}])
    /// ```
    pub(in crate::swift) fn rx_declarations_macro_end(&mut self, p: usize) -> Option<usize> {
        (self.at_eol(p) || matches!(self.at(p), b';' | b'=' | b'}') || self.at_statement_end(p))
            .then_some(p)
    }
}
