//! Vue single-file component root patterns, block headers, and `lang`
//! lookaheads.

use memchr::memchr;

use super::super::engine::{Hit, Lexer, Pattern};
use super::super::state::Rule;
use super::bodies::{blanks_end, script_end};
use super::{Block, Element, Lang, VuePattern};
use crate::classes::is_word;
use crate::utf8;

/// A byte of `[-0-:A-Za-z]`, the grammar's tag name characters.
fn is_name_byte(b: u8) -> bool {
    b == b'-' || (b'0'..=b':').contains(&b) || b.is_ascii_alphabetic()
}

/// Whether the character at `i` of `s` is a word character, as `\b` reads
/// it.
fn word_at(s: &[u8], i: usize) -> bool {
    utf8::char_at(s, i).is_some_and(|(c, _)| is_word(c))
}

/// Whether the character that ends at `i` of `s` is a word character.
pub(super) fn word_before(s: &[u8], i: usize) -> bool {
    if i == 0 {
        return false;
    }
    let start = utf8::char_start(s, i - 1);
    word_at(s, start)
}

/// `\b` at `i` of `s`.
fn boundary(s: &[u8], i: usize) -> bool {
    word_before(s, i) != word_at(s, i)
}

/// The value of a `lang` attribute at `i` of `s`, when `\blang\s*=\s*`
/// starts there: where the value starts, and the quote before it, if any.
fn lang_value(s: &[u8], i: usize) -> Option<(usize, Option<u8>)> {
    if !s.get(i..).is_some_and(|rest| rest.starts_with(b"lang")) || word_before(s, i) {
        return None;
    }
    let q = blanks_end(s, i + 4);
    if s.get(q) != Some(&b'=') {
        return None;
    }
    let q = blanks_end(s, q + 1);
    match s.get(q) {
        Some(&quote @ (b'"' | b'\'')) => Some((q + 1, Some(quote))),
        Some(_) | None => Some((q, None)),
    }
}

/// Whether `word` starts at `at` of `s` with `\b` after it.
fn word_ends(s: &[u8], at: usize, word: &[u8]) -> Option<usize> {
    let end = at + word.len();
    (s.get(at..end) == Some(word) && boundary(s, end)).then_some(end)
}

/// Which tag a block's `lang` lookahead runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlockTag {
    /// `<template>`, whose `lang="html"` is the template's own rule, so the
    /// lookahead skips HTML.
    Template,
    /// Any other tag.
    Other,
}

/// The first of `langs`, in their order, that the lookahead
/// `[^>]*\blang\s*=\s*(["']?)LANG\b\2` finds from `from` of `s`, or none.
/// In the lookahead, a language's words follow the quote, and the same quote
/// follows them.
/// `[^>]*` stops at the first `>`, so the attribute lies before it.
fn lang_ahead(s: &[u8], from: usize, tag: BlockTag) -> Option<Lang> {
    let stop = memchr(b'>', s.get(from..).unwrap_or_default()).map_or(s.len(), |at| at + from);
    let window = s.get(from..stop).unwrap_or_default();
    Lang::ALL.into_iter().find(|&lang| {
        if tag == BlockTag::Template && lang == Lang::Html {
            return false;
        }
        let mut at = 0;
        while let Some(found) = memchr(b'l', window.get(at..).unwrap_or_default()) {
            let i = from + at + found;
            at += found + 1;
            let Some((value, quote)) = lang_value(s, i) else {
                continue;
            };
            let named = lang.words().iter().any(|word| {
                word_ends(s, value, word)
                    .is_some_and(|end| quote.is_none_or(|quote| s.get(end) == Some(&quote)))
            });
            if named {
                return true;
            }
        }
        false
    })
}

/// The lookahead `(?=\blang\s*=\s*["']?WORD\b)` at `i` of `s` for one of
/// `words`.
fn lang_at(s: &[u8], i: usize, words: &[&[u8]]) -> bool {
    lang_value(s, i)
        .is_some_and(|(value, _)| words.iter().any(|word| word_ends(s, value, word).is_some()))
}

/// The `lang` values that a multi-line `<script>` block hands to its own
/// rules: `tsx??|jsx|coffee`.
const SCRIPT_LANGS: &[&[u8]] = &[b"ts", b"tsx", b"jsx", b"coffee"];

/// The `lang` values that a multi-line `<style>` block hands to its own
/// rules.
const STYLE_LANGS: &[&[u8]] = &[b"scss", b"stylus", b"less", b"postcss"];

impl Lexer<'_> {
    /// The end of the run of `[-0-:A-Za-z]` from `p`.
    pub(super) fn name_run(&self, p: usize) -> usize {
        let len = self
            .s
            .get(p..self.lim)
            .unwrap_or_default()
            .iter()
            .take_while(|&&b| is_name_byte(b))
            .count();
        self.spend(len / 8);
        p + len
    }

    /// The patterns of a component's root: a comment, a tag that its line
    /// closes with `/>`, or the `<` of a block.
    ///
    /// The tag's lookahead `[^>]+/>` needs a byte between its name and the
    /// `/`, so a name that runs into `/>` gives its last byte back, as in
    /// Shiki.
    #[cold]
    #[inline(never)]
    pub(super) fn vue_root_patterns(&self, p: usize) -> Option<Hit> {
        if self.at(p) != b'<' {
            return None;
        }
        if self.starts(p, b"<!--") {
            let at = self.skip_ws(p + 4);
            if cfg!(feature = "lang-json") && self.at(at) == b'@' {
                let mut end = at + 1;
                while let Some((c, n)) = self.char_at(end) {
                    if c == '$' || is_word(c) {
                        end += n;
                    } else {
                        break;
                    }
                }
                if end > at + 1 && self.ws_len(end) > 0 {
                    return Some(
                        Hit::new(Pattern::Vue(VuePattern::CommentKv), p, end)
                            .with([at, at + 1, 0, 0, 0], 0),
                    );
                }
            }
            return Some(Hit::new(Pattern::Vue(VuePattern::Comment), p, p + 4));
        }
        let run_end = self.name_run(p + 1);
        if run_end > p + 1 {
            let window = self.s.get(run_end..self.lim).unwrap_or_default();
            if let Some(gt) = memchr(b'>', window).map(|at| at + run_end)
                && self.s.get(gt - 1) == Some(&b'/')
            {
                let name_end = run_end.min(gt - 2);
                if name_end > p + 1 {
                    return Some(
                        Hit::new(Pattern::Vue(VuePattern::SelfClosing), p, name_end)
                            .with([p + 1, name_end, 0, 0, 0], 0),
                    );
                }
            }
        }
        Some(Hit::new(Pattern::Vue(VuePattern::Block), p, p + 1))
    }

    /// The patterns of a block after its `<`: a block whose `lang` names a
    /// language, `template`, `script`, `style`, or any other tag.
    #[inline(never)]
    pub(super) fn vue_block_patterns(&self, p: usize) -> Option<Hit> {
        let run = self.name_run(p);
        if run == p {
            return None;
        }
        let text = self.s.get(..self.lim).unwrap_or(self.s);
        let element = |block: Block, end: usize| {
            Hit::new(Pattern::Vue(VuePattern::Element), p, end)
                .with([p, end, 0, 0, 0], block.bits())
        };
        if let Some(end) = (p + 1..=run).rev().find(|&end| boundary(text, end)) {
            let tag = if self.s.get(p..run) == Some(b"template") {
                BlockTag::Template
            } else {
                BlockTag::Other
            };
            if let Some(lang) = lang_ahead(text, end, tag) {
                return Some(element(Block::Lang(lang), end));
            }
        }
        let named = |name: &[u8]| {
            let end = p + name.len();
            (self.s.get(p..end) == Some(name)
                && (self.ws_len(end) > 0 || self.at(end) == b'>' || self.starts(end, b"/>")))
            .then_some(end)
        };
        if let Some(end) = named(b"template") {
            return Some(element(Block::Template, end));
        }
        if let Some(end) = named(b"script") {
            return Some(element(Block::Script, end));
        }
        if let Some(end) = named(b"style") {
            return Some(element(Block::Style, end));
        }
        Some(element(Block::Other, run))
    }

    /// `(</)(\1)\s*(?=>)` at `p`: the end tag of the block named by the
    /// interned `word`.
    #[inline(never)]
    pub(super) fn vue_element_end(&self, p: usize, word: u32) -> Option<Hit> {
        if !self.starts(p, b"</") {
            return None;
        }
        let name = self.word(word).as_bytes();
        let name_end = p + 2 + name.len();
        if self.s.get(p + 2..name_end) != Some(name) {
            return None;
        }
        let gt = self.skip_ws(name_end);
        (self.at(gt) == b'>')
            .then(|| Hit::new(Pattern::End, p, gt).with([p + 2, name_end, 0, 0, 0], 0))
    }

    /// `(?<=>)` at `p`: a body opens right after the start tag's `>`.
    fn after_gt(&self, p: usize) -> bool {
        p > 0 && self.s.get(p - 1) == Some(&b'>')
    }

    /// The patterns of a block's element rule, after its tag name.
    #[inline(never)]
    pub(super) fn vue_element_patterns(&self, p: usize, block: Block) -> Option<Hit> {
        let zero = |rule: Rule| Some(Hit::new(Pattern::Zero(rule), p, p));
        match block {
            Block::Script => self
                .g(p)
                .then(|| Hit::new(Pattern::Zero(Rule::VueScriptStuff), p, p)),
            Block::Style => self
                .g(p)
                .then(|| Hit::new(Pattern::Zero(Rule::VueStyleStuff), p, p)),
            Block::Lang(Lang::Html) => self
                .g(p)
                .then(|| Hit::new(Pattern::Zero(Rule::VueTagStuff), p, p)),
            Block::Lang(lang) => {
                if self.g(p) {
                    return zero(Rule::VueTagStuff);
                }
                if !self.after_gt(p) || !lang.has_grammar() {
                    return None;
                }
                if lang == Lang::Vue {
                    return zero(Rule::VueComponent);
                }
                if lang.ends_at_script() && !self.script_end_ahead(p) {
                    return zero(Rule::VueBodyWhile);
                }
                zero(Rule::VueBody)
            }
            Block::Template => {
                if self.g(p) {
                    return zero(Rule::VueTagStuff);
                }
                self.after_gt(p)
                    .then(|| Hit::new(Pattern::Zero(Rule::VueTemplateBody), p, p))
            }
            Block::Other => {
                if self.g(p) {
                    return zero(Rule::VueTagStuff);
                }
                self.after_gt(p)
                    .then(|| Hit::new(Pattern::Zero(Rule::VueBody), p, p))
            }
        }
    }

    /// `(?=[^\n]*</script[>\s])` at `p`: the line closes the script.
    fn script_end_ahead(&self, p: usize) -> bool {
        let text = self.s.get(..self.lim).unwrap_or(self.s);
        let mut at = p;
        while let Some(found) = memchr(b'<', text.get(at..).unwrap_or_default()) {
            if script_end(text, at + found) {
                return true;
            }
            at += found + 1;
        }
        false
    }

    /// The patterns of a multi-line `<script>` or `<style>` block, after its
    /// tag name:
    /// - the start tag's attributes up to a `lang` that names one of the
    ///   block's own languages;
    /// - the rule that such a `lang` opens;
    /// - the default body.
    #[inline(never)]
    pub(super) fn vue_stuff_patterns(&self, p: usize, element: Element) -> Option<Hit> {
        let text = self.s.get(..self.lim).unwrap_or(self.s);
        let langs = match element {
            Element::Script => SCRIPT_LANGS,
            Element::Style => STYLE_LANGS,
        };
        let tag_stuff = match element {
            Element::Script => Rule::VueScriptTagStuff,
            Element::Style => Rule::VueStyleTagStuff,
        };
        if self.g(p) && !lang_at(text, p, langs) {
            return Some(Hit::new(Pattern::Zero(tag_stuff), p, p));
        }
        let group: &[Lang] = match element {
            Element::Script => &[Lang::Ts, Lang::Tsx, Lang::Jsx, Lang::Coffee],
            Element::Style => &[Lang::Scss, Lang::Stylus, Lang::Less, Lang::Postcss],
        };
        if let Some(&lang) = group.iter().find(|lang| lang_at(text, p, lang.words())) {
            return Some(
                Hit::new(Pattern::Vue(VuePattern::LangGroup), p, p).with([0; 5], lang.bits()),
            );
        }
        self.after_gt(p)
            .then(|| Hit::new(Pattern::Zero(Rule::VueBody), p, p))
    }

    /// The patterns of the rule that a `lang` opens in a multi-line block:
    /// the start tag's attributes, then the body.
    #[inline(never)]
    pub(super) fn vue_lang_group_patterns(&self, p: usize, lang: Lang) -> Option<Hit> {
        if self.g(p) {
            return Some(Hit::new(Pattern::Zero(Rule::VueTagStuff), p, p));
        }
        if !self.after_gt(p) || !lang.has_grammar() {
            return None;
        }
        if lang.ends_at_script() && !self.script_end_ahead(p) {
            return Some(Hit::new(Pattern::Zero(Rule::VueBodyWhile), p, p));
        }
        Some(Hit::new(Pattern::Zero(Rule::VueBody), p, p))
    }

    /// The end `(?=\blang\s*=\s*["']?(…)\b)|(>)` of a multi-line block's
    /// attributes, at `p`.
    #[inline(never)]
    pub(super) fn vue_stuff_tag_end(&self, p: usize, element: Element) -> Option<Hit> {
        let langs = match element {
            Element::Script => SCRIPT_LANGS,
            Element::Style => STYLE_LANGS,
        };
        if lang_at(self.s.get(..self.lim).unwrap_or(self.s), p, langs) {
            return Some(Hit::new(Pattern::End, p, p));
        }
        (self.at(p) == b'>').then(|| Hit::new(Pattern::End, p, p + 1))
    }
}
