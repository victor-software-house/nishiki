//! Svelte template block and special-tag matchers (`{#if}`, `{#each}`,
//! `{#await}`, `{#snippet}`, `{@const}` and `{@debug}`).

use crate::classes::{is_alnum, is_alpha};
use crate::rules::Chars;
use crate::svelte::engine::Lexer;

/// The words before `\G` that pick the first mode, which embeds TypeScript:
/// `(?<=(if|key|then|catch|html|render).*?)\G`.
pub(super) const PLAIN_MODES: &[&[u8]] = &[b"if", b"key", b"then", b"catch", b"html", b"render"];

impl Lexer<'_> {
    /// `if|else\s+if|else` inside a special tag's keyword.
    pub(super) fn if_else_keyword(&self, p: usize) -> Option<usize> {
        if self.starts(p, b"if") {
            return Some(p + 2);
        }
        let end = self.lit(p, b"else")?;
        let blanks = self.space_end(end);
        if blanks > end && self.starts(blanks, b"if") {
            return Some(blanks + 2);
        }
        Some(end)
    }

    /// `([#/:@])(else\s+if|[a-z]*)`, recording mark and keyword.
    pub(super) fn special_tag_keyword(&mut self, p: usize) -> Option<usize> {
        if !matches!(self.at(p), b'#' | b'/' | b':' | b'@') || p >= self.lim() {
            return None;
        }
        self.capture(1, p, p + 1);
        let end = self.tag_keyword(p + 1);
        self.capture(2, p + 1, end);
        Some(end)
    }

    /// `else\s+if|[a-z]*` from `p`.
    fn tag_keyword(&self, p: usize) -> usize {
        if let Some(end) = self.lit(p, b"else") {
            let blanks = self.space_end(end);
            if blanks > end && self.starts(blanks, b"if") {
                return blanks + 2;
            }
        }
        self.skip(p, |b| b.is_ascii_lowercase())
    }

    /// `(\{)\s*(M(else\s+if|[a-z]*))`, with `M` the marks `mark` accepts:
    /// a special tag's begin, with its keyword as group 3.
    pub(super) fn special_tag(&mut self, p: usize, mark: impl Fn(u8) -> bool) -> Option<usize> {
        let open = self.lit(p, b"{")?;
        let at = self.space_end(open);
        if at >= self.lim() || !mark(self.at(at)) {
            return None;
        }
        if self.at(at) == b'/' && matches!(self.at(at + 1), b'*' | b'/') {
            return None;
        }
        let end = self.tag_keyword(at + 1);
        self.capture(1, p, open);
        self.capture(2, at, end);
        self.capture(3, at + 1, end);
        Some(end)
    }

    /// A mode of a special tag: `(?<=(words).*?)\G`. One of `words` stands
    /// anywhere on the line before `\G`, even outside this tag.
    pub(super) fn mode(&self, p: usize, words: &[&[u8]]) -> Option<usize> {
        if !self.at_g(p) {
            return None;
        }
        let before = self.text(0, p);
        words
            .iter()
            .any(|word| before.windows(word.len()).any(|w| w == *word))
            .then_some(p)
    }

    /// `\G\s*(ident)\s*(?=<)`, a `{#snippet}` name before type parameters.
    pub(super) fn snippet_generics_head(&mut self, p: usize) -> Option<usize> {
        if !self.at_g(p) {
            return None;
        }
        let start = self.space_end(p);
        let name = self.ident(start)?;
        let end = self.space_end(name);
        (self.at(end) == b'<').then(|| {
            self.capture(1, start, name);
            end
        })
    }

    /// `(?<=>\s*\()`: a `(` before `p`, with blanks and a `>` before it.
    pub(super) fn after_type_parameters(&self, p: usize) -> bool {
        if self.prev(p) != Some(b'(') {
            return false;
        }
        let before = self.text(0, p - 1);
        let rest = before.trim_ascii_end();
        rest.last() == Some(&b'>')
    }

    /// `\G\s*(ident)\s*` inside `{@const}` matching an identifier two or more
    /// characters long.
    pub(super) fn const_binding(&mut self, p: usize) -> Option<usize> {
        if !self.at_g(p) {
            return None;
        }
        let start = self.space_end(p);
        let first = self.ident_start(start)?;
        let name = self.ident_end(start + first);
        (name > start + first).then(|| {
            self.capture(1, start, name);
            self.space_end(name)
        })
    }

    /// `\G\s*(?=.)` at the start of an `{#each}` or `{#await}` expression.
    pub(super) fn mode_at_g(&self, p: usize) -> Option<usize> {
        if !self.at_g(p) {
            return None;
        }
        let end = self.space_end(p);
        (end < self.lim()).then_some(end)
    }

    /// The end of an `{#each}` expression: `(?=(?:^\s*|\s+)(as)|\s*([,}]))`.
    pub(super) fn each_expression_ends(&self, p: usize) -> bool {
        let blanks = self.space_end(p);
        ((blanks > p || p == 0) && self.starts(blanks, b"as"))
            || matches!(self.at(blanks), b',' | b'}') && blanks < self.lim()
    }

    /// `(as)|(?=[,}])`, entering the binding clause of `{#each}`.
    pub(super) fn each_as_or_delim(&mut self, p: usize) -> Option<usize> {
        if let Some(end) = self.lit(p, b"as") {
            self.capture(1, p, end);
            return Some(end);
        }
        matches!(self.at(p), b',' | b'}').then_some(p)
    }

    /// `\)|(?=})` closing an `{#each}` key expression.
    pub(super) fn each_index_close(&self, p: usize) -> Option<usize> {
        if self.at(p) == b')' {
            return Some(p + 1);
        }
        (self.at(p) == b'}').then_some(p)
    }

    /// `(\s*(ident)\s*)` inside an `{#each}` binding clause.
    pub(super) fn each_ident(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        let name = self.ident(start)?;
        let end = self.space_end(name);
        self.capture(1, p, end);
        self.capture(2, start, name);
        Some(end)
    }

    /// `\s+(then)|(?=})` ending an `{#await}` expression.
    pub(super) fn await_then_or_close(&mut self, p: usize) -> Option<usize> {
        let blanks = self.space_end(p);
        if blanks > p
            && let Some(end) = self.lit(blanks, b"then")
        {
            self.capture(1, blanks, end);
            return Some(end);
        }
        (self.at(p) == b'}').then_some(p)
    }

    /// `(?<=then)(?!\w)`, right after `then` in `{#await ... then ...}`.
    pub(super) fn await_after_then(&self, p: usize) -> Option<usize> {
        (p >= 4 && self.text(p - 4, p) == b"then" && self.word_at(p).is_none()).then_some(p)
    }

    /// The width of `[$_[:alpha:]]` at `i`.
    pub(super) fn ident_start(&self, i: usize) -> Option<usize> {
        let (c, end) = self.char_at(i)?;
        (i < self.lim() && (c == '$' || c == '_' || is_alpha(c))).then_some(end - i)
    }

    /// The end of the run of `[$_[:alnum:]]` from `i`.
    fn ident_end(&self, mut i: usize) -> usize {
        while let Some((c, end)) = self.char_at(i)
            && i < self.lim()
            && (c == '$' || c == '_' || is_alnum(c))
        {
            i = end;
        }
        i
    }

    /// `[$_[:alpha:]][$_[:alnum:]]*` at `i`.
    pub(super) fn ident(&self, i: usize) -> Option<usize> {
        let first = self.ident_start(i)?;
        Some(self.ident_end(i + first))
    }
}
