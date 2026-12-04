//! Expressions: operators, literals, names, calls, arrow functions and
//! object literals.

use super::bytes::{
    ARROW_START, ASCII_NAME_CHAR, BLANK, Bytes, CALL_START, COMMENT_START, DIGIT, LITERAL_START,
    NAME_START, OPERATOR_START, STRING_START,
};
use super::lexer::Lexer;
use super::scope::S;
use super::state::Rule;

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
        let mask = EXPR_MASK[usize::from(b)];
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
        if self.starts(p, "...") {
            return self.token_rule(p, p + 3, S::KeywordOperatorSpread);
        }
        if b1 == b'=' && matches!(b, b'*' | b'-' | b'%' | b'+') {
            return self.token_rule(p, p + 2, S::KeywordOperatorAssignmentCompound);
        }
        if b == b'/' && b1 == b'=' && prev != Some(b'(') {
            return self.token_rule(p, p + 2, S::KeywordOperatorAssignmentCompound);
        }
        if let Some(len) = self.bitwise_assign_len(p) {
            return self.token_rule(p, p + len, S::KeywordOperatorAssignmentCompoundBitwise);
        }
        if self.starts(p, "<<") || self.starts(p, ">>>") || self.starts(p, ">>") {
            let len = if self.starts(p, ">>>") { 3 } else { 2 };
            return self.token_rule(p, p + len, S::KeywordOperatorBitwiseShift);
        }
        if matches!(b, b'!' | b'=') && b1 == b'=' {
            let len = if b2 == b'=' { 3 } else { 2 };
            return self.token_rule(p, p + len, S::KeywordOperatorComparison);
        }
        if (b == b'<' || b == b'>') && b1 == b'=' {
            return self.token_rule(p, p + 2, S::KeywordOperatorRelational);
        }
        if b == b'<' && b1 == b'>' {
            return self.token_rule(p, p + 2, S::KeywordOperatorRelational);
        }
        if b == b'<' || b == b'>' {
            return self.token_rule(p, p + 1, S::KeywordOperatorRelational);
        }
        if b == b'!' && self.alnum_before(p) {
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
        if b == b'!' {
            return self.token_rule(p, p + 1, S::KeywordOperatorLogical);
        }
        if (b == b'&' && b1 == b'&') || (b == b'|' && b1 == b'|') || (b == b'?' && b1 == b'?') {
            return self.token_rule(p, p + 2, S::KeywordOperatorLogical);
        }
        if matches!(b, b'&' | b'^' | b'|' | b'~') {
            return self.token_rule(p, p + 1, S::KeywordOperatorBitwise);
        }
        if b == b'=' {
            return self.token_rule(p, p + 1, S::KeywordOperatorAssignment);
        }
        if b == b'-' && b1 == b'-' {
            return self.token_rule(p, p + 2, S::KeywordOperatorDecrement);
        }
        if b == b'+' && b1 == b'+' {
            return self.token_rule(p, p + 2, S::KeywordOperatorIncrement);
        }
        if matches!(b, b'-' | b'%' | b'*' | b'+' | b'/') {
            return self.token_rule(p, p + 1, S::KeywordOperatorArithmetic);
        }
        if self.space_at(p) && self.divide_after_name(p) {
            return Some(self.divide_with_blanks(p));
        }
        None
    }

    fn bitwise_assign_len(&self, p: usize) -> Option<usize> {
        let b = self.byte(p);
        if matches!(b, b'&' | b'^' | b'|') && self.byte(p + 1) == b'=' {
            return Some(2);
        }
        if self.starts(p, "<<=") || self.starts(p, ">>=") {
            return Some(3);
        }
        if self.starts(p, ">>>=") {
            return Some(4);
        }
        None
    }

    /// `(?<=[]$)_[:alnum:]])\s*(?:(/=)|(/)(?![*/]))` starting at blanks.
    fn divide_after_name(&self, p: usize) -> bool {
        let before = self.prev_char(p);
        if !before.is_some_and(|c| c == ']' || c == ')' || super::chars::is_alnum_char(c)) {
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

    /// The built-in objects and their members, such as `arguments`, `Promise`
    /// and the `Number` constants.
    ///
    /// For a `Number` constant the grammar maps a scope to capture 4.
    /// The numbering counts the groups inside the negative lookahead before
    /// it, so the constant gets no scope.
    /// Shiki's output has none, and so has ours.
    pub(crate) fn support_objects(&mut self, p: usize) -> Option<usize> {
        match self.byte(p) {
            b'a' => self
                .word_guard(p, "arguments")
                .and_then(|e| self.token_rule(p, e, S::VariableLanguageArguments)),
            b'P' => self
                .word_guard(p, "Promise")
                .and_then(|e| self.token_rule(p, e, S::SupportClassPromise)),
            b'i' => self.support_word_member(
                p,
                "import",
                "meta",
                S::KeywordControlImport,
                S::SupportVariablePropertyImportmeta,
            ),
            b'n' => self.support_word_member(
                p,
                "new",
                "target",
                S::KeywordOperatorNew,
                S::SupportVariablePropertyTarget,
            ),
            b'e' => self
                .word_guard(p, "exports")
                .and_then(|e| self.token_rule(p, e, S::SupportTypeObjectModule)),
            b'm' => self.module_exports(p),
            b'.' | b'?' => self.support_accessor_property(p),
            _ => None,
        }
    }

    fn support_word_member(
        &mut self,
        p: usize,
        word: &str,
        member: &str,
        scope: S,
        member_scope: S,
    ) -> Option<usize> {
        let word_end = self.word_guard(p, word)?;
        let ws_end = self.ws(word_end);
        let accessor = self.accessor_at(ws_end)?;
        let member_at = self.ws(accessor);
        let member_end = member_at + member.len();
        if self.starts(member_at, member)
            && self.boundary(member_end)
            && self.byte(member_end) != b'$'
        {
            self.token(p, word_end, &[scope]);
            self.capture(
                Rule::Top,
                ws_end,
                accessor,
                &[Self::accessor_scope(ws_end, accessor)],
            );
            self.capture(Rule::Top, member_at, member_end, &[member_scope]);
            return Some(member_end);
        }
        None
    }

    fn support_accessor_property(&mut self, p: usize) -> Option<usize> {
        let a = self.accessor_at(p)?;
        let k = self.ws(a);
        let prop = match self.byte(k) {
            b'c' => Some("constructor"),
            b'l' => Some("length"),
            b'p' => Some("prototype"),
            b'_' => Some("__proto__"),
            _ => None,
        };
        if let Some(word) = prop {
            let end = k + word.len();
            if self.starts(k, word)
                && self.boundary(end)
                && self.byte(end) != b'$'
                && !self.call_after_type_arguments(end)
            {
                self.token(p, a, &[Self::accessor_scope(p, a)]);
                self.capture(Rule::Top, k, end, &[S::SupportVariableProperty]);
                return Some(end);
            }
            return None;
        }
        let number_const: &[&str] = match self.byte(k) {
            b'E' => &["EPSILON"],
            b'M' => &[
                "MAX_SAFE_INTEGER",
                "MAX_VALUE",
                "MIN_SAFE_INTEGER",
                "MIN_VALUE",
            ],
            b'N' => &["NEGATIVE_INFINITY"],
            b'P' => &["POSITIVE_INFINITY"],
            _ => return None,
        };
        for word in number_const {
            let end = k + word.len();
            if self.starts(k, word) && self.boundary(end) && self.byte(end) != b'$' {
                self.token(p, a, &[Self::accessor_scope(p, a)]);
                return Some(end);
            }
        }
        None
    }

    /// `\s*(<…>\s*)?\(` after a name: the negative lookahead that keeps a
    /// method named `length` from being the property.
    fn call_after_type_arguments(&self, e: usize) -> bool {
        let j = self.ws(e);
        self.type_parameters_paren(j).is_some()
    }

    /// `B word \b (?!\$)`.
    fn word_guard(&self, p: usize, word: &str) -> Option<usize> {
        let e = p + word.len();
        (self.starts(p, word) && self.keyword_before(p) && self.boundary(e) && self.byte(e) != b'$')
            .then_some(e)
    }

    fn module_exports(&mut self, p: usize) -> Option<usize> {
        let e = self.word_guard(p, "module")?;
        if let Some(a) = self.accessor_at(self.ws(e)) {
            let at = self.ws(e);
            let k = self.ws(a);
            for word in ["exports", "id", "filename", "loaded", "parent", "children"] {
                if self.starts(k, word)
                    && self.boundary(k + word.len())
                    && self.byte(k + word.len()) != b'$'
                {
                    self.token(p, e, &[S::SupportTypeObjectModule]);
                    self.capture(Rule::Top, at, a, &[Self::accessor_scope(at, a)]);
                    self.capture(Rule::Top, k, k + word.len(), &[S::SupportTypeObjectModule]);
                    return Some(k + word.len());
                }
            }
        }
        self.token_rule(p, e, S::SupportTypeObjectModule)
    }

    pub(crate) fn identifiers(&mut self, p: usize) -> Option<usize> {
        let first = self.byte(p);
        if first == b'.' || first == b'?' {
            return self
                .object_identifiers(p)
                .or_else(|| self.assigned_function_name(p))
                .or_else(|| self.property_name(p));
        }
        if !NAME_START.has(first) {
            return None;
        }
        let end = self.ident(p)?;
        let ws_end = self.ws(end);
        let after = self.byte(ws_end);
        if after == b'.' || after == b'?' {
            let dot = if after == b'?' { ws_end + 1 } else { ws_end };
            if self.byte(dot) == b'.' {
                let member_at = self.ws(dot + 1);
                let proto_end = member_at + "prototype".len();
                if self.starts(member_at, "prototype")
                    && self.boundary(proto_end)
                    && self.byte(proto_end) != b'$'
                {
                    return self.token_rule(p, end, S::SupportClass);
                }
                if self.hash_ident(member_at).is_some() {
                    let scope = if self.constant_name(p) == Some(end) {
                        S::VariableOtherConstantObject
                    } else {
                        S::VariableOtherObject
                    };
                    return self.token_rule(p, end, scope);
                }
            }
        } else if after == b'=' && self.function_value_ahead(self.ws(ws_end + 1)) {
            self.token(p, end, &[S::EntityNameFunction]);
            return Some(end);
        }
        let scope = if (first >= 0x80 || first.is_ascii_uppercase())
            && self.constant_name(p) == Some(end)
        {
            S::VariableOtherConstant
        } else {
            S::VariableOtherReadwrite
        };
        self.token_rule(p, end, scope)
    }

    /// The names that start a member chain: `Name.prototype`, and a property
    /// followed by another, `.property.` or `?.property.`.
    pub(crate) fn object_identifiers(&mut self, p: usize) -> Option<usize> {
        if let Some(e) = self.ident(p) {
            let j = self.ws(e);
            let q = if self.byte(j) == b'?' { j + 1 } else { j };
            if self.byte(q) == b'.' {
                let k = self.ws(q + 1);
                if self.starts(k, "prototype")
                    && self.boundary(k + "prototype".len())
                    && self.byte(k + "prototype".len()) != b'$'
                {
                    return self.token_rule(p, e, S::SupportClass);
                }
            }
        }
        if let Some(a) = self.accessor_at(p) {
            let k = self.ws(a);
            let (name_end, scope) = match self.hash_constant_name(k) {
                Some(e) => (e, S::VariableOtherConstantObjectProperty),
                None => match self.hash_ident(k) {
                    Some(e) => (e, S::VariableOtherObjectProperty),
                    None => return self.object_head(p),
                },
            };
            if self.member_ahead(name_end) {
                self.token(p, a, &[Self::accessor_scope(p, a)]);
                self.capture(Rule::Top, k, name_end, &[scope]);
                return Some(name_end);
            }
            return None;
        }
        self.object_head(p)
    }

    /// `Name` or `NAME` followed by `.member`.
    fn object_head(&mut self, p: usize) -> Option<usize> {
        let (e, scope) = match self.constant_name(p) {
            Some(e) if self.member_ahead(e) => (e, S::VariableOtherConstantObject),
            _ => {
                let e = self.ident(p)?;
                (e, S::VariableOtherObject)
            }
        };
        self.member_ahead(e).then(|| self.token_rule(p, e, scope))?
    }

    /// `name = function` and similar: a name the grammar scopes as a function.
    ///
    /// The regex is `\s*=\s*FUNCTION`.
    fn assigned_function_name(&mut self, p: usize) -> Option<usize> {
        let (start, accessor) = self
            .accessor_at(p)
            .map_or((p, None), |a| (self.ws(a), Some(a)));
        let e = self.ident(start)?;
        let j = self.ws(e);
        if self.byte(j) != b'=' {
            return None;
        }
        if !self.function_value_ahead(self.ws(j + 1)) {
            return None;
        }
        if let Some(a) = accessor {
            self.token(p, a, &[Self::accessor_scope(p, a)]);
            self.capture(Rule::Top, start, e, &[S::EntityNameFunction]);
        } else {
            self.token(start, e, &[S::EntityNameFunction]);
        }
        Some(e)
    }

    /// `.name`: a property.
    fn property_name(&mut self, p: usize) -> Option<usize> {
        let a = self.accessor_at(p)?;
        let k = self.ws(a);
        let (e, scope) = match self.hash_constant_name(k) {
            Some(e) => (e, S::VariableOtherConstantProperty),
            None => (self.hash_ident(k)?, S::VariableOtherProperty),
        };
        self.token(p, a, &[Self::accessor_scope(p, a)]);
        self.capture(Rule::Top, k, e, &[scope]);
        Some(e)
    }

    /// `.` or `?.` (not before a digit) at `i`: the end of the accessor.
    #[inline]
    pub(crate) fn accessor_at(&self, i: usize) -> Option<usize> {
        match self.byte(i) {
            b'.' => Some(i + 1),
            b'?' if self.byte(i + 1) == b'.' && !self.digit_after_ws(i + 2) => Some(i + 2),
            _ => None,
        }
    }

    /// The `(?!\s*\d)` that follows `?.`, as a positive test.
    fn digit_after_ws(&self, i: usize) -> bool {
        self.byte(self.ws(i)).is_ascii_digit()
    }

    /// The scope of an accessor token of width `end - at`.
    #[inline]
    pub(crate) fn accessor_scope(at: usize, end: usize) -> S {
        if end - at == 1 {
            S::PunctuationAccessor
        } else {
            S::PunctuationAccessorOptional
        }
    }

    /// `#?` and a [`Lexer::constant_name`]: its end.
    #[inline]
    pub(crate) fn hash_constant_name(&self, i: usize) -> Option<usize> {
        let j = if self.byte(i) == b'#' { i + 1 } else { i };
        self.constant_name(j)
    }

    /// `\p{upper}[$_\d[:upper:]]*` not followed by a name character: its end.
    #[inline]
    pub(crate) fn constant_name(&self, i: usize) -> Option<usize> {
        let &first = self.bytes.get(i)?;
        if first < 0x80 {
            if !first.is_ascii_uppercase() {
                return None;
            }
            let mut j = i + 1;
            while let Some(&b) = self.bytes.get(j) {
                if b < 0x80 {
                    if b == b'$' || b == b'_' || b.is_ascii_digit() || b.is_ascii_uppercase() {
                        j += 1;
                    } else {
                        self.spend(j - i);
                        return (!ASCII_NAME_CHAR.has(b)).then_some(j);
                    }
                } else {
                    return self.constant_name_utf8(i, j);
                }
            }
            self.spend(j - i);
            return Some(j);
        }
        self.constant_name_utf8(i, i)
    }

    /// Cold non-ASCII path for [`Lexer::constant_name`].
    #[cold]
    #[inline(never)]
    fn constant_name_utf8(&self, i: usize, mut j: usize) -> Option<usize> {
        if j == i {
            let first = self.char_at(j)?;
            if !first.is_uppercase() {
                return None;
            }
            j += first.len_utf8();
        }
        while let Some(c) = self.char_at(j) {
            if c == '$' || c == '_' || c.is_ascii_digit() || c.is_uppercase() {
                j += c.len_utf8();
            } else {
                break;
            }
        }
        self.spend(j - i);
        (!self.alnum_at(j)).then_some(j)
    }

    /// `\s*\??\.\s*#?ID` at `i`.
    pub(crate) fn member_ahead(&self, i: usize) -> bool {
        let mut j = self.ws(i);
        if self.byte(j) == b'?' {
            j += 1;
        }
        self.byte(j) == b'.' && self.hash_ident(self.ws(j + 1)).is_some()
    }
}
