//! Built-in support objects, identifiers, member accessors, and constant names.

use super::bytes::{ASCII_NAME_CHAR, NAME_START};
use super::lexer::Lexer;
use super::scope::S;
use super::state::Rule;

impl<const D: u8> Lexer<'_, D> {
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
