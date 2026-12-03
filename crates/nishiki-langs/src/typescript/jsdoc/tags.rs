//! Known, typed, named and default-value `JSDoc` block tags.

use super::super::lexer::Lexer;
use super::super::scope::S;
use super::super::state::Rule;
use super::{AT, INSTANCE, TAG, VARIABLE};

/// The tags the grammar scopes as a bare tag word, as the final catch-all of
/// its list spells them.
/// The optional suffixes are written out.
const KNOWN_TAGS: &[&str] = &[
    "abstract",
    "access",
    "alias",
    "api",
    "arg",
    "argument",
    "async",
    "attribute",
    "augments",
    "author",
    "beta",
    "borrows",
    "bubbles",
    "callback",
    "chainable",
    "class",
    "classdesc",
    "code",
    "config",
    "const",
    "constant",
    "constructor",
    "constructs",
    "copyright",
    "default",
    "defaultvalue",
    "define",
    "deprecated",
    "desc",
    "description",
    "dict",
    "emits",
    "enum",
    "event",
    "example",
    "exception",
    "exports",
    "export",
    "extends",
    "extension",
    "extensionfor",
    "extension_for",
    "external",
    "externs",
    "file",
    "fileoverview",
    "final",
    "fires",
    "for",
    "func",
    "function",
    "generator",
    "global",
    "hideconstructor",
    "host",
    "ignore",
    "implements",
    "implicitCast",
    "inheritdoc",
    "inheritDoc",
    "inner",
    "instance",
    "interface",
    "internal",
    "kind",
    "lends",
    "license",
    "listens",
    "main",
    "member",
    "memberof",
    "method",
    "mixes",
    "mixins",
    "mixin",
    "modifies",
    "module",
    "name",
    "namespace",
    "noalias",
    "nocollapse",
    "nocompile",
    "nosideeffects",
    "override",
    "overview",
    "package",
    "param",
    "polymer",
    "polymerBehavior",
    "preserve",
    "private",
    "prop",
    "property",
    "protected",
    "public",
    "readonly",
    "readOnly",
    "record",
    "required",
    "requires",
    "returns",
    "return",
    "see",
    "since",
    "static",
    "struct",
    "submodule",
    "summary",
    "suppress",
    "template",
    "this",
    "throws",
    "todo",
    "tutorial",
    "type",
    "typedef",
    "unrestricted",
    "uses",
    "var",
    "variation",
    "version",
    "virtual",
    "writeOnce",
    "yields",
    "yield",
];

impl<const D: u8> Lexer<'_, D> {
    /// Tags followed by `{type}`: they open a context that ends after it.
    pub(super) fn doc_typed_tags(&mut self, p: usize) -> Option<usize> {
        let sets: [&[&str]; 3] = [
            &["typedef"],
            &[
                "arg",
                "argument",
                "const",
                "constant",
                "member",
                "namespace",
                "param",
                "prop",
                "property",
                "var",
            ],
            &[
                "define",
                "enum",
                "exception",
                "export",
                "extends",
                "lends",
                "implements",
                "modifies",
                "namespace",
                "private",
                "protected",
                "returns",
                "return",
                "satisfies",
                "suppress",
                "this",
                "throws",
                "type",
                "yields",
                "yield",
            ],
        ];
        let rules = [
            Rule::JsDocTypedefTag,
            Rule::JsDocParamTag,
            Rule::JsDocReturnTag,
        ];
        for (words, rule) in sets.into_iter().zip(rules) {
            for word in words {
                let Some(e) = self.tag_end(p, word) else {
                    continue;
                };
                let j = self.ws(e);
                if j > e && self.byte(j) == b'{' && !self.full() {
                    self.doc_tag_tokens(p, e);
                    self.finish(Rule::Top, j);
                    self.push(rule);
                    return Some(j);
                }
            }
        }
        None
    }

    pub(super) fn doc_named_tags(&mut self, p: usize) -> Option<usize> {
        let words = [
            "alias",
            "augments",
            "callback",
            "constructs",
            "emits",
            "event",
            "fires",
            "exports",
            "export",
            "extends",
            "external",
            "function",
            "func",
            "host",
            "lends",
            "listens",
            "interface",
            "memberof",
            "method",
            "module",
            "mixes",
            "mixin",
            "name",
            "requires",
            "see",
            "this",
            "typedef",
            "uses",
        ];
        for word in words {
            let Some(mut e) = self.tag_end(p, word) else {
                continue;
            };
            if self.starts(e, "!") && self.starts(p + 1, "memberof") {
                e += 1;
            }
            let j = self.ws(e);
            if j > e {
                let z = self.doc_run(j, |k| {
                    matches!(self.byte(k), b'@' | b'{' | b'}') || self.space_at(k)
                });
                if z > j {
                    self.doc_tag_tokens(p, e);
                    self.capture(Rule::Top, j, z, &[INSTANCE]);
                    return Some(z);
                }
            }
        }
        None
    }

    pub(super) fn doc_default(&mut self, p: usize) -> Option<usize> {
        for word in ["defaultvalue", "default", "license", "version"] {
            let Some(e) = self.tag_end(p, word) else {
                continue;
            };
            let j = self.ws(e);
            if j == e {
                continue;
            }
            let q = self.byte(j);
            if (q == b'"' || q == b'\'') && !self.full() {
                self.doc_tag_tokens(p, e);
                self.capture(
                    Rule::Top,
                    j,
                    j + 1,
                    &[VARIABLE, S::PunctuationDefinitionStringBeginJsdoc],
                );
                self.push_with(Rule::JsDocDefaultQuote, u32::from(q));
                return Some(j + 1);
            }
        }
        for word in [
            "defaultvalue",
            "default",
            "license",
            "tutorial",
            "variation",
            "version",
        ] {
            let Some(e) = self.tag_end(p, word) else {
                continue;
            };
            let j = self.ws(e);
            if j == e {
                continue;
            }
            let mut z = j;
            while z <= self.len && self.byte(z) != b'*' && !self.space_at(z) {
                z += self.char_len(z);
            }
            self.spend(z - j);
            if z > j {
                self.doc_tag_tokens(p, e);
                self.capture(Rule::Top, j, z, &[VARIABLE]);
                return Some(z);
            }
        }
        None
    }

    pub(super) fn doc_known_tag(&mut self, p: usize) -> Option<usize> {
        let word_end = {
            let mut e = p + 1;
            while self.byte(e) == b'_' || self.byte(e).is_ascii_alphanumeric() {
                e += 1;
            }
            self.spend(e - p);
            e
        };
        let word = self.text(p + 1, word_end);
        if !KNOWN_TAGS.contains(&word) || !self.boundary(word_end) {
            return None;
        }
        self.token(p, p + 1, &[TAG, AT]);
        self.capture(Rule::Top, p + 1, word_end, &[TAG]);
        Some(word_end)
    }
}
