//! Doc comments: the tags and inline tags of `JSDoc`.

mod inline;
mod tags;

use super::lexer::Lexer;
use super::scope::S;
use super::state::Rule;
use crate::classes;

const TAG: S = S::StorageTypeClassJsdoc;
const AT: S = S::PunctuationDefinitionBlockTagJsdoc;
const INSTANCE: S = S::EntityNameTypeInstanceJsdoc;
const VARIABLE: S = S::VariableOtherJsdoc;

impl<const D: u8> Lexer<'_, D> {
    /// The rules of a doc comment: its tags and inline tags.
    pub(crate) fn docblock(&mut self, p: usize) -> Option<usize> {
        match self.byte(p) {
            b'@' => self.doc_tag(p),
            b'[' => self.doc_bracket_link(p),
            b'{' => self.doc_inline_link(p),
            _ => None,
        }
    }

    /// `(?:[^S]|\*[^/])*` where `S` is the star and what `stop` applies at a
    /// position, run from `i`.
    fn doc_run(&self, i: usize, stop: impl Fn(usize) -> bool) -> usize {
        let mut j = i;
        while j <= self.len {
            let c = self.byte(j);
            if c == b'*' {
                if self.byte(j + 1) == b'/' {
                    break;
                }
                j += 2;
            } else if stop(j) {
                break;
            } else {
                j += self.char_len(j);
            }
        }
        j.min(self.window())
    }

    /// `(?:[^*/@\s]|\*[^/])+`, as a run from `i` of at least one item.
    fn doc_word(&self, i: usize) -> Option<usize> {
        let e = self.doc_run(i, |j| {
            matches!(self.byte(j), b'/' | b'@') || self.space_at(j)
        });
        (e > i).then_some(e)
    }

    /// The `@tag` tokens: the `@` and the tag word, up to `end`.
    fn doc_tag_tokens(&mut self, p: usize, end: usize) {
        self.doc_tag_tokens_in(Rule::Top, p, end);
    }

    /// The `@tag` tokens of a tag rule inside `rule`.
    fn doc_tag_tokens_in(&mut self, rule: Rule, p: usize, end: usize) {
        self.flush(p);
        self.capture(rule, p, p + 1, &[TAG, AT]);
        self.capture(rule, p + 1, end, &[TAG]);
    }

    /// `[$A-Z_a-z][]$.\[\w]*`: a name that may hold brackets and dots.
    fn doc_name(&self, i: usize) -> Option<usize> {
        let c = self.byte(i);
        if !(c == b'$' || c == b'_' || c.is_ascii_alphabetic()) {
            return None;
        }
        let mut j = i + 1;
        while j < self.len {
            let Some(c) = self.char_at(j) else { break };
            if matches!(c, ']' | '$' | '.' | '[') || classes::is_word(c) {
                j += c.len_utf8();
            } else {
                break;
            }
        }
        self.spend(j - i);
        Some(j)
    }

    /// The end of `@word` at `p`, if the text there starts with it.
    /// Callers try a tag's words in the order the grammar lists them.
    fn tag_end(&self, p: usize, word: &str) -> Option<usize> {
        self.starts(p + 1, word).then(|| p + 1 + word.len())
    }

    /// A block tag in a doc comment: `@access` and `@api` with a visibility,
    /// the other known tags, and `@name` followed by blanks.
    fn doc_tag(&mut self, p: usize) -> Option<usize> {
        for word in ["access", "api"] {
            let Some(e) = self.tag_end(p, word) else {
                continue;
            };
            let j = self.ws(e);
            if j > e {
                for word in ["private", "protected", "public"] {
                    if self.starts(j, word) && self.boundary(j + word.len()) {
                        self.doc_tag_tokens(p, e);
                        self.capture(
                            Rule::Top,
                            j,
                            j + word.len(),
                            &[S::ConstantLanguageAccessTypeJsdoc],
                        );
                        return Some(j + word.len());
                    }
                }
            }
        }
        if let Some(r) = self.doc_author(p) {
            return Some(r);
        }
        if let Some(r) = self.doc_borrows(p) {
            return Some(r);
        }
        if let Some(e) = self.tag_end(p, "example") {
            let j = self.ws(e);
            if j > e && !self.full() {
                self.doc_tag_tokens_in(Rule::JsDocExample, p, e);
                self.finish(Rule::JsDocExample, j);
                self.push(Rule::JsDocExample);
                return Some(j);
            }
        }
        if let Some(r) = self.doc_kind_tag(p) {
            return Some(r);
        }
        if let Some(r) = self.doc_see(p) {
            return Some(r);
        }
        if let Some(r) = self.doc_template(p) {
            return Some(r);
        }
        if let Some(r) = self.doc_parameter(p) {
            return Some(r);
        }
        if let Some(r) = self.doc_typed_tags(p) {
            return Some(r);
        }
        if let Some(r) = self.doc_named_tags(p) {
            return Some(r);
        }
        if let Some(r) = self.doc_default(p) {
            return Some(r);
        }
        if let Some(r) = self.doc_known_tag(p) {
            return Some(r);
        }
        let e = self.ident(p + 1)?;
        self.space_at(e).then(|| {
            self.doc_tag_tokens(p, e);
            Some(e)
        })?
    }

    #[expect(
        clippy::many_single_char_names,
        reason = "`p` is the rule's start, `e` a part's end, and `j` and `k` the cursor"
    )]
    fn doc_author(&mut self, p: usize) -> Option<usize> {
        let e = self.tag_end(p, "author")?;
        let j = self.ws(e);
        if j == e {
            return None;
        }
        if matches!(self.byte(j), b'*' | b'/' | b'<' | b'>' | b'@') || self.space_at(j) {
            return None;
        }
        let name_end = self.doc_run(j + self.char_len(j), |k| {
            matches!(self.byte(k), b'/' | b'<' | b'>' | b'@')
        });
        self.doc_tag_tokens(p, e);
        self.capture(Rule::Top, j, name_end.min(self.len), &[INSTANCE]);
        let k = self.ws(name_end);
        if self.byte(k) == b'<' {
            let mut m = k + 1;
            while m < self.len && self.byte(m) != b'>' && !self.space_at(m) {
                m += self.char_len(m);
            }
            self.spend(m - k);
            if m > k + 1 && self.byte(m) == b'>' {
                self.capture(
                    Rule::Top,
                    k,
                    k + 1,
                    &[S::PunctuationDefinitionBracketAngleBeginJsdoc],
                );
                self.capture(
                    Rule::Top,
                    k + 1,
                    m,
                    &[S::ConstantOtherEmailLinkUnderlineJsdoc],
                );
                self.capture(
                    Rule::Top,
                    m,
                    m + 1,
                    &[S::PunctuationDefinitionBracketAngleEndJsdoc],
                );
                return Some(m + 1);
            }
        }
        Some(name_end.min(self.len))
    }

    #[expect(
        clippy::many_single_char_names,
        reason = "`p` is the rule's start, `e` a part's end, and `j` and `k` the cursor"
    )]
    fn doc_borrows(&mut self, p: usize) -> Option<usize> {
        let e = self.tag_end(p, "borrows")?;
        let j = self.ws(e);
        if j == e {
            return None;
        }
        let a = self.doc_word(j)?;
        let k = self.ws(a);
        if k == a || !self.starts(k, "as") {
            return None;
        }
        let m = self.ws(k + 2);
        if m == k + 2 {
            return None;
        }
        let z = self.doc_word(m)?;
        self.doc_tag_tokens(p, e);
        self.capture(Rule::Top, j, a, &[INSTANCE]);
        self.capture(Rule::Top, k, k + 2, &[S::KeywordOperatorControlJsdoc]);
        self.capture(Rule::Top, m, z, &[INSTANCE]);
        Some(z)
    }

    fn doc_kind_tag(&mut self, p: usize) -> Option<usize> {
        let e = self.tag_end(p, "kind")?;
        let j = self.ws(e);
        if j == e {
            return None;
        }
        for word in [
            "class",
            "constant",
            "event",
            "external",
            "file",
            "function",
            "member",
            "mixin",
            "module",
            "namespace",
            "typedef",
        ] {
            if self.starts(j, word) && self.boundary(j + word.len()) {
                self.doc_tag_tokens(p, e);
                self.capture(
                    Rule::Top,
                    j,
                    j + word.len(),
                    &[S::ConstantLanguageSymbolTypeJsdoc],
                );
                return Some(j + word.len());
            }
        }
        None
    }

    fn doc_see(&mut self, p: usize) -> Option<usize> {
        let e = self.tag_end(p, "see")?;
        let j = self.ws(e);
        if j == e {
            return None;
        }
        if self.starts(j, "http://") || self.starts(j, "https://") {
            let z = self.doc_run(j, |k| self.space_at(k));
            if z > j {
                self.doc_tag_tokens(p, e);
                self.capture(Rule::Top, j, z, &[S::VariableOtherLinkUnderlineJsdoc]);
                return Some(z);
            }
        }
        if !self.starts(j, "http://")
            && !self.starts(j, "https://")
            && !self.inline_link_ahead(j)
            && let Some(z) = self.doc_word(j)
        {
            self.doc_tag_tokens(p, e);
            self.capture(Rule::Top, j, z, &[INSTANCE]);
            return Some(z);
        }
        None
    }

    /// `@template` and its names, `X, Y, Z`.
    #[expect(
        clippy::many_single_char_names,
        reason = "`p` is the rule's start, `e` a part's end, and `j` and `k` the cursor"
    )]
    fn doc_template(&mut self, p: usize) -> Option<usize> {
        let e = self.tag_end(p, "template")?;
        let j = self.ws(e);
        if j == e {
            return None;
        }
        if let Some(n) = self.doc_name(j) {
            let mut end = n;
            loop {
                let k = self.ws(end);
                if self.byte(k) != b',' {
                    break;
                }
                let m = self.ws(k + 1);
                match self.doc_name(m) {
                    Some(z) => end = z,
                    None => break,
                }
            }
            self.doc_tag_tokens(p, e);
            self.capture(Rule::Top, j, end, &[VARIABLE]);
            return Some(end);
        }
        if self.byte(j) == b'{' && !self.full() {
            self.doc_tag_tokens(p, e);
            self.finish(Rule::Top, j);
            self.push(Rule::JsDocTypeTag);
            return Some(j);
        }
        None
    }

    fn doc_parameter(&mut self, p: usize) -> Option<usize> {
        let words = [
            "arg",
            "argument",
            "const",
            "constant",
            "member",
            "namespace",
            "param",
            "var",
        ];
        for word in words {
            let Some(e) = self.tag_end(p, word) else {
                continue;
            };
            let j = self.ws(e);
            if j > e
                && let Some(n) = self.doc_name(j)
            {
                self.doc_tag_tokens(p, e);
                self.capture(Rule::Top, j, n, &[VARIABLE]);
                return Some(n);
            }
        }
        None
    }
}
