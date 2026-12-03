//! Object literal members, object methods and object-value arrow rules.

use super::super::functions::ParameterStyle;
use super::super::lexer::Lexer;
use super::super::scope::S;
use super::super::state::Rule;
use super::CaptureList;
use crate::classes;

impl<const D: u8> Lexer<'_, D> {
    pub(crate) fn object_member(&mut self, p: usize) -> Option<usize> {
        if let Some(r) = self.comment(p) {
            return Some(r);
        }
        if let Some(r) = self.object_literal_method_declaration(p, Rule::ObjectMethod) {
            return Some(r);
        }
        if self.byte(p) == b'[' {
            return self.open_empty(Rule::ObjectKeyBracket, p);
        }
        if matches!(self.byte(p), b'"' | b'\'' | b'`') {
            return self.open_empty(Rule::ObjectKeyString, p);
        }
        if self.number_end(p).is_some() {
            return self.open_empty(Rule::ObjectKeyNumber, p);
        }
        if matches!(self.prev_char(p), Some(']' | '"' | '\'' | '`')) {
            let j = self.ws(p);
            if matches!(self.byte(j), b'(' | b'<') && !self.full() {
                return self.open_empty(Rule::ObjectMethodAfterKey, p);
            }
        }
        if let Some(r) = self.object_member_key(p) {
            return Some(r);
        }
        if self.starts(p, "...") {
            return self.open_token(Rule::ObjectSpread, p, p + 3, &[S::KeywordOperatorSpread]);
        }
        if let Some(e) = self.ident(p) {
            let j = self.ws(e);
            if matches!(self.byte(j), b',' | b'}')
                || self.eol(j)
                || self.starts(j, "//")
                || self.starts(j, "/*")
            {
                self.flush(p);
                self.capture(Rule::ObjectMember, p, e, &[S::VariableOtherReadwrite]);
                self.finish(Rule::ObjectMember, j);
                return Some(j);
            }
        }
        if let Some(r) = self.object_as(p) {
            return Some(r);
        }
        if let Some(e) = self.ident(p) {
            let j = self.ws(e);
            if self.byte(j) == b'=' && !self.full() {
                return self.open_empty(Rule::ObjectInitializer, p);
            }
        }
        if self.byte(p) == b':' {
            return self.object_value_begin(p);
        }
        self.punctuation_comma(p)
            .or_else(|| self.declaration_block(p))
    }

    /// `B(?:\b(async)\s+)?(?:\b([gs]et)\s+)?(?:(\*)\s*)?(?=…\()`.
    ///
    /// Without the `async` prefix.
    pub(crate) fn object_literal_method_declaration(
        &mut self,
        p: usize,
        rule: Rule,
    ) -> Option<usize> {
        if !self.keyword_before(p) || self.full() {
            return None;
        }
        let mut at = p;
        let mut captures = CaptureList::default();
        if self.starts(at, "async") && self.boundary(at) {
            let e = at + "async".len();
            let k = self.ws(e);
            if k > e {
                captures.push((at, e, S::StorageModifierAsync));
                at = k;
            }
        }
        let mut with_accessor = at;
        let mut accessor_capture = None;
        if (self.starts(at, "get") || self.starts(at, "set")) && self.boundary(at) {
            let e = at + "get".len();
            let k = self.ws(e);
            if k > e {
                accessor_capture = Some((at, e));
                with_accessor = k;
            }
        }
        for (start, acc) in [(with_accessor, accessor_capture), (at, None)] {
            let mut j = start;
            let mut star = None;
            if self.byte(j) == b'*' {
                star = Some((j, j + 1));
                j = self.ws(j + 1);
            }
            if self.named_method_ahead(j) {
                self.flush(p);
                for &(a, b, s) in captures.as_slice() {
                    self.capture(rule, a, b, &[s]);
                }
                if let Some((a, b)) = acc {
                    self.capture(rule, a, b, &[S::StorageTypeProperty]);
                }
                if let Some((a, b)) = star {
                    self.capture(rule, a, b, &[S::KeywordGeneratorAsterisk]);
                }
                self.finish(rule, j);
                self.push(rule);
                return Some(j);
            }
            if acc.is_none() {
                break;
            }
        }
        if !captures.as_slice().is_empty() {
            let j = p;
            if self.named_method_ahead(j) {
                self.flush(p);
                self.finish(rule, j);
                self.push(rule);
                return Some(j);
            }
        }
        None
    }

    /// The key forms before a `:`.
    ///
    /// `(?![$_[:alpha:]])(\d+)\s*(?=comments*:)`, where `\d` takes every
    /// digit Shiki's engine does, such as `٤٢`.
    ///
    /// The value is a function.
    fn object_member_key(&mut self, p: usize) -> Option<usize> {
        let mut e = p;
        while let width @ 1.. = classes::digit_width(self.bytes, e) {
            e += width;
        }
        if e > p {
            let j = self.ws(e);
            if self.byte(self.ws_comments(j)) == b':' {
                self.flush(p);
                self.capture(
                    Rule::ObjectMember,
                    p,
                    e,
                    &[S::MetaObjectLiteralKey, S::ConstantNumericDecimal],
                );
                self.capture(Rule::ObjectMember, e, j, &[S::MetaObjectLiteralKey]);
                return Some(j);
            }
        }
        let e = self.ident(p)?;
        let j = self.ws(e);
        let after = self.ws_comments(j);
        if self.byte(after) != b':' {
            return None;
        }
        let v = self.ws_comments(after + 1);
        if self.function_value_ahead(v) {
            self.flush(p);
            self.capture(
                Rule::ObjectMember,
                p,
                e,
                &[S::MetaObjectLiteralKey, S::EntityNameFunction],
            );
            self.capture(Rule::ObjectMember, e, j, &[S::MetaObjectLiteralKey]);
            return Some(j);
        }
        self.flush(p);
        self.capture(Rule::ObjectMember, p, j, &[S::MetaObjectLiteralKey]);
        Some(j)
    }

    /// `B(as)\s+(const)(?=\s*([,}]|$))` and `as`/`satisfies` types.
    fn object_as(&mut self, p: usize) -> Option<usize> {
        if let Some(e) = self.keyword(p, "as") {
            let j = self.ws(e);
            if j > e {
                if let Some(c) = self.keyword(j, "const") {
                    let k = self.ws(c);
                    if matches!(self.byte(k), b',' | b'}') || self.eol(k) {
                        self.flush(p);
                        self.capture(Rule::ObjectMember, p, e, &[S::KeywordControlAs]);
                        self.capture(Rule::ObjectMember, j, c, &[S::StorageModifier]);
                        return Some(c);
                    }
                }
                if !self.full() {
                    self.flush(p);
                    self.capture(Rule::ObjectAs, p, e, &[S::KeywordControlAs]);
                    self.finish(Rule::ObjectAs, j);
                    self.push(Rule::ObjectAs);
                    return Some(j);
                }
            }
        }
        if let Some(e) = self.keyword(p, "satisfies") {
            let j = self.ws(e);
            if j > e && !self.full() {
                self.flush(p);
                self.capture(Rule::ObjectAs, p, e, &[S::KeywordControlSatisfies]);
                self.finish(Rule::ObjectAs, j);
                self.push(Rule::ObjectAs);
                return Some(j);
            }
        }
        None
    }

    fn object_value_begin(&mut self, p: usize) -> Option<usize> {
        self.open_token(
            Rule::ObjectPropertyValue,
            p,
            p + 1,
            &[S::MetaObjectLiteralKey, S::PunctuationSeparatorKeyValue],
        )
    }

    /// Inside the value of an object member.
    pub(crate) fn object_value_rules(&mut self, p: usize) -> Option<usize> {
        if self.full() {
            return self.possibly_arrow_then_expression(p);
        }
        if let Some(r) = self.object_value_arrow(p) {
            return Some(r);
        }
        self.possibly_arrow_then_expression(p)
    }

    fn possibly_arrow_then_expression(&mut self, p: usize) -> Option<usize> {
        self.possibly_arrow_return_type(p)
            .or_else(|| self.expression(p))
    }

    /// The four forms of arrow parameters at an object value's start.
    ///
    /// `(?<=:)\s*(async)?(?=\s*(<…>)\(\s*(…open…))`.
    ///
    /// `(?<=:)\s*(async)?\s*(\()(?=…open…)`.
    ///
    /// `(?<=:)\s*(async)?(?=\s*<\s*$)`.
    ///
    /// `(?<=>)\s*(\()(?=…open…)`.
    fn object_value_arrow(&mut self, p: usize) -> Option<usize> {
        let prev = self.prev_char(p);
        if prev == Some(':') {
            let j = self.ws(p);
            let both = [j + "async".len(), j];
            let ends = if self.starts(j, "async") {
                &both[..]
            } else {
                &both[1..]
            };
            for &e in ends {
                let k = self.ws(e);
                if self.byte(k) == b'<'
                    && self
                        .arrow_type_parameters(k)
                        .is_some_and(|t| self.byte(t) == b'(')
                    && self.paren_open_ahead(k)
                {
                    self.flush(p);
                    if e > j {
                        self.capture(Rule::Top, j, e, &[S::StorageModifierAsync]);
                    }
                    self.push(Rule::ObjectArrowGeneric);
                    return Some(e);
                }
            }
            for &e in ends {
                let k = self.ws(e);
                if self.byte(k) == b'(' && self.paren_open_after(k + 1) {
                    self.flush(p);
                    if e > j {
                        self.capture(Rule::Top, j, e, &[S::StorageModifierAsync]);
                    }
                    self.capture(Rule::ObjectArrowParen, k, k + 1, &[S::MetaBraceRound]);
                    self.push(Rule::ObjectArrowParen);
                    return Some(k + 1);
                }
            }
            for &e in ends {
                let k = self.ws(e);
                if self.byte(k) == b'<' && self.eol(self.ws(k + 1)) {
                    self.flush(p);
                    if e > j {
                        self.capture(Rule::Top, j, e, &[S::StorageModifierAsync]);
                    }
                    self.push(Rule::ObjectArrowOpen);
                    return Some(e);
                }
            }
        }
        if prev == Some('>') {
            let k = self.ws(p);
            if self.byte(k) == b'(' && self.paren_open_after(k + 1) && !self.full() {
                self.flush(p);
                self.capture(Rule::ObjectArrowParen, k, k + 1, &[S::MetaBraceRound]);
                self.push(Rule::ObjectArrowParen);
                return Some(k + 1);
            }
        }
        None
    }

    /// The text after a `(`: `\s*(([\[{]\s*)?$|…destructured…)`.
    fn paren_open_after(&self, i: usize) -> bool {
        let m = self.ws(i);
        if self.eol(m) {
            return true;
        }
        if matches!(self.byte(m), b'[' | b'{') && self.eol(self.ws(m + 1)) {
            return true;
        }
        match self.byte(m) {
            b'{' => self
                .balanced(m, b'{', b'}')
                .is_some_and(|e| self.parameter_default_tail(e, b'{')),
            b'[' => self
                .balanced(m, b'[', b']')
                .is_some_and(|e| self.parameter_default_tail(e, b'[')),
            _ => false,
        }
    }

    pub(crate) fn object_arrow_generic_rules(&mut self, p: usize) -> Option<usize> {
        if let Some(r) = self.type_parameters(p) {
            return Some(r);
        }
        if self.byte(p) == b'(' {
            return self.open_token(Rule::ObjectArrowParen, p, p + 1, &[S::MetaBraceRound]);
        }
        None
    }

    /// Inside parentheses that may hold arrow parameters.
    pub(crate) fn expression_inside_possibly_arrow_parens(&mut self, p: usize) -> Option<usize> {
        if let Some(r) = self.expression_without_identifiers(p) {
            return Some(r);
        }
        if let Some(r) = self.comment(p) {
            return Some(r);
        }
        if let Some(r) = self.string(p) {
            return Some(r);
        }
        if let Some(r) = self.decorator(p) {
            return Some(r);
        }
        if let Some(r) = self.destructuring_parameter(p) {
            return Some(r);
        }
        if let Some(e) = self.keyword_of(
            p,
            &["override", "public", "protected", "private", "readonly"],
        ) {
            let j = self.ws(e);
            if j > e
                && ["override", "public", "protected", "private", "readonly"]
                    .iter()
                    .any(|w| self.starts(j, w))
            {
                self.token_rule(p, e, S::StorageModifier);
                return Some(j);
            }
        }
        if let Some(r) = self.parameter_like(p, ParameterStyle::ExpressionParameter) {
            return Some(r);
        }
        self.type_annotation(p)
            .or_else(|| self.variable_initializer(p))
            .or_else(|| {
                (self.byte(p) == b',')
                    .then(|| self.token_rule(p, p + 1, S::PunctuationSeparatorParameter))?
            })
            .or_else(|| self.identifiers(p))
            .or_else(|| self.expression_punctuation(p))
    }
}
