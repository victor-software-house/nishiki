//! Expressions: operators, literals, names, calls, arrow functions and
//! object literals.

use super::{
    bytes::{
        ARROW_START, BLANK, Bytes, CALL_START, COMMENT_START, DIGIT, LITERAL_START, OPERATOR_START,
        STRING_START,
    },
    chars,
    lexer::Lexer,
    scope::S,
    state::Rule,
};

const E_JSX: u32 = 1 << 0;
const E_STRING: u32 = 1 << 1;
const E_REGEX: u32 = 1 << 2;
const E_COMMENT: u32 = 1 << 3;
const E_FN: u32 = 1 << 4;
const E_CLASS: u32 = 1 << 5;
const E_ARROW: u32 = 1 << 6;
const E_CAST: u32 = 1 << 7;
const E_TERNARY: u32 = 1 << 8;
const E_NEW: u32 = 1 << 9;
const E_INSTANCEOF: u32 = 1 << 10;
const E_OBJECT: u32 = 1 << 11;
const E_OP: u32 = 1 << 12;
const E_CALL: u32 = 1 << 13;
const E_LITERAL: u32 = 1 << 14;
const E_SUPPORT: u32 = 1 << 15;
const E_PAREN: u32 = 1 << 16;

const EXPR_MASK: [u32; 256] = Bytes::mask_table(&[
    (E_JSX, BLANK.with(b'<')),
    (E_STRING, STRING_START),
    (E_REGEX, BLANK.with(b'/')),
    (E_COMMENT, COMMENT_START),
    (E_FN, Bytes::of(b"af")),
    (E_CLASS, Bytes::of(b"ac")),
    (E_ARROW, ARROW_START),
    (E_CAST, BLANK.with(b'<')),
    (E_TERNARY, Bytes::of(b"?")),
    (E_NEW, Bytes::of(b"n")),
    (E_INSTANCEOF, Bytes::of(b"i")),
    (E_OBJECT, Bytes::of(b"{")),
    (E_OP, OPERATOR_START),
    (E_CALL, CALL_START),
    (E_LITERAL, LITERAL_START),
    (E_SUPPORT, Bytes::of(b"aPinem.?")),
    (E_PAREN, Bytes::of(b"(")),
]);

impl<const D: u8> Lexer<'_, D> {
    /// The `expression` rule group: everything that is not an identifier,
    /// then identifiers, then punctuation.
    pub(crate) fn expression(&mut self, p: usize) -> Option<usize> {
        self.expression_without_identifiers(p)
            .or_else(|| self.identifiers(p))
            .or_else(|| self.expression_punctuation(p))
    }

    pub(crate) fn expression_without_identifiers(&mut self, p: usize) -> Option<usize> {
        let b = self.byte(p);
        let mask = EXPR_MASK.get(usize::from(b)).copied().unwrap_or(0);
        let string_ready = b == b'\'' || b == b'"' || self.has_backtick_after(p);
        let string_mask = if string_ready { mask } else { mask & !E_STRING };
        let call_mask = if self.has_open_after(p) { mask } else { mask & !E_CALL };
        let possibly_arrow = p == 0
            || self
                .bytes
                .get(p - 1)
                .is_some_and(|&prev| matches!(prev, b'(' | b',' | b'=' | b'>' | b'n' | b')'));
        self.when(mask, E_JSX, "e.jsx", p, Self::jsx)
            .or_else(|| self.when(string_mask, E_STRING, "e.string", p, Self::string))
            .or_else(|| self.when(mask, E_REGEX, "e.regex", p, Self::regex))
            .or_else(|| self.when(mask, E_COMMENT, "e.comment", p, Self::comment))
            .or_else(|| {
                self.when(
                    mask,
                    E_FN,
                    "e.function_expression",
                    p,
                    Self::function_expression,
                )
            })
            .or_else(|| {
                self.when(
                    mask,
                    E_CLASS,
                    "e.class_expression",
                    p,
                    Self::class_expression,
                )
            })
            .or_else(|| self.when(mask, E_ARROW, "e.arrow_function", p, Self::arrow_function))
            .or_else(|| {
                if cfg!(debug_assertions) || possibly_arrow {
                    self.paren_expression_possibly_arrow(p)
                } else {
                    None
                }
            })
            .or_else(|| self.when(mask, E_CAST, "e.cast", p, Self::cast))
            .or_else(|| {
                self.when(
                    mask,
                    E_TERNARY,
                    "e.ternary_expression",
                    p,
                    Self::ternary_expression,
                )
            })
            .or_else(|| self.when(mask, E_NEW, "e.new_expression", p, Self::new_expression))
            .or_else(|| {
                self.when(
                    mask,
                    E_INSTANCEOF,
                    "e.instanceof_expression",
                    p,
                    Self::instanceof_expression,
                )
            })
            .or_else(|| self.when(mask, E_OBJECT, "e.object_literal", p, Self::object_literal))
            .or_else(|| {
                self.when(
                    mask,
                    E_OP,
                    "e.expression_operators",
                    p,
                    Self::expression_operators,
                )
            })
            .or_else(|| self.when(call_mask, E_CALL, "e.function_call", p, Self::function_call))
            .or_else(|| self.when(mask, E_LITERAL, "e.literal", p, Self::literal))
            .or_else(|| {
                self.when(
                    mask,
                    E_SUPPORT,
                    "e.support_objects",
                    p,
                    Self::support_objects,
                )
            })
            .or_else(|| {
                self.when(
                    mask,
                    E_PAREN,
                    "e.paren_expression",
                    p,
                    Self::paren_expression,
                )
            })
    }

    pub(crate) fn expression_punctuation(&mut self, p: usize) -> Option<usize> {
        self.punctuation_comma(p)
            .or_else(|| self.punctuation_accessor(p))
    }

    pub(crate) fn punctuation_comma(&mut self, p: usize) -> Option<usize> {
        (self.byte(p) == b',').then(|| self.token_rule(p, p + 1, S::PunctuationSeparatorComma))?
    }

    pub(crate) fn punctuation_semicolon(&mut self, p: usize) -> Option<usize> {
        (self.byte(p) == b';')
            .then(|| self.token_rule(p, p + 1, S::PunctuationTerminatorStatement))?
    }

    /// `(\.)|(\?\.(?!\s*\d))`.
    pub(crate) fn punctuation_accessor(&mut self, p: usize) -> Option<usize> {
        let e = self.accessor_at(p)?;
        self.token_rule(p, e, Self::accessor_scope(p, e))
    }

    /// The keyword and symbol operators of an expression.
    ///
    /// In `yield /* comment */ *` the asterisk follows a comment.
    pub(crate) fn expression_operators(&mut self, p: usize) -> Option<usize> {
        let b = self.byte(p);
        if b.is_ascii_lowercase() {
            return match b {
                b'a' => self
                    .keyword(p, "await")
                    .and_then(|e| self.token_rule(p, e, S::KeywordControlFlow))
                    .or_else(|| self.as_expression(p)),
                b'y' => {
                    let e = self.keyword(p, "yield")?;
                    let j = self.ws(e);
                    if let Some(c) = self.block_comment(j)
                        && self.byte(self.ws(c)) == b'*'
                    {
                        return self.open_token(Rule::YieldComment, p, e, &[S::KeywordControlFlow]);
                    }
                    self.token(p, e, &[S::KeywordControlFlow]);
                    let j = self.ws(e);
                    if self.byte(j) == b'*' {
                        self.capture(Rule::Top, j, j + 1, &[S::KeywordGeneratorAsterisk]);
                        return Some(j + 1);
                    }
                    Some(e)
                }
                b'd' => self
                    .keyword(p, "delete")
                    .and_then(|e| self.token_rule(p, e, S::KeywordOperatorExpressionDelete)),
                b'i' => {
                    if let Some(e) = self.keyword(p, "in")
                        && self.byte(e) != b'('
                    {
                        return self.token_rule(p, e, S::KeywordOperatorExpressionIn);
                    }
                    self.keyword(p, "instanceof")
                        .and_then(|e| self.token_rule(p, e, S::KeywordOperatorExpressionInstanceof))
                }
                b'o' => self
                    .keyword(p, "of")
                    .filter(|&e| self.byte(e) != b'(')
                    .and_then(|e| self.token_rule(p, e, S::KeywordOperatorExpressionOf)),
                b'n' => self
                    .keyword(p, "new")
                    .and_then(|e| self.token_rule(p, e, S::KeywordOperatorNew)),
                b't' => self.typeof_operator(p),
                b'v' => self
                    .keyword(p, "void")
                    .and_then(|e| self.token_rule(p, e, S::KeywordOperatorExpressionVoid)),
                b's' => self.as_expression(p),
                _ => None,
            };
        }
        self.symbol_operators(p)
    }

    /// `as const`, `as Type` and `satisfies Type`.
    fn as_expression(&mut self, p: usize) -> Option<usize> {
        if let Some(e) = self.keyword(p, "as") {
            let j = self.ws(e);
            if j > e {
                if let Some(c) = self.keyword(j, "const") {
                    let k = self.ws(c);
                    if matches!(self.byte(k), b']' | b')' | b',' | b':' | b';' | b'}')
                        || self.eol(k)
                    {
                        self.token(p, e, &[S::KeywordControlAs]);
                        self.capture(Rule::Top, j, c, &[S::StorageModifier]);
                        return Some(c);
                    }
                }
                if self.full() {
                    return None;
                }
                self.flush(p);
                self.capture(Rule::Top, p, e, &[S::KeywordControlAs]);
                self.finish(Rule::Top, j);
                self.push(Rule::AsType);
                return Some(j);
            }
        }
        if let Some(e) = self.keyword(p, "satisfies") {
            let j = self.ws(e);
            if j > e && !self.full() {
                self.flush(p);
                self.capture(Rule::Top, p, e, &[S::KeywordControlSatisfies]);
                self.finish(Rule::Top, j);
                self.push(Rule::AsType);
                return Some(j);
            }
        }
        None
    }

    /// The operators made of symbols, in the grammar's order:
    /// - the spread `...`;
    /// - the compound assignments `*=`, `/=` (not after `(`), `-=`, `%=` and
    ///   `+=`;
    /// - the bitwise ones `&=`, `^=`, `<<=`, `>>=`, `>>>=` and `|=`;
    /// - `a! /= b` and `a! / b`;
    /// - the arithmetic and relational operators.
    ///
    /// A `/` after a name may follow blanks and comments.
    /// The regex and comment rules have claimed the other cases.
    /// A `/` or `/=` after a closing bracket or a name may have blanks before
    /// it.
    fn symbol_operators(&mut self, p: usize) -> Option<usize> {
        let b = self.byte(p);
        let b1 = self.byte(p + 1);
        let b2 = self.byte(p + 2);
        let prev = if p > 0 { self.bytes.get(p - 1).copied() } else { None };
        match b {
            b'.' if self.starts(p, "...") => self.token_rule(p, p + 3, S::KeywordOperatorSpread),
            b'*' | b'%' | b'-' | b'+' | b'/' if b1 == b'=' && (b != b'/' || prev != Some(b'(')) => {
                self.token_rule(p, p + 2, S::KeywordOperatorAssignmentCompound)
            }
            b'-' if b1 == b'-' => self.token_rule(p, p + 2, S::KeywordOperatorDecrement),
            b'+' if b1 == b'+' => self.token_rule(p, p + 2, S::KeywordOperatorIncrement),
            b'*' | b'%' | b'-' | b'+' | b'/' => {
                self.token_rule(p, p + 1, S::KeywordOperatorArithmetic)
            }
            b'&' | b'^' | b'|' => {
                if let Some(len) = self.bitwise_assign_len(p) {
                    self.token_rule(p, p + len, S::KeywordOperatorAssignmentCompoundBitwise)
                } else if b != b'^' && b1 == b {
                    self.token_rule(p, p + 2, S::KeywordOperatorLogical)
                } else {
                    self.token_rule(p, p + 1, S::KeywordOperatorBitwise)
                }
            }
            b'~' => self.token_rule(p, p + 1, S::KeywordOperatorBitwise),
            b'?' if b1 == b'?' => self.token_rule(p, p + 2, S::KeywordOperatorLogical),
            b'<' | b'>' => {
                if let Some(len) = self.bitwise_assign_len(p) {
                    self.token_rule(p, p + len, S::KeywordOperatorAssignmentCompoundBitwise)
                } else if self.starts(p, "<<") || self.starts(p, ">>>") || self.starts(p, ">>") {
                    let len = if self.starts(p, ">>>") { 3 } else { 2 };
                    self.token_rule(p, p + len, S::KeywordOperatorBitwiseShift)
                } else if b1 == b'=' || (b == b'<' && b1 == b'>') {
                    self.token_rule(p, p + 2, S::KeywordOperatorRelational)
                } else {
                    self.token_rule(p, p + 1, S::KeywordOperatorRelational)
                }
            }
            b'=' | b'!' if b1 == b'=' => {
                let len = if b2 == b'=' { 3 } else { 2 };
                self.token_rule(p, p + len, S::KeywordOperatorComparison)
            }
            b'=' => self.token_rule(p, p + 1, S::KeywordOperatorAssignment),
            b'!' => {
                if self.alnum_before(p) {
                    let j = self.ws(p + 1);
                    if self.starts(j, "/=") {
                        self.token(p, p + 1, &[S::KeywordOperatorLogical]);
                        self.capture(Rule::Top, j, j + 2, &[S::KeywordOperatorAssignmentCompound]);
                        return Some(j + 2);
                    }
                    if self.byte(j) == b'/' && !matches!(self.byte(j + 1), b'*' | b'/') {
                        self.token(p, p + 1, &[S::KeywordOperatorLogical]);
                        self.capture(Rule::Top, j, j + 1, &[S::KeywordOperatorArithmetic]);
                        return Some(j + 1);
                    }
                }
                self.token_rule(p, p + 1, S::KeywordOperatorLogical)
            }
            _ if self.space_at(p) && self.divide_after_name(p) => Some(self.divide_with_blanks(p)),
            _ => None,
        }
    }

    fn bitwise_assign_len(&self, p: usize) -> Option<usize> {
        let b = self.byte(p);
        if matches!(b, b'&' | b'^' | b'|') && self.byte(p + 1) == b'=' {
            Some(2)
        } else if self.starts(p, "<<=") || self.starts(p, ">>=") {
            Some(3)
        } else if self.starts(p, ">>>=") {
            Some(4)
        } else {
            None
        }
    }

    /// `(?<=[]$)_[:alnum:]])\s*(?:(/=)|(/)(?![*/]))` starting at blanks.
    fn divide_after_name(&self, p: usize) -> bool {
        let before = self.prev_char(p);
        if !before.is_some_and(|c| c == ']' || c == ')' || chars::is_alnum_char(c)) {
            return false;
        }
        let j = self.ws(p);
        self.starts(j, "/=") || (self.byte(j) == b'/' && !matches!(self.byte(j + 1), b'*' | b'/'))
    }

    fn divide_with_blanks(&mut self, p: usize) -> usize {
        let j = self.ws(p);
        if self.starts(j, "/=") {
            self.capture(Rule::Top, j, j + 2, &[S::KeywordOperatorAssignmentCompound]);
            return j + 2;
        }
        self.capture(Rule::Top, j, j + 1, &[S::KeywordOperatorArithmetic]);
        j + 1
    }

    /// `typeof` up to the end of its operand.
    pub(crate) fn typeof_operator(&mut self, p: usize) -> Option<usize> {
        let e = self.keyword(p, "typeof")?;
        self.open_token(Rule::Typeof, p, e, &[S::KeywordOperatorExpressionTypeof])
    }

    pub(crate) fn literal(&mut self, p: usize) -> Option<usize> {
        self.only("l.number", DIGIT.with(b'.'), p, Self::numeric_literal)
            .or_else(|| self.only("l.keyword", Bytes::of(b"tfnuNIs"), p, Self::keyword_literal))
            .or_else(|| self.only("l.array", BLANK.with(b'['), p, Self::array_literal))
    }

    fn keyword_literal(&mut self, p: usize) -> Option<usize> {
        let (word, scope) = match self.byte(p) {
            b't' => {
                if let Some(e) = self.keyword(p, "true") {
                    return self.token_rule(p, e, S::ConstantLanguageBooleanTrue);
                }
                if self.starts(p, "this") {
                    let e = p + "this".len();
                    if self.keyword_before(p) && self.boundary(e) && self.byte(e) != b'$' {
                        return self.token_rule(p, e, S::VariableLanguageThis);
                    }
                }
                return None;
            }
            b'f' => ("false", S::ConstantLanguageBooleanFalse),
            b'n' => ("null", S::ConstantLanguageNull),
            b'u' => ("undefined", S::ConstantLanguageUndefined),
            b'N' => ("NaN", S::ConstantLanguageNan),
            b'I' => ("Infinity", S::ConstantLanguageInfinity),
            b's' => {
                if self.starts(p, "super") {
                    let e = p + "super".len();
                    if self.keyword_before(p) && self.boundary(e) && self.byte(e) != b'$' {
                        return self.token_rule(p, e, S::VariableLanguageSuper);
                    }
                }
                return None;
            }
            _ => return None,
        };
        let e = self.keyword(p, word)?;
        self.token_rule(p, e, scope)
    }

    /// `\s*(\[)`.
    pub(crate) fn array_literal(&mut self, p: usize) -> Option<usize> {
        let j = self.ws(p);
        if self.byte(j) != b'[' || self.full() {
            return None;
        }
        self.flush(p);
        self.capture(Rule::ArrayLiteral, j, j + 1, &[S::MetaBraceSquare]);
        self.push(Rule::ArrayLiteral);
        Some(j + 1)
    }

    pub(crate) fn object_literal(&mut self, p: usize) -> Option<usize> {
        if self.byte(p) != b'{' {
            return None;
        }
        self.open_token(
            Rule::ObjectLiteral,
            p,
            p + 1,
            &[S::PunctuationDefinitionBlock],
        )
    }

    pub(crate) fn paren_expression(&mut self, p: usize) -> Option<usize> {
        if self.byte(p) != b'(' {
            return None;
        }
        self.open_token(Rule::ParenExpression, p, p + 1, &[S::MetaBraceRound])
    }
}
