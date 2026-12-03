//! Members of classes, interfaces, type literals and object literals.

mod fields;
mod objects;

use super::bytes::{ANY, BLANK, Bytes, MEMBER_START, STRING_START};
use super::lexer::Lexer;
use super::scope::S;
use super::state::Rule;

/// The captures of a method's modifiers, kept inline.
/// A prefix contains at most the four modifiers the grammar lists.
/// The lookahead builds one at every word of a class body.
struct CaptureList {
    len: usize,
    entries: [(usize, usize, S); Self::MAX],
}

impl Default for CaptureList {
    fn default() -> Self {
        CaptureList {
            len: 0,
            entries: [(0, 0, S::Source); Self::MAX],
        }
    }
}

impl CaptureList {
    const MAX: usize = 4;

    fn push(&mut self, capture: (usize, usize, S)) {
        if let Some(slot) = self.entries.get_mut(self.len) {
            *slot = capture;
            self.len += 1;
        }
    }

    fn as_slice(&self) -> &[(usize, usize, S)] {
        &self.entries[..self.len]
    }
}

/// The modifiers before a method, as the grammar's prefix spells them.
#[derive(Default)]
struct MethodPrefix {
    captures: CaptureList,
    end: usize,
}

impl<const D: u8> Lexer<'_, D> {
    pub(crate) fn class_body_rules(&mut self, p: usize) -> Option<usize> {
        self.comment(p)
            .or_else(|| self.decorator(p))
            .or_else(|| self.class_colon(p))
            .or_else(|| {
                self.only(
                    "c.method_declaration",
                    MEMBER_START,
                    p,
                    Self::method_declaration,
                )
            })
            .or_else(|| {
                self.only(
                    "c.indexer_declaration",
                    BLANK.with(b'r').with(b'['),
                    p,
                    Self::indexer_declaration,
                )
            })
            .or_else(|| {
                self.only(
                    "c.field_declaration",
                    MEMBER_START,
                    p,
                    Self::field_declaration,
                )
            })
            .or_else(|| self.only("c.string", STRING_START, p, Self::string))
            .or_else(|| {
                self.only(
                    "c.type_annotation",
                    Bytes::of(b":"),
                    p,
                    Self::type_annotation,
                )
            })
            .or_else(|| {
                self.only(
                    "c.variable_initializer",
                    Bytes::of(b"="),
                    p,
                    Self::variable_initializer,
                )
            })
            .or_else(|| {
                self.only(
                    "c.access_modifier",
                    Bytes::of(b"adoprs"),
                    p,
                    Self::access_modifier,
                )
            })
            .or_else(|| {
                self.only(
                    "c.property_accessor",
                    Bytes::of(b"a\x67s"),
                    p,
                    Self::property_accessor,
                )
            })
            .or_else(|| self.only("c.async_modifier", Bytes::of(b"a"), p, Self::async_modifier))
            .or_else(|| {
                self.only(
                    "c.after_operator_block_as_object_literal",
                    BLANK.with(b'{'),
                    p,
                    Self::after_operator_block_as_object_literal,
                )
            })
            .or_else(|| {
                self.only(
                    "c.declaration_block",
                    Bytes::of(b"{"),
                    p,
                    Self::declaration_block,
                )
            })
            .or_else(|| self.only("c.expression", ANY, p, Self::expression))
            .or_else(|| {
                self.only(
                    "c.punctuation_comma",
                    Bytes::of(b","),
                    p,
                    Self::punctuation_comma,
                )
            })
            .or_else(|| {
                self.only(
                    "c.punctuation_semicolon",
                    Bytes::of(b";"),
                    p,
                    Self::punctuation_semicolon,
                )
            })
    }

    /// The white space after a colon in a class body, in a `ClassColon` frame.
    fn class_colon(&mut self, p: usize) -> Option<usize> {
        if self.prev_char(p) != Some(':') || self.full() {
            return None;
        }
        let j = self.ws(p);
        self.flush(p);
        self.finish(Rule::ClassColon, j);
        self.push(Rule::ClassColon);
        Some(j)
    }

    fn access_modifier(&mut self, p: usize) -> Option<usize> {
        let e = self.keyword_of(
            p,
            &[
                "abstract",
                "declare",
                "override",
                "public",
                "protected",
                "private",
                "readonly",
                "static",
            ],
        )?;
        self.token_rule(p, e, S::StorageModifier)
    }

    fn property_accessor(&mut self, p: usize) -> Option<usize> {
        let e = self.keyword_of(p, &["accessor", "get", "set"])?;
        self.token_rule(p, e, S::StorageTypeProperty)
    }

    fn async_modifier(&mut self, p: usize) -> Option<usize> {
        let e = self.keyword(p, "async")?;
        self.token_rule(p, e, S::StorageModifierAsync)
    }

    /// The modifiers before a method, in the order the grammar lists them:
    /// `override`, a visibility, `abstract` and `async`, each followed by
    /// blanks, after the keyword guard at `p`.
    fn method_prefix(&self, p: usize) -> Option<MethodPrefix> {
        if !self.keyword_before(p) {
            return None;
        }
        let mut prefix = MethodPrefix {
            captures: CaptureList::default(),
            end: p,
        };
        let mut at = p;
        let steps: [&[&str]; 4] = [
            &["override"],
            &["public", "private", "protected"],
            &["abstract"],
            &["async"],
        ];
        for (i, words) in steps.iter().enumerate() {
            for word in *words {
                if self.starts(at, word) && self.boundary(at) {
                    let e = at + word.len();
                    let k = self.ws(e);
                    if k > e {
                        let scope = if i == 3 {
                            S::StorageModifierAsync
                        } else {
                            S::StorageModifier
                        };
                        prefix.captures.push((at, e, scope));
                        at = k;
                        break;
                    }
                }
            }
        }
        prefix.end = at;
        Some(prefix)
    }

    /// A method declaration in a class or an interface.
    ///
    /// The grammar's optional groups back off.
    /// The empty prefix is therefore tried when the full one does not lead to
    /// a method.
    pub(crate) fn method_declaration(&mut self, p: usize) -> Option<usize> {
        if self.full() {
            return None;
        }
        let first = self.method_prefix(p)?;
        let empty = MethodPrefix {
            captures: CaptureList::default(),
            end: p,
        };
        for prefix in [&first, &empty] {
            if let Some(r) = self.method_with_prefix(p, prefix) {
                return Some(r);
            }
        }
        None
    }

    /// A method after `prefix`: `constructor`, `new (` or a bare call
    /// signature, or a named method with an optional `get`, `set` and `*`.
    ///
    /// Without `get` or `set` the word is the method's name.
    #[expect(
        clippy::many_single_char_names,
        reason = "`p` is the rule's start, `e` a part's end, and `j` and `k` the cursor"
    )]
    fn method_with_prefix(&mut self, p: usize, prefix: &MethodPrefix) -> Option<usize> {
        let at = prefix.end;
        let k = self.ws(at);
        if self.starts(k, "constructor")
            && self.boundary(k)
            && self.boundary(k + "constructor".len())
            && self.byte(k + "constructor".len()) != b':'
            && self.keyword_after(k + "constructor".len())
        {
            self.flush(p);
            for &(a, b, s) in prefix.captures.as_slice() {
                self.capture(Rule::Method, a, b, &[s]);
            }
            self.capture(Rule::Method, k, k + "constructor".len(), &[S::StorageType]);
            self.push(Rule::Method);
            return Some(k + "constructor".len());
        }
        let mut sig = at;
        let mut new_capture = None;
        let mut star_capture = None;
        if self.starts(k, "new")
            && self.boundary(k)
            && self.boundary(k + "new".len())
            && self.byte(k + "new".len()) != b':'
            && self.keyword_after(k + "new".len())
        {
            new_capture = Some((k, k + "new".len()));
            sig = k + "new".len();
        } else if self.byte(at) == b'*' {
            star_capture = Some((at, at + 1));
            sig = self.ws(at + 1);
        }
        let la = self.ws(sig);
        if self.type_parameters_paren(la).is_some() {
            self.flush(p);
            for &(a, b, s) in prefix.captures.as_slice() {
                self.capture(Rule::Method, a, b, &[s]);
            }
            if let Some((a, b)) = new_capture {
                self.capture(Rule::Method, a, b, &[S::KeywordOperatorNew]);
            }
            if let Some((a, b)) = star_capture {
                self.capture(Rule::Method, a, b, &[S::KeywordGeneratorAsterisk]);
            }
            self.finish(Rule::Method, sig);
            self.push(Rule::Method);
            return Some(sig);
        }
        let mut j = at;
        let mut accessor = None;
        if (self.starts(j, "get") || self.starts(j, "set")) && self.boundary(j) {
            let e = j + "get".len();
            let n = self.ws(e);
            if n > e {
                accessor = Some((j, e));
                j = n;
            }
        }
        let mut star = None;
        if self.byte(j) == b'*' {
            star = Some((j, j + 1));
            j = self.ws(j + 1);
        }
        if self.named_method_ahead(j) {
            self.flush(p);
            for &(a, b, s) in prefix.captures.as_slice() {
                self.capture(Rule::Method, a, b, &[s]);
            }
            if let Some((a, b)) = accessor {
                self.capture(Rule::Method, a, b, &[S::StorageTypeProperty]);
            }
            if let Some((a, b)) = star {
                self.capture(Rule::Method, a, b, &[S::KeywordGeneratorAsterisk]);
            }
            self.finish(Rule::Method, j);
            self.push(Rule::Method);
            return Some(j);
        }
        if accessor.is_some() {
            let mut j = at;
            let mut star = None;
            if self.byte(j) == b'*' {
                star = Some((j, j + 1));
                j = self.ws(j + 1);
            }
            if self.named_method_ahead(j) {
                self.flush(p);
                for &(a, b, s) in prefix.captures.as_slice() {
                    self.capture(Rule::Method, a, b, &[s]);
                }
                if let Some((a, b)) = star {
                    self.capture(Rule::Method, a, b, &[S::KeywordGeneratorAsterisk]);
                }
                self.finish(Rule::Method, j);
                self.push(Rule::Method);
                return Some(j);
            }
        }
        None
    }

    /// `\s*(KEY\s*(\??))\s*(<…>\s*)?\(` at `j`.
    pub(crate) fn named_method_ahead(&self, j: usize) -> bool {
        let k = self.ws(j);
        let Some(e) = self.key_end(k) else {
            return false;
        };
        let mut m = self.ws(e);
        if self.byte(m) == b'?' {
            m += 1;
        }
        let m = self.ws(m);
        self.type_parameters_paren(m).is_some()
    }

    /// `(?=(KEY)\s*(\??)\s*[(<])` begins the name of a method.
    pub(crate) fn method_declaration_name(&mut self, p: usize) -> Option<usize> {
        let e = self.key_end(p)?;
        let mut m = self.ws(e);
        if self.byte(m) == b'?' {
            m = self.ws(m + 1);
        }
        if !matches!(self.byte(m), b'(' | b'<') {
            return None;
        }
        self.open_empty(Rule::MethodName, p)
    }

    pub(crate) fn method_name_rules(&mut self, p: usize) -> Option<usize> {
        if let Some(r) = self.string(p) {
            return Some(r);
        }
        if let Some(r) = self.array_literal(p) {
            return Some(r);
        }
        if let Some(r) = self.numeric_literal(p) {
            return Some(r);
        }
        if let Some(e) = self.ident(p) {
            self.token(p, e, &[S::MetaDefinitionMethod, S::EntityNameFunction]);
            return Some(e);
        }
        (self.byte(p) == b'?').then(|| self.token_rule(p, p + 1, S::KeywordOperatorOptional))?
    }

    pub(crate) fn method_rules(&mut self, p: usize) -> Option<usize> {
        self.method_declaration_name(p)
            .or_else(|| self.function_body(p))
    }
}
