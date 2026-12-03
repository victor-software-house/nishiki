//! Rule pattern dispatch, attribute value scans, comment checks, and entities.

use super::super::engine::{Document, Hit, Lexer, Pattern};
use super::super::erb::{self, Erb};
use super::super::state::{self, ElementClass, Namespace, Rule, TagClass, TagRule};
#[cfg(feature = "lang-vue")]
use super::super::vue;
use super::attributes::Attributes;
use super::contains;
use crate::classes::is_ascii_space;
use crate::{html_words, utf8};

impl Lexer<'_> {
    /// No patterns: without the `lang-vue` feature no rule is Vue's.
    #[cfg(not(feature = "lang-vue"))]
    #[expect(
        clippy::unused_self,
        reason = "it takes `self` as the Vue build's method does, so the call sites need no cfg"
    )]
    fn vue_patterns_at(&self, _rule: Rule, _p: usize) -> Option<Hit> {
        None
    }

    /// The patterns of `rule` at `p`, in the grammar's order.
    /// The rule of the tags the grammar does not know is compiled first from
    /// inside the `math` rules.
    ///
    /// Its `#attribute` is therefore the `math` list wherever the rule is
    /// used.
    /// In an html-derivative document the grammar's own tag rule compiles
    /// `#attribute` first, with HTML's list, which every use then shares.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per rule, in the order of the grammar"
    )]
    pub(super) fn patterns_at(&self, rule: Rule, p: usize) -> Option<Hit> {
        let b = self.at(p);
        match rule {
            Rule::Root
            | Rule::BodyTemplate
            | Rule::VueElement
            | Rule::VueTemplateBody
            | Rule::VueTemplateTagEnd
            | Rule::VueComponent => {
                #[cfg(feature = "lang-vue")]
                if self.document == Document::Vue
                    && let vue::Template::Done(found) = self.vue_template_patterns(rule, p)
                {
                    return found;
                }
                self.root_patterns(p)
            }
            Rule::Comment => self.comment_patterns(p),
            Rule::Doctype => {
                if self.g(p)
                    && let Some(end) = self.lit_ci(p, b"doctype")
                {
                    return Some(Hit::new(Pattern::DoctypeKeyword, p, end));
                }
                if b == b'"' {
                    return Some(Hit::new(Pattern::DoctypeQuote, p, p + 1));
                }
                if p < self.lim && self.ws_len(p) == 0 && b != b'>' {
                    let mut q = p;
                    while q < self.lim && self.ws_len(q) == 0 && self.at(q) != b'>' {
                        q += utf8::char_len(self.at(q));
                    }
                    self.spend((q - p) / 8);
                    return Some(Hit::new(Pattern::DoctypeWord, p, q.min(self.lim)));
                }
                None
            }
            Rule::Processing | Rule::OpenStyle | Rule::OpenScript | Rule::ScriptAttributes => {
                self.attribute_patterns(p, Attributes::Html)
            }
            Rule::Tag => {
                let rule = TagClass::from_bits(state::carried_bits(self.top().carried)).rule;
                let which = match (rule, self.document) {
                    (TagRule::Unrecognized, Document::Html | Document::Erb) => Attributes::Math,
                    (
                        TagRule::Unrecognized,
                        Document::DerivativeFirst
                        | Document::Derivative
                        | Document::Blade
                        | Document::Vue,
                    )
                    | (
                        TagRule::Start
                        | TagRule::End
                        | TagRule::Void
                        | TagRule::CustomStart
                        | TagRule::CustomEnd
                        | TagRule::Derivative,
                        Document::Html
                        | Document::DerivativeFirst
                        | Document::Derivative
                        | Document::Erb
                        | Document::Blade
                        | Document::Vue,
                    ) => Attributes::Html,
                };
                self.attribute_patterns(p, which)
            }
            Rule::Region => {
                let which = match self.top().carried {
                    2 => Attributes::Math,
                    _ => Attributes::Svg,
                };
                self.attribute_patterns(p, which)
            }
            Rule::ElementStart => {
                let element = ElementClass::from_bits(state::carried_bits(self.top().carried));
                let which = match element.namespace {
                    Namespace::Svg => Attributes::Svg,
                    Namespace::Math => Attributes::Math,
                };
                self.attribute_patterns(p, which)
            }
            Rule::StyleWrap => self
                .g(p)
                .then(|| self.style_open(p))
                .flatten()
                .map(|end| Hit::new(Pattern::StyleTag, p, end)),
            Rule::ScriptWrap => (self.g(p) && b == b'<')
                .then(|| self.lit_ci(p + 1, b"script"))
                .flatten()
                .map(|end| Hit::new(Pattern::ScriptTag, p, end)),
            Rule::StyleTag => Some(Hit::new(
                Pattern::Zero(if self.g(p) {
                    Rule::OpenStyle
                } else {
                    Rule::BodyCss
                }),
                p,
                p,
            )),
            Rule::ScriptTag => self
                .g(p)
                .then(|| Hit::new(Pattern::Zero(Rule::ScriptHead), p, p)),
            Rule::ScriptHead => {
                if b == b'>' {
                    return Some(Hit::new(Pattern::ScriptJs, p, p + 1));
                }
                if self.g(p) {
                    return Some(Hit::new(Pattern::Zero(Rule::ScriptAttributes), p, p));
                }
                if self.script_template_ahead(p) {
                    return Some(Hit::new(Pattern::Zero(Rule::ScriptTemplateOuter), p, p));
                }
                self.lit_ci(p, b"type")
                    .map(|_| Hit::new(Pattern::Zero(Rule::ScriptOtherOuter), p, p))
            }
            Rule::ScriptJsOuter => self
                .g(p)
                .then(|| Hit::new(Pattern::Zero(Rule::BodyJs), p, p)),
            Rule::ScriptTemplateOuter => Some(Hit::new(
                Pattern::Zero(if self.g(p) {
                    Rule::OpenScript
                } else {
                    Rule::BodyTemplate
                }),
                p,
                p,
            )),
            Rule::ScriptOtherOuter => Some(Hit::new(
                Pattern::Zero(if self.g(p) {
                    Rule::OpenScript
                } else {
                    Rule::BodyOther
                }),
                p,
                p,
            )),
            Rule::Attribute => {
                let q = self.skip_ws(p);
                (q < self.lim && self.at(q) == b'=').then(|| Hit::new(Pattern::Equals, q, q + 1))
            }
            Rule::AttributeValue => {
                if let Some(end) = self.unquoted_end(p) {
                    return Some(Hit::new(Pattern::Unquoted, p, end));
                }
                if matches!(b, b'"' | b'\'') {
                    return Some(Hit::new(Pattern::Quote, p, p + 1).with([0; 5], u32::from(b)));
                }
                (b == b'=').then(|| Hit::new(Pattern::EqualsIllegal, p, p + 1))
            }
            Rule::AttributeValueCss | Rule::AttributeValueJs => {
                if self.value_starts(p) {
                    let wrap = if rule == Rule::AttributeValueCss {
                        Rule::WrapCss
                    } else {
                        Rule::WrapJs
                    };
                    return Some(Hit::new(Pattern::Zero(wrap), p, p));
                }
                (b == b'=').then(|| Hit::new(Pattern::EqualsIllegal, p, p + 1))
            }
            Rule::WrapCss | Rule::WrapJs => {
                if let Some(end) = self.unquoted_end(p) {
                    let pattern = if rule == Rule::WrapCss {
                        Pattern::UnquotedCss
                    } else {
                        Pattern::UnquotedJs
                    };
                    return Some(Hit::new(pattern, p, end));
                }
                matches!(b, b'"' | b'\'')
                    .then(|| Hit::new(Pattern::Quote, p, p + 1).with([0; 5], u32::from(b)))
            }
            Rule::StringPlain | Rule::StringCss => self.entity(p),
            Rule::StringJs => self.js_string_patterns(p),
            Rule::Element => self.element_patterns(p),
            Rule::Cdata
            | Rule::DoctypeString
            | Rule::JsLineComment
            | Rule::JsBlockComment
            | Rule::BodyOther
            | Rule::BodyCss
            | Rule::BodyJs
            | Rule::ErbComment
            | Rule::ErbBlock
            | Rule::ErbLine => None,
            Rule::ErbCommentWrap => erb::comment_begin(&self.s[..self.lim], p)
                .map(|end| Hit::new(Pattern::Erb(Erb::Comment), p, end)),
            Rule::ErbTagWrap => erb::code_begin(&self.s[..self.lim], p)
                .map(|(erb, end)| Hit::new(Pattern::Erb(erb), p, end)),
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
            | Rule::BladeAttribute => self.blade_patterns_at(rule, p),
            Rule::VueComment
            | Rule::VueCommentKeyValue
            | Rule::VueSelfClosing
            | Rule::VueBlock
            | Rule::VueTagStuff
            | Rule::VueScriptTagStuff
            | Rule::VueStyleTagStuff
            | Rule::VueScriptStuff
            | Rule::VueStyleStuff
            | Rule::VueLangGroup
            | Rule::VueBody
            | Rule::VueBodyWhile
            | Rule::VueTemplateTag
            | Rule::VueCapitalized
            | Rule::VueCapitalizedAttributes
            | Rule::VueDirective
            | Rule::VueExpressionString
            | Rule::VueExpressionBare
            | Rule::VueExpression => self.vue_patterns_at(rule, p),
        }
    }

    /// `[^"'/<=>\x60\s]|/(?!>)` as the first character of a value.
    fn value_starts(&self, p: usize) -> bool {
        if p >= self.lim {
            return false;
        }
        match self.at(p) {
            b'/' => self.at(p + 1) != b'>',
            b'<' | b'=' | b'>' | b'`' => false,
            _ => self.ws_len(p) == 0,
        }
    }

    /// The end of `([^"'/<=>\x60\s]|/(?!>))+` at `p`.
    fn unquoted_end(&self, p: usize) -> Option<usize> {
        let mut q = p;
        loop {
            if q >= self.lim {
                break;
            }
            match self.s[q] {
                b'/' if self.at(q + 1) != b'>' => q += 1,
                b'"' | b'\'' | b'/' | b'<' | b'=' | b'>' | b'`' => break,
                0x80.. => {
                    if self.ws_len(q) > 0 {
                        break;
                    }
                    q += utf8::char_len(self.s[q]);
                }
                b if is_ascii_space(b) => break,
                _ => q += 1,
            }
        }
        self.spend((q - p) / 8);
        (q > p).then_some(q.min(self.lim))
    }

    /// The patterns of a quoted value of an event handler.
    /// A run of text is `([^\n"/]|/(?![*/]))+`.
    fn js_string_patterns(&self, p: usize) -> Option<Hit> {
        let quote = u8::try_from(self.top().carried).ok()?;
        let mut q = p;
        while q < self.lim {
            let b = self.s[q];
            if b == quote {
                break;
            }
            if b == b'/' && matches!(self.at(q + 1), b'*' | b'/') {
                break;
            }
            q += utf8::char_len(b);
        }
        self.spend((q - p) / 8);
        if q > p {
            return Some(Hit::new(Pattern::JsText, p, q.min(self.lim)));
        }
        if self.starts(p, b"//") {
            return Some(Hit::new(Pattern::JsLine, p, p + 2));
        }
        self.starts(p, b"/*")
            .then(|| Hit::new(Pattern::JsBlock, p, p + 2))
    }

    /// The patterns of a comment.
    fn comment_patterns(&self, p: usize) -> Option<Hit> {
        let illegal = |len: usize| Hit::new(Pattern::CommentIllegal, p, p + len);
        if self.g(p) {
            if self.at(p) == b'>' {
                return Some(illegal(1));
            }
            if self.starts(p, b"->") {
                return Some(illegal(2));
            }
        }
        if self.starts(p, b"<!--") && self.at(p + 4) != b'>' {
            return Some(illegal(4));
        }
        self.starts(p, b"--!>").then(|| illegal(4))
    }

    // Entities.

    /// The entity patterns at `p`.
    pub(super) fn entity(&self, p: usize) -> Option<Hit> {
        if self.at(p) != b'&' {
            return None;
        }
        let next = self.at(p + 1);
        if next == b'#' {
            let hex = matches!(self.at(p + 2), b'x' | b'X');
            let digits = p + 2 + usize::from(hex);
            let mut q = digits;
            while self.at(q).is_ascii_digit() || (hex && self.at(q).is_ascii_hexdigit()) {
                q += 1;
            }
            self.spend((q - digits) / 8);
            if q > digits && self.at(q) == b';' {
                let pattern = if hex {
                    Pattern::EntityHexadecimal
                } else {
                    Pattern::EntityDecimal
                };
                return Some(Hit::new(pattern, p, q + 1));
            }
            return None;
        }
        let mut q = p + 1;
        while self.at(q).is_ascii_alphanumeric() {
            q += 1;
        }
        self.spend((q - p) / 8);
        if q == p + 1 || self.at(q) != b';' {
            return None;
        }
        if next.is_ascii_alphabetic()
            && self
                .text
                .get(p + 1..q)
                .is_some_and(|name| contains(html_words::ENTITIES, name))
        {
            return Some(Hit::new(Pattern::EntityNamed, p, q + 1).with([p + 1, q, q, 0, 0], 0));
        }
        Some(Hit::new(Pattern::EntityAmbiguous, p, p + 1))
    }
}
