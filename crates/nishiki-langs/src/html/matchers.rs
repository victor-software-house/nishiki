//! Where the grammar's patterns match.
//! The module contains byte-level matchers for each rule's end and patterns, in
//! the grammar's order.
//! It also finds the candidate positions the search visits.

mod attributes;
mod elements;
mod ends;
mod patterns;
mod tags;

use memchr::{memchr, memchr2, memchr3};

use super::engine::{Hit, Lexer};
use super::state::{self, Rule, TagClass, TagRule};
use crate::classes::{is_ascii_space, is_space, is_word};
use crate::{bytes, case_fold};

fn contains(list: &[&str], word: &str) -> bool {
    list.binary_search_by(|entry| bytes::order(entry.as_bytes(), word.as_bytes()))
        .is_ok()
}

impl Lexer<'_> {
    // Characters.

    /// The length of the white space (`\s`) that stands at `i`: the line
    /// feed at the end of a line counts, and 0 means none.
    pub(super) fn ws_len(&self, i: usize) -> usize {
        if i >= self.lim {
            return usize::from(i == self.lim && self.lf);
        }
        let b = self.s[i];
        if b < 0x80 {
            return usize::from(is_ascii_space(b));
        }
        match self.text.get(i..self.lim).and_then(|t| t.chars().next()) {
            Some(c) if is_space(c) => c.len_utf8(),
            _ => 0,
        }
    }

    /// The end of the ASCII white space that starts at `i`: the blanks no
    /// attribute pattern starts at.
    /// An unrecognized attribute's name may begin with any other character,
    /// U+00A0 included.
    pub(super) fn skip_ascii_ws(&self, mut i: usize) -> usize {
        let from = i;
        while i < self.lim && is_ascii_space(self.s[i]) {
            i += 1;
        }
        self.spend((i - from) / 8 + 1);
        i
    }

    /// The end of the white space that starts at `i`.
    pub(super) fn skip_ws(&self, mut i: usize) -> usize {
        let from = i;
        loop {
            let n = self.ws_len(i);
            if n == 0 {
                break;
            }
            i += n;
        }
        self.spend((i - from) / 8 + 1);
        i
    }

    /// The character at `i` and its length.
    pub(super) fn char_at(&self, i: usize) -> Option<(char, usize)> {
        let c = self.text.get(i..self.lim)?.chars().next()?;
        Some((c, c.len_utf8()))
    }

    /// The character that ends at `i`.
    fn char_before(&self, i: usize) -> Option<char> {
        let mut start = i.checked_sub(1)?;
        while start > 0 && self.s.get(start).is_some_and(|b| b & 0xc0 == 0x80) {
            start -= 1;
        }
        self.text.get(start..i)?.chars().next()
    }

    /// The length of the `\w` character at `i`, or `None`.
    fn word_len(&self, i: usize) -> Option<usize> {
        let (c, n) = self.char_at(i)?;
        is_word(c).then_some(n)
    }

    /// Whether the text at `i` starts with `literal`.
    ///
    /// It compares in a byte loop.
    /// `starts_with` called libc's `memcmp` for literals of two to nine bytes.
    /// Its cost then followed where the literals lay.
    pub(super) fn starts(&self, i: usize, literal: &[u8]) -> bool {
        self.s
            .get(i..self.lim)
            .and_then(|rest| rest.get(..literal.len()))
            .is_some_and(|head| bytes::same(head, literal))
    }

    /// The end of `literal` at `i`, without regard to case, a character
    /// above ASCII standing for the letters it folds to
    /// ([`case_fold::literal_end`]).
    ///
    /// The literal is compared as ASCII, in one pass that stops at the first
    /// byte that differs. Up to there the text has spelled the literal one
    /// ASCII byte a letter. A fold can match only when that byte is above
    /// ASCII. Only then is the text read through [`Lexer::folded_lit`].
    #[inline]
    pub(super) fn lit_ci(&self, i: usize, literal: &[u8]) -> Option<usize> {
        let rest = self.s.get(i..self.lim)?;
        match rest
            .iter()
            .zip(literal)
            .position(|(have, want)| !have.eq_ignore_ascii_case(want))
        {
            None => (rest.len() >= literal.len()).then_some(i + literal.len()),
            Some(k) if rest.get(k).is_some_and(|b| !b.is_ascii()) => {
                self.folded_lit(i + k, literal.get(k..)?)
            }
            Some(_) => None,
        }
    }

    /// [`Lexer::lit_ci`] from the first byte that differs, at `i`, with the
    /// literal's rest from the same place. The byte at `i` is above
    /// ASCII.
    #[cold]
    fn folded_lit(&self, i: usize, rest: &[u8]) -> Option<usize> {
        case_fold::literal_end(self.s.get(..self.lim)?, i, rest)
    }

    /// Whether `\G` matches at `p`.
    pub(super) fn g(&self, p: usize) -> bool {
        self.anchor == Some(p)
    }

    // Candidates.

    /// The first position at or after `p` where a pattern or the end of
    /// `rule` can match.
    /// It is `None` when there is none before `cut`.
    /// The search needs to look no further than `cut`, because the injection
    /// comes there.
    ///
    /// In a tag, ` />` ends it, so a blank before `/>` is a place.
    /// One match decides there: the end, the `=`, or no match this line.
    /// Inside a run of blanks nothing can match, because the end needs a
    /// character before it that is not blank.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per rule, in the order of the grammar"
    )]
    pub(super) fn candidate(&self, rule: Rule, p: usize, cut: usize) -> Option<usize> {
        let rest = self.s.get(p..cut.min(self.lim)).unwrap_or(&[]);
        let find = |found: Option<usize>| {
            self.spend(found.unwrap_or(rest.len()) / 16);
            found.map(|at| at + p)
        };
        let anchor = self.anchor.filter(|&at| at >= p);
        let earliest = |found: Option<usize>| match (found, anchor) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let quote = u8::try_from(self.top().carried).unwrap_or(b'"');
        match rule {
            Rule::Root | Rule::BodyTemplate | Rule::VueTemplateBody => {
                if p == 0 && matches!(self.at(0), b' ' | b'\t') {
                    return Some(0);
                }
                find(memchr2(b'<', b'&', rest))
            }
            Rule::BodyOther => find(memchr(b'<', rest)),
            Rule::Comment => earliest(find(memchr2(b'-', b'<', rest))),
            Rule::Cdata => find(memchr(b']', rest)),
            Rule::DoctypeString => find(memchr(b'"', rest)),
            Rule::Doctype => {
                let q = self.skip_ws(p);
                (q <= self.end_pos()).then_some(q)
            }
            Rule::Processing
            | Rule::OpenStyle
            | Rule::OpenScript
            | Rule::ScriptAttributes
            | Rule::ElementStart
            | Rule::Region
            | Rule::VueTagStuff
            | Rule::VueScriptTagStuff
            | Rule::VueStyleTagStuff
            | Rule::VueCapitalizedAttributes => {
                let q = self.skip_ascii_ws(p);
                (q <= self.end_pos()).then_some(q)
            }
            Rule::Tag => {
                let mut q = p;
                if matches!(
                    TagClass::from_bits(state::carried_bits(self.top().carried)).rule,
                    TagRule::Unrecognized | TagRule::Derivative
                ) {
                    while q < self.lim
                        && is_ascii_space(self.s[q])
                        && !(self.s[q] == b' ' && self.starts(q + 1, b"/>"))
                    {
                        q += 1;
                    }
                    return (q <= self.end_pos()).then_some(q);
                }
                let q = self.skip_ascii_ws(p);
                (q <= self.end_pos()).then_some(q)
            }
            Rule::Attribute => (self.skip_ws(p) < self.lim).then_some(p),
            Rule::AttributeValue | Rule::AttributeValueCss | Rule::AttributeValueJs => {
                let blank_before = self.char_before(p).is_some_and(is_space);
                let q = if p > 0 && blank_before && self.ws_len(p) > 0 {
                    self.skip_ws(p)
                } else {
                    p
                };
                (q <= self.end_pos()).then_some(q)
            }
            Rule::StyleWrap
            | Rule::ScriptWrap
            | Rule::StyleTag
            | Rule::ScriptHead
            | Rule::ScriptTemplateOuter
            | Rule::ScriptOtherOuter
            | Rule::WrapCss
            | Rule::WrapJs
            | Rule::StringJs
            | Rule::BodyCss
            | Rule::BodyJs
            | Rule::VueBlock
            | Rule::VueElement
            | Rule::VueScriptStuff
            | Rule::VueStyleStuff
            | Rule::VueLangGroup
            | Rule::VueCommentKeyValue
            | Rule::VueBody
            | Rule::VueDirective
            | Rule::VueExpressionString
            | Rule::VueExpressionBare => Some(p),
            Rule::ScriptTag | Rule::VueSelfClosing => earliest(find(memchr(b'/', rest))),
            Rule::ScriptJsOuter => earliest(find(memchr(b'<', rest))),
            Rule::Element => earliest(find(memchr2(b'<', b'/', rest))),
            Rule::StringPlain | Rule::StringCss => find(memchr2(quote, b'&', rest)),
            Rule::JsLineComment => {
                let found = find(memchr(quote, rest));
                match (found, self.lf) {
                    (Some(at), true) => Some(at.min(self.lim)),
                    (Some(at), false) => Some(at),
                    (None, true) => Some(self.lim),
                    (None, false) => None,
                }
            }
            Rule::JsBlockComment => find(memchr2(quote, b'*', rest)),
            Rule::ErbCommentWrap | Rule::ErbTagWrap => (p <= self.end_pos()).then_some(p),
            Rule::ErbComment => find(memchr(b'%', rest)),
            Rule::ErbBlock | Rule::ErbLine | Rule::VueBodyWhile | Rule::VueExpression => None,
            Rule::BladeComment
            | Rule::BladeCommentPhpWrap
            | Rule::BladeCommentPhpBlock
            | Rule::BladeCommentPhpLine
            | Rule::BladePhpWrap
            | Rule::BladePhpBlock
            | Rule::BladePhpLine
            | Rule::BladePhpLineCode
            | Rule::BladeEchoTriple
            | Rule::BladeEcho
            | Rule::BladeEchoRaw
            | Rule::BladeEchoEscaped
            | Rule::BladeDirective
            | Rule::BladeDirectiveCustom
            | Rule::BladeArgumentsComment
            | Rule::BladeBalance
            | Rule::BladePhpSection
            | Rule::BladeAttribute => self.blade_candidate(rule, p, cut),
            Rule::VueComponent => {
                if cfg!(feature = "lang-vue") {
                    find(memchr(b'<', rest))
                } else {
                    None
                }
            }
            Rule::VueComment => {
                if cfg!(feature = "lang-vue") {
                    find(memchr(b'-', rest))
                } else {
                    None
                }
            }
            Rule::VueTemplateTag | Rule::VueCapitalized => {
                if cfg!(feature = "lang-vue") {
                    earliest(find(memchr2(b'/', b'>', rest)))
                } else {
                    None
                }
            }
            Rule::VueTemplateTagEnd => {
                if !cfg!(feature = "lang-vue") {
                    return None;
                }
                if p == 0 && matches!(self.at(0), b' ' | b'\t') {
                    return Some(0);
                }
                earliest(find(memchr3(b'<', b'&', b'/', rest)))
            }
        }
    }

    /// The first of `rule`'s end and patterns that matches at `p`.
    pub(super) fn match_at(&self, rule: Rule, p: usize) -> Option<Hit> {
        self.end_at(rule, p).or_else(|| self.patterns_at(rule, p))
    }
}
