//! Inline links, `@example` blocks and `{type}` groups inside `JSDoc`.

use super::super::lexer::Lexer;
use super::super::scope::S;
use super::super::state::Rule;
use super::{INSTANCE, TAG, VARIABLE};

impl<const D: u8> Lexer<'_, D> {
    /// `(?:\[[^]\[]*])?\{@(?:link|linkcode|linkplain|tutorial)\b`.
    pub(super) fn inline_link_ahead(&self, i: usize) -> bool {
        let mut j = i;
        if self.byte(j) == b'[' {
            let mut k = j + 1;
            while k < self.len && !matches!(self.byte(k), b']' | b'[') {
                k += 1;
            }
            self.spend(k - j);
            if self.byte(k) == b']' {
                j = k + 1;
            }
        }
        self.starts(j, "{@") && self.inline_tag_name(j + 2).is_some()
    }

    fn inline_tag_name(&self, i: usize) -> Option<usize> {
        for word in ["linkcode", "linkplain", "link", "tutorial"] {
            if self.starts(i, word) && self.boundary(i + word.len()) {
                return Some(i + word.len());
            }
        }
        None
    }

    /// `(\[)[^]]+(])(?=\{@(?:link|linkcode|linkplain|tutorial))`.
    pub(super) fn doc_bracket_link(&mut self, p: usize) -> Option<usize> {
        let e = self.bracket_from(p + 1)?;
        if e == p + 1 {
            return None;
        }
        let after = e + 1;
        if !(self.starts(after, "{@") && self.inline_tag_name(after + 2).is_some()) {
            return None;
        }
        let d = S::ConstantOtherDescriptionJsdoc;
        self.token(
            p,
            p + 1,
            &[d, S::PunctuationDefinitionBracketSquareBeginJsdoc],
        );
        self.capture(Rule::Top, p + 1, e, &[d]);
        self.capture(
            Rule::Top,
            e,
            after,
            &[d, S::PunctuationDefinitionBracketSquareEndJsdoc],
        );
        Some(after)
    }

    /// `{@link …}`.
    pub(super) fn doc_inline_link(&mut self, p: usize) -> Option<usize> {
        if self.byte(p + 1) != b'@' || self.full() {
            return None;
        }
        let name_end = self.inline_tag_name(p + 2)?;
        let e = self.ws(name_end);
        self.flush(p);
        self.capture(
            Rule::JsDocInlineLink,
            p,
            p + 1,
            &[S::PunctuationDefinitionBracketCurlyBeginJsdoc],
        );
        self.capture(
            Rule::JsDocInlineLink,
            p + 1,
            p + 2,
            &[TAG, S::PunctuationDefinitionInlineTagJsdoc],
        );
        self.capture(Rule::JsDocInlineLink, p + 2, name_end, &[TAG]);
        self.finish(Rule::JsDocInlineLink, e);
        self.push(Rule::JsDocInlineLink);
        Some(e)
    }

    /// Inside `{@link …}`: the link or description right after the tag.
    pub(crate) fn doc_inline_link_rules(&mut self, p: usize) -> Option<usize> {
        if p != self.anchor {
            return None;
        }
        if self.starts(p, "http://") || self.starts(p, "https://") {
            let mut e = p;
            while e <= self.len {
                let c = self.byte(e);
                if self.starts(e, "*/") {
                    e += 2;
                } else if c == b'*' || c == b'|' || c == b'}' || self.space_at(e) {
                    break;
                } else {
                    e += self.char_len(e);
                }
            }
            if e > p {
                return Some(self.doc_link_part(p, e, S::VariableOtherLinkUnderlineJsdoc));
            }
        }
        let e = self.doc_run(p, |k| {
            matches!(self.byte(k), b'@' | b'{' | b'|' | b'}') || self.space_at(k)
        });
        if e > p {
            return Some(self.doc_link_part(p, e, S::VariableOtherDescriptionJsdoc));
        }
        None
    }

    fn doc_link_part(&mut self, p: usize, e: usize, scope: S) -> usize {
        self.flush(p);
        self.capture(Rule::Top, p, e.min(self.len), &[scope]);
        if self.byte(e) == b'|' {
            self.capture(Rule::Top, e, e + 1, &[S::PunctuationSeparatorPipeJsdoc]);
            return e + 1;
        }
        e
    }

    /// Inside `@example`: the line prefix, a caption and the code.
    pub(crate) fn doc_example_rules(&mut self, p: usize) -> Option<usize> {
        if Self::bol(p) && self.space_at(0) {
            let j = 1;
            if self.byte(j) == b'*' {
                let e = self.ws(j + 1);
                if e > j + 1 {
                    return Some(e);
                }
            }
        }
        if p == self.anchor
            && self.byte(p) == b'<'
            && self.starts(p + 1, "caption>")
            && !self.full()
        {
            let e = p + 9;
            self.flush(p);
            let tag = S::EntityNameTagInlineJsdoc;
            self.capture(
                Rule::Top,
                p,
                p + 1,
                &[tag, S::PunctuationDefinitionBracketAngleBeginJsdoc],
            );
            self.capture(Rule::Top, p + 1, e - 1, &[tag]);
            self.capture(
                Rule::Top,
                e - 1,
                e,
                &[tag, S::PunctuationDefinitionBracketAngleEndJsdoc],
            );
            self.push(Rule::JsDocCaption);
            return Some(e);
        }
        if !(matches!(self.byte(p), b'*' | b'@') || self.space_at(p)) && p <= self.len {
            let e = self.doc_run_to_star(p);
            self.flush(p);
            self.capture(Rule::Top, p, e, &[S::SourceEmbedded]);
            return Some(e);
        }
        None
    }

    /// `(?:[^*]|\*[^/])*`.
    fn doc_run_to_star(&self, i: usize) -> usize {
        let mut j = i;
        while j <= self.len {
            if self.byte(j) == b'*' {
                if self.byte(j + 1) == b'/' {
                    break;
                }
                j += 2;
            } else {
                j += self.char_len(j);
            }
        }
        j.min(self.len)
    }

    /// Inside a `{type}` of a tag: brackets nest.
    pub(crate) fn doc_type_tag_rules(&mut self, p: usize) -> Option<usize> {
        if self.byte(p) == b'{' && p == self.anchor && !self.full() {
            self.flush(p);
            self.capture(
                Rule::Top,
                p,
                p + 1,
                &[INSTANCE, S::PunctuationDefinitionBracketCurlyBeginJsdoc],
            );
            self.push(Rule::JsDocType);
            return Some(p + 1);
        }
        None
    }

    /// The names inside tags that take a type and then a name.
    pub(crate) fn doc_type_tag_names(&mut self, p: usize) -> Option<usize> {
        let n = self.doc_name(p)?;
        self.token_rule(p, n, VARIABLE)
    }

    /// The `{`…`}` and `[`…`]` groups inside a doc type.
    pub(crate) fn doc_brackets(&mut self, p: usize) -> Option<usize> {
        match self.byte(p) {
            b'{' => self.open_token(Rule::JsDocBraces, p, p + 1, &[]),
            b'[' => self.open_token(Rule::JsDocBrackets, p, p + 1, &[]),
            _ => None,
        }
    }
}
