//! The rule groups of the grammar, and which contexts use which, in order.

use super::lexer::{IDENT_LOWER, IDENT_UPPER, Lexer};
use super::numbers::is_numeric;
use super::operators;
use super::scope::S;
use super::state::Rule;
use crate::classes::is_ascii_word;

/// Whether `word` is a `macro_rules!` fragment specifier.
#[inline]
fn is_specifier(word: &[u8]) -> bool {
    matches!(
        word,
        b"block"
            | b"expr"
            | b"expr_2021"
            | b"ident"
            | b"item"
            | b"lifetime"
            | b"literal"
            | b"meta"
            | b"pat"
            | b"pat_param"
            | b"path"
            | b"stmt"
            | b"tt"
            | b"ty"
            | b"vis"
    )
}

/// Where in a word a byte stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WordPlace {
    /// No word character is before it.
    Start,
    /// A word character is before it.
    Inside,
}

impl Lexer<'_> {
    /// Dispatches an ASCII word byte `b` at `p` in `rule`'s grammar priority
    /// order, reusing [`Lexer::scan_word`]'s single pass.
    #[inline]
    pub(crate) fn dispatch_word(&mut self, rule: Rule, p: usize, b: u8) -> Option<usize> {
        let place = if self.word_start(p) { WordPlace::Start } else { WordPlace::Inside };
        let next = self.at(self.ident_end);
        match rule {
            Rule::Top => self.dispatch_top_word(p, b, place, next),
            Rule::FunctionDefinition | Rule::Call => self.dispatch_call_word(p, b, place, next),
            Rule::Generic => self
                .word_keyword(p, b, place)
                .or_else(|| self.language_variable(p, b, place))
                .or_else(|| self.types_word(p, b, place))
                .or_else(|| self.variable_word(p, b, place)),
            Rule::AngleSquare => self
                .gtypes(p, b, place)
                .or_else(|| self.language_variable(p, b, place))
                .or_else(|| self.types_word(p, b, place)),
            Rule::Attribute => self
                .word_keyword(p, b, place)
                .or_else(|| self.word_string(p, b))
                .or_else(|| self.gtypes(p, b, place))
                .or_else(|| self.types_word(p, b, place)),
            Rule::Use => self
                .word_keyword(p, b, place)
                .or_else(|| self.namespace(p, next))
                .or_else(|| self.types_word(p, b, place))
                .or_else(|| self.language_variable(p, b, place)),
            Rule::Import => self.word_keyword(p, b, place),
            Rule::String | Rule::Raw | Rule::Char | Rule::Block | Rule::Doc => None,
        }
    }

    #[inline]
    fn dispatch_top_word(&mut self, p: usize, b: u8, place: WordPlace, next: u8) -> Option<usize> {
        if matches!(b, b'm' | b'e' | b'u')
            && let Some(end) = self.top_rules(p, b)
        {
            return Some(end);
        }
        if place == WordPlace::Start
            && let Some(end) = self
                .language_variable(p, b, WordPlace::Start)
                .or_else(|| self.constants_word(p, b))
                .or_else(|| self.gtypes(p, b, WordPlace::Start))
        {
            return Some(end);
        }
        self.functions_word(p, b, place, next)
            .or_else(|| self.types_word(p, b, place))
            .or_else(|| self.word_keyword(p, b, place))
            .or_else(|| self.macro_call(p, b, next))
            .or_else(|| self.namespace(p, next))
            .or_else(|| self.word_string(p, b))
            .or_else(|| self.variable_word(p, b, place))
    }

    #[inline]
    fn dispatch_call_word(&mut self, p: usize, b: u8, place: WordPlace, next: u8) -> Option<usize> {
        if place == WordPlace::Start
            && let Some(end) = self
                .word_keyword(p, b, WordPlace::Start)
                .or_else(|| self.language_variable(p, b, WordPlace::Start))
                .or_else(|| self.constants_word(p, b))
                .or_else(|| self.gtypes(p, b, WordPlace::Start))
        {
            return Some(end);
        }
        self.functions_word(p, b, place, next)
            .or_else(|| self.macro_call(p, b, next))
            .or_else(|| self.namespace(p, next))
            .or_else(|| self.word_string(p, b))
            .or_else(|| self.types_word(p, b, place))
            .or_else(|| self.variable_word(p, b, place))
    }

    #[inline]
    fn word_keyword(&mut self, p: usize, b: u8, place: WordPlace) -> Option<usize> {
        if place == WordPlace::Inside || !b.is_ascii_lowercase() {
            return None;
        }
        let leaf = operators::keyword(self.s.get(p..self.word_end).unwrap_or_default())?;
        self.gap(p);
        self.tok(self.word_end, leaf);
        Some(self.word_end)
    }

    #[inline]
    fn word_string(&mut self, p: usize, b: u8) -> Option<usize> {
        if matches!(b, b'b' | b'r') && matches!(self.at(p + 1), b'"' | b'\'' | b'#' | b'r') {
            self.string_start(p, b)
        } else {
            None
        }
    }

    // Top-level only rules.

    pub(crate) fn top_rules(&mut self, p: usize, b: u8) -> Option<usize> {
        match b {
            b'<' if self.at(p + 1) == b'[' => {
                self.gap(p);
                if !self.push(Rule::AngleSquare) {
                    return None;
                }
                self.tok(p + 1, &[S::Angle]);
                self.tok(p + 2, &[S::Square]);
                Some(p + 2)
            }
            b'$' => self.metavariable(p),
            b'm' => self.macro_rules(p).or_else(|| self.module(p)),
            b'e' => self.extern_crate(p),
            b'u' => self.use_declaration(p),
            _ => None,
        }
    }

    fn metavariable(&mut self, p: usize) -> Option<usize> {
        let c = self.at(p + 1);
        let (rule, name_scope, name_end) = if self.starts_with(p + 1, b"crate") {
            (S::MetaMetavarType, S::KwCrate, p + 6)
        } else if c.is_ascii_uppercase() {
            (S::MetaMetavarType, S::EntTypeMetavar, self.word_run(p + 2))
        } else if c.is_ascii_lowercase() {
            (S::MetaMetavar, S::VarMetaName, self.word_run(p + 2))
        } else {
            return None;
        };
        let colon = self.blanks(name_end);
        let spec = (self.at(colon) == b':').then(|| {
            let start = self.blanks(colon + 1);
            (start, self.word_run(start))
        });
        let spec =
            spec.filter(|&(start, end)| is_specifier(self.s.get(start..end).unwrap_or_default()));
        self.gap(p);
        self.tok(p + 1, &[rule, S::OpMacroDollar]);
        self.tok(name_end, &[rule, name_scope]);
        match spec {
            Some((start, end)) => {
                self.tok(colon, &[rule]);
                self.tok(colon + 1, &[rule, S::OpKeyValue]);
                self.tok(start, &[rule]);
                self.tok(end, &[rule, S::VarMetaSpec]);
                Some(end)
            }
            None => Some(name_end),
        }
    }

    fn macro_rules(&mut self, p: usize) -> Option<usize> {
        if !self.word_start(p) || !self.starts_with(p, b"macro_rules!") {
            return None;
        }
        let name = self.blanks(p + 12);
        if name == p + 12 {
            return None;
        }
        let lower = |b: u8| matches!(b, b'0'..=b'9' | b'_' | b'a'..=b'z');
        let (name_end, scope) = if lower(self.at(name)) {
            (self.skip(name, lower), S::EntMacroFn)
        } else if self.at(name).is_ascii_uppercase() {
            (self.skip(name + 1, lower), S::EntMacroType)
        } else {
            return None;
        };
        let brace = self.blanks(name_end);
        if brace == name_end || self.at(brace) != b'{' {
            return None;
        }
        let rule = S::MetaMacroRules;
        self.gap(p);
        self.tok(p + 12, &[rule, S::EntMacroRulesFn]);
        self.tok(name, &[rule]);
        self.tok(name_end, &[rule, scope]);
        self.tok(brace, &[rule]);
        self.tok(brace + 1, &[rule, S::Curly]);
        Some(brace + 1)
    }

    fn module(&mut self, p: usize) -> Option<usize> {
        if !self.starts_with(p, b"mod") {
            return None;
        }
        let name = self.blanks(p + 3);
        if name == p + 3 {
            return None;
        }
        let start = if self.raw_prefix(name) { name + 2 } else { name };
        if !self.at(start).is_ascii_lowercase() {
            return None;
        }
        let end = self.skip(start, is_ascii_word);
        self.gap(p);
        self.tok(p + 3, &[S::StorageType]);
        self.tok(name, &[]);
        self.tok(end, &[S::EntModule]);
        Some(end)
    }

    fn extern_crate(&mut self, p: usize) -> Option<usize> {
        if !self.word_start(p) || !self.starts_with(p, b"extern") {
            return None;
        }
        let krate = self.blanks(p + 6);
        if krate == p + 6 || !self.starts_with(krate, b"crate") {
            return None;
        }
        self.gap(p);
        if !self.push(Rule::Import) {
            return None;
        }
        self.tok(p + 6, &[S::StorageType]);
        self.tok(krate, &[]);
        self.tok(krate + 5, &[S::KwCrate]);
        Some(krate + 5)
    }

    fn use_declaration(&mut self, p: usize) -> Option<usize> {
        if !self.word_start(p) || !self.starts_with(p, b"use") {
            return None;
        }
        if p + 3 < self.s.len() && self.blanks(p + 3) == p + 3 {
            return None;
        }
        self.gap(p);
        if !self.push(Rule::Use) {
            return None;
        }
        self.tok(p + 3, &[S::KwOther]);
        Some(p + 3)
    }

    // Identifiers.

    /// `r#` not followed by `crate`, `self`, `Self` or `super`.
    fn raw_prefix(&self, i: usize) -> bool {
        self.starts_with(i, b"r#")
            && ![&b"crate"[..], b"self", b"Self", b"super"]
                .iter()
                .any(|keyword| self.starts_with(i + 2, keyword))
    }

    /// The end of `(r#)?[0-9A-Za-z_]+` at `i`.
    fn ident_at(&self, i: usize) -> Option<usize> {
        if self.raw_prefix(i) {
            let end = self.skip(i + 2, is_ascii_word);
            if end > i + 2 {
                return Some(end);
            }
        }
        let end = self.skip(i, is_ascii_word);
        (end > i).then_some(end)
    }

    #[inline]
    fn language_variable(&mut self, p: usize, b: u8, place: WordPlace) -> Option<usize> {
        if place == WordPlace::Inside
            || !matches!(b, b's' | b'S')
            || !matches!(self.word_end - p, 4 | 5)
        {
            return None;
        }
        let scope = match self.s.get(p..self.word_end).unwrap_or_default() {
            b"self" | b"Self" => S::VarSelf,
            b"super" => S::VarSuper,
            _ => return None,
        };
        self.gap(p);
        self.tok(self.word_end, &[scope]);
        Some(self.word_end)
    }

    #[inline]
    fn gtypes(&mut self, p: usize, b: u8, place: WordPlace) -> Option<usize> {
        if place == WordPlace::Inside
            || !matches!(b, b'S' | b'N' | b'O' | b'E')
            || self.word_end - p > 4
        {
            return None;
        }
        let scope = match self.s.get(p..self.word_end).unwrap_or_default() {
            b"Some" | b"None" => S::TypeOption,
            b"Ok" | b"Err" => S::TypeResult,
            _ => return None,
        };
        self.gap(p);
        self.tok(self.word_end, &[scope]);
        Some(self.word_end)
    }

    #[inline]
    fn variable_word(&mut self, p: usize, b: u8, place: WordPlace) -> Option<usize> {
        if place == WordPlace::Inside {
            return None;
        }
        if p > 0 && self.at(p - 1) == b'.' && !(p > 1 && self.at(p - 2) == b'.') {
            return None;
        }
        let end = if b == b'r' && self.at(p + 1) == b'#' && self.raw_prefix(p) {
            let lower = |c: u8| matches!(c, b'0'..=b'9' | b'_' | b'a'..=b'z');
            let e = self.skip(p + 2, lower);
            if e > p + 2 && self.boundary(e) {
                e
            } else if self.ident_flags & IDENT_UPPER == 0 && self.word_end == self.ident_end {
                self.ident_end
            } else {
                return None;
            }
        } else if self.ident_flags & IDENT_UPPER == 0 && self.word_end == self.ident_end {
            self.ident_end
        } else {
            return None;
        };
        self.gap(p);
        self.tok(end, &[S::VarOther]);
        Some(end)
    }

    pub(crate) fn lifetime(&mut self, p: usize, b: u8) -> Option<usize> {
        let quote = match b {
            b'\'' => p,
            b'&' => p + 1,
            _ => return None,
        };
        if self.at(quote) != b'\''
            || !(self.at(quote + 1).is_ascii_alphabetic() || self.at(quote + 1) == b'_')
        {
            return None;
        }
        let end = self.skip(quote + 1, is_ascii_word);
        if self.at(end) == b'\'' || !self.boundary(end) {
            return None;
        }
        self.gap(p);
        if quote > p {
            self.tok(quote, &[S::OpBorrow]);
        }
        self.tok(quote + 1, &[S::LifetimePunct]);
        self.tok(end, &[S::LifetimeName]);
        Some(end)
    }

    #[inline]
    fn macro_call(&mut self, p: usize, b: u8, next: u8) -> Option<usize> {
        if next != b'!' || b.is_ascii_digit() {
            return None;
        }
        let scope = if b.is_ascii_uppercase() { S::EntMacroType } else { S::EntMacroFn };
        self.gap(p);
        self.tok(self.ident_end + 1, &[S::MetaMacro, scope]);
        Some(self.ident_end + 1)
    }

    #[inline]
    fn namespace(&mut self, p: usize, next: u8) -> Option<usize> {
        if next != b':' || self.at(self.ident_end + 1) != b':' {
            return None;
        }
        if p > 0 && is_ascii_word(self.at(p - 1)) {
            return None;
        }
        let end = self.ident_end;
        let name = self.s.get(p..end).unwrap_or_default();
        if name.ends_with(b"self") || name.ends_with(b"super") {
            return None;
        }
        self.gap(p);
        self.tok(end, &[S::EntNamespace]);
        self.tok(end + 2, &[S::OpNamespace]);
        Some(end + 2)
    }

    pub(crate) fn punctuation(&mut self, p: usize, b: u8) -> Option<usize> {
        let scope = match b {
            b',' => S::Comma,
            b'{' | b'}' => S::Curly,
            b'(' | b')' => S::Round,
            b';' => S::Semi,
            b'[' | b']' => S::Square,
            b'<' | b'>' if p == 0 || self.at(p - 1) != b'=' => S::Angle,
            _ => return None,
        };
        self.gap(p);
        self.tok(p + 1, &[scope]);
        Some(p + 1)
    }

    pub(crate) fn attribute(&mut self, p: usize, b: u8) -> Option<usize> {
        if b != b'#' {
            return None;
        }
        let bang = usize::from(self.at(p + 1) == b'!');
        if self.at(p + 1 + bang) != b'[' {
            return None;
        }
        self.gap(p);
        if !self.push(Rule::Attribute) {
            return None;
        }
        self.tok(p + 1, &[S::PunctDefAttr]);
        self.tok(p + 1 + bang, &[]);
        self.tok(p + 2 + bang, &[S::AttrBracket]);
        Some(p + 2 + bang)
    }

    // Constants and numbers.

    #[inline]
    fn constants_word(&mut self, p: usize, b: u8) -> Option<usize> {
        if b.is_ascii_digit() {
            return self.decimal(p).or_else(|| self.radix(p));
        }
        if b.is_ascii_uppercase() {
            if self.at(p + 1).is_ascii_uppercase()
                && self.ident_flags & IDENT_LOWER == 0
                && self.word_end == self.ident_end
            {
                let end = self.ident_end;
                self.gap(p);
                self.tok(end, &[S::ConstCaps]);
                return Some(end);
            }
            return None;
        }
        if b == b'c' && self.word_is(p, b"const") {
            let name = self.blanks(p + 5);
            if name > p + 5 && self.at(name).is_ascii_uppercase() {
                let end = self.skip(name, is_ascii_word);
                if self.boundary(end) {
                    self.gap(p);
                    self.tok(p + 5, &[S::StorageType]);
                    self.tok(name, &[]);
                    self.tok(end, &[S::ConstCaps]);
                    return Some(end);
                }
            }
            return None;
        }
        if (b == b't' && self.word_is(p, b"true")) || (b == b'f' && self.word_is(p, b"false")) {
            self.gap(p);
            self.tok(self.word_end, &[S::LangBool]);
            return Some(self.word_end);
        }
        None
    }

    // Functions.

    #[inline]
    fn functions_word(&mut self, p: usize, b: u8, place: WordPlace, next: u8) -> Option<usize> {
        if place == WordPlace::Start {
            if b == b'p' && self.word_is(p, b"pub") {
                self.gap(p);
                self.tok(p + 3, &[S::StorageVis]);
                return Some(p + 3);
            }
            if b == b'f' && self.word_is(p, b"fn") {
                let name = self.blanks(p + 2);
                if name > p + 2
                    && let Some(end) = self.ident_at(name)
                    && matches!(self.at(end), b'(' | b'<')
                {
                    self.gap(p);
                    if self.push(Rule::FunctionDefinition) {
                        let open = if self.at(end) == b'(' { S::Round } else { S::Angle };
                        self.tok(p + 2, &[S::KwFn]);
                        self.tok(name, &[]);
                        self.tok(end, &[S::EntFunction]);
                        self.tok(end + 1, &[open]);
                        return Some(end + 1);
                    }
                }
            }
        }
        let end = if b == b'r' && self.at(p + 1) == b'#' {
            self.ident_at(p)?
        } else {
            if !matches!(next, b'(' | b':') {
                return None;
            }
            self.ident_end
        };
        let call = self.at(end) == b'(';
        let turbofish = !call && self.starts_with(end, b"::<") && self.call_ahead(end + 3);
        if !call && !turbofish {
            return None;
        }
        self.gap(p);
        if !self.push(Rule::Call) {
            return None;
        }
        self.tok(end, &[S::EntFunction]);
        if call {
            self.tok(end + 1, &[S::Round]);
            return Some(end + 1);
        }
        Some(end)
    }

    // Types.

    #[inline]
    fn types_word(&mut self, p: usize, b: u8, place: WordPlace) -> Option<usize> {
        if matches!(b, b'f' | b'i' | b'u')
            && (p == 0 || !self.at(p - 1).is_ascii_alphabetic())
            && is_numeric(self.s.get(p..self.word_end).unwrap_or_default())
        {
            self.gap(p);
            self.tok(self.word_end, &[S::TypeNumeric]);
            return Some(self.word_end);
        }
        if place == WordPlace::Inside {
            return None;
        }
        if b.is_ascii_uppercase() || (b == b'_' && self.at(p + 1).is_ascii_uppercase()) {
            let end = self.ident_end;
            if self.word_end == end {
                if self.at(end) == b'<' {
                    self.gap(p);
                    if !self.push(Rule::Generic) {
                        return None;
                    }
                    self.tok(end, &[S::EntType]);
                    self.tok(end + 1, &[S::Angle]);
                    return Some(end + 1);
                }
                if self.at(end) != b'!' {
                    self.gap(p);
                    self.tok(end, &[S::EntType]);
                    return Some(end);
                }
            }
            return None;
        }
        let word = self.s.get(p..self.word_end).unwrap_or_default();
        if word.len() > 6 || !matches!(b, b'b' | b'c' | b'e' | b's' | b't') {
            return None;
        }
        if matches!(word, b"bool" | b"char" | b"str") {
            self.gap(p);
            self.tok(self.word_end, &[S::EntTypePrimitive]);
            return Some(self.word_end);
        }
        let declaration = match word {
            b"trait" => Some((S::KwDeclTrait, S::EntTypeTrait)),
            b"struct" => Some((S::KwDeclStruct, S::EntTypeStruct)),
            b"enum" => Some((S::KwDeclEnum, S::EntTypeEnum)),
            b"type" => Some((S::KwDeclType, S::EntTypeDecl)),
            _ => None,
        };
        if let Some((keyword, name_scope)) = declaration {
            let name = self.blanks(self.word_end);
            let n = name + usize::from(self.at(name) == b'_');
            if name > self.word_end && self.at(n).is_ascii_uppercase() {
                let end = self.skip(n, is_ascii_word);
                if self.boundary(end) {
                    self.gap(p);
                    self.tok(self.word_end, &[keyword, S::StorageType]);
                    self.tok(name, &[]);
                    self.tok(end, &[name_scope]);
                    return Some(end);
                }
            }
        }
        None
    }
}
