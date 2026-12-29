//! Indexers, mapped-type indexers and fields of classes and interfaces.

use crate::typescript::{lexer::Lexer, scope::S, state::Rule};

impl<const D: u8> Lexer<'_, D> {
    /// `(?:B(readonly)\s*)?\s*(\[)\s*(ID)\s*(?=:)`.
    #[expect(
        clippy::many_single_char_names,
        reason = "`p` is the rule's start, `e` a part's end, and `j` and `k` the cursor"
    )]
    pub(crate) fn indexer_declaration(&mut self, p: usize) -> Option<usize> {
        (!self.full()).then_some(())?;
        let mut j = p;
        let mut readonly = None;
        if self.keyword(p, "readonly").is_some() {
            let e = p + 8;
            readonly = Some((p, e));
            j = e;
        }
        let o = self.ws(j);
        let n0 = (self.byte(o) == b'[').then(|| self.ws(o + 1))?;
        let n = self.ident(n0)?;
        let c = self.ws(n);
        (self.byte(c) == b':').then(|| {
            self.flush(p);
            if let Some((a, b)) = readonly {
                self.capture(Rule::Indexer, a, b, &[S::StorageModifier]);
            }
            self.capture(Rule::Indexer, o, o + 1, &[S::MetaBraceSquare]);
            self.capture(Rule::Indexer, n0, n, &[S::VariableParameter]);
            self.finish(Rule::Indexer, c);
            self.push(Rule::Indexer);
            c
        })
    }

    /// `(?:B([-+])?(readonly)\s*)?\s*(\[)\s*(ID)\s+(in)\s+`.
    #[expect(
        clippy::many_single_char_names,
        reason = "`p` is the rule's start, `e` a part's end, and `j` and `k` the cursor"
    )]
    pub(crate) fn indexer_mapped_type_declaration(&mut self, p: usize) -> Option<usize> {
        if self.full() {
            return None;
        }
        let mut j = p;
        let mut sign = None;
        let mut readonly = None;
        if self.keyword_before(p) {
            let mut k = p;
            if matches!(self.byte(k), b'-' | b'+') {
                sign = Some((k, k + 1));
                k += 1;
            }
            if self.starts(k, "readonly") {
                let e = k + "readonly".len();
                let w = self.ws(e);
                readonly = Some((k, e));
                j = w;
            } else {
                sign = None;
            }
        }
        let attempt = |this: &mut Self,
                       start: usize,
                       sign: Option<(usize, usize)>,
                       readonly: Option<(usize, usize)>| {
            let o = this.ws(start);
            let n0 = (this.byte(o) == b'[').then(|| this.ws(o + 1))?;
            let n = this.ident(n0)?;
            let w = this.ws(n);
            let after = (w > n && this.starts(w, "in"))
                .then(|| this.ws(w + 2))
                .filter(|&after| after > w + 2)?;
            this.flush(p);
            if let Some((a, b)) = sign {
                this.capture(Rule::IndexerMapped, a, b, &[S::KeywordOperatorTypeModifier]);
            }
            if let Some((a, b)) = readonly {
                this.capture(Rule::IndexerMapped, a, b, &[S::StorageModifier]);
            }
            this.capture(Rule::IndexerMapped, o, o + 1, &[S::MetaBraceSquare]);
            this.capture(Rule::IndexerMapped, n0, n, &[S::EntityNameType]);
            this.capture(
                Rule::IndexerMapped,
                w,
                w + 2,
                &[S::KeywordOperatorExpressionIn],
            );
            this.finish(Rule::IndexerMapped, after);
            this.push(Rule::IndexerMapped);
            Some(after)
        };
        if readonly.is_some()
            && let Some(r) = attempt(self, j, sign, readonly)
        {
            return Some(r);
        }
        attempt(self, p, None, None)
    }

    /// `(?<!\()(?:B(readonly)\s+)?(?=\s*KEY\s*[?!]?\s*([,:;=}]|$))`.
    pub(crate) fn field_declaration(&mut self, p: usize) -> Option<usize> {
        if self.prev_char(p) == Some('(') || self.full() {
            return None;
        }
        let mut readonly = None;
        let mut j = p;
        if self.keyword_before(p) && self.starts(p, "readonly") {
            let e = p + "readonly".len();
            let k = self.ws(e);
            if k > e && self.field_ahead(k) {
                readonly = Some((p, e));
                j = k;
            }
        }
        if readonly.is_none() && !self.field_ahead(p) {
            return None;
        }
        self.flush(p);
        if let Some((a, b)) = readonly {
            self.capture(Rule::Field, a, b, &[S::StorageModifier]);
        }
        self.finish(Rule::Field, j);
        self.push(Rule::Field);
        Some(j)
    }

    /// `\s*(KEY)\s*(?:(?:(\?)|(!))\s*)?([,:;=}]|$)`, the lookahead of a
    /// field's begin.
    pub(crate) fn field_ahead(&self, i: usize) -> bool {
        self.field_tail(i).is_some_and(|m| {
            matches!(self.byte(m), b',' | b':' | b';' | b'=' | b'}') || self.eol(m)
        })
    }

    /// `\s*(KEY)\s*(?:(?:(\?)|(!))\s*)?`: where the character after a field
    /// key sits.
    /// The begin accepts `}` there, and the end's `^` branch does not.
    /// A line such as `  c }` therefore opens a field at column 0 and closes
    /// it there at once.
    /// `TextMate` then gives the rest of the line to the field and keeps it
    /// open.
    pub(crate) fn field_tail(&self, i: usize) -> Option<usize> {
        let e = self.field_key_end(self.ws(i))?;
        let mut m = self.ws(e);
        if matches!(self.byte(m), b'?' | b'!') {
            m = self.ws(m + 1);
        }
        Some(m)
    }

    /// A field key: a number, `#?` name, string or computed name.
    fn field_key_end(&self, k: usize) -> Option<usize> {
        self.number_end(k)
            .or_else(|| self.hash_ident(k))
            .or_else(|| self.quoted(k))
            .or_else(|| self.computed_key(k))
    }

    pub(crate) fn field_rules(&mut self, p: usize) -> Option<usize> {
        self.variable_initializer(p)
            .or_else(|| self.type_annotation(p))
            .or_else(|| self.string(p))
            .or_else(|| self.array_literal(p))
            .or_else(|| self.numeric_literal(p))
            .or_else(|| self.comment(p))
            .or_else(|| {
                if let Some(e) = self.hash_ident(p) {
                    let mut k = e;
                    let mut optional = None;
                    let mut definite = None;
                    match self.byte(k) {
                        b'?' => {
                            optional = Some(k);
                            k += 1;
                        }
                        b'!' => {
                            definite = Some(k);
                            k += 1;
                        }
                        _ => {}
                    }
                    if self.named_function_ahead(k) {
                        self.flush(p);
                        self.capture(
                            Rule::Top,
                            p,
                            e,
                            &[S::MetaDefinitionProperty, S::EntityNameFunction],
                        );
                        if let Some(at) = optional {
                            self.capture(Rule::Top, at, at + 1, &[S::KeywordOperatorOptional]);
                        }
                        if let Some(at) = definite {
                            self.capture(
                                Rule::Top,
                                at,
                                at + 1,
                                &[S::KeywordOperatorDefiniteassignment],
                            );
                        }
                        Some(k)
                    } else {
                        self.token(
                            p,
                            e,
                            &[S::MetaDefinitionProperty, S::VariableObjectProperty],
                        );
                        Some(e)
                    }
                } else {
                    match self.byte(p) {
                        b'?' => self.token_rule(p, p + 1, S::KeywordOperatorOptional),
                        b'!' => self.token_rule(p, p + 1, S::KeywordOperatorDefiniteassignment),
                        _ => None,
                    }
                }
            })
    }
}
