//! Namespace and module declarations.

use super::{lexer::Lexer, scope::S, state::Rule};

impl<const D: u8> Lexer<'_, D> {
    pub(crate) fn namespace_declaration(&mut self, p: usize) -> Option<usize> {
        let pre = self.declaration_start(p)?;
        let k = pre.at;
        let e = (!self.full())
            .then(|| self.keyword_of_boundary(k, &["namespace", "module"]))
            .flatten()?;
        let j = self.ws(e);
        let ok = j > e && (matches!(self.byte(j), b'"' | b'\'' | b'`') || self.id_start(j));
        ok.then(|| {
            self.flush(p);
            self.prefix_tokens(Rule::NamespaceDeclaration, &pre);
            self.capture(Rule::NamespaceDeclaration, k, e, &[S::StorageTypeNamespace]);
            self.finish(Rule::NamespaceDeclaration, j);
            self.push(Rule::NamespaceDeclaration);
            j
        })
    }

    /// A word with `\b` on both sides.
    fn keyword_of_boundary(&self, k: usize, words: &[&str]) -> Option<usize> {
        words
            .iter()
            .find(|w| self.starts(k, w) && self.boundary(k) && self.boundary(k + w.len()))
            .map(|w| k + w.len())
    }

    pub(crate) fn namespace_rules(&mut self, p: usize) -> Option<usize> {
        self.comment(p)
            .or_else(|| self.string(p))
            .or_else(|| {
                self.ident(p)
                    .and_then(|e| self.token_rule(p, e, S::EntityNameTypeModule))
            })
            .or_else(|| self.punctuation_accessor(p))
            .or_else(|| self.declaration_block(p))
    }
}
