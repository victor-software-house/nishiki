//! Vue rule classification, template HTML dispatch, and rule end/pattern
//! matchers.

use super::{
    Block, Directive, Element, Lang, StringOf, Template, TemplateTag, VuePattern,
    bodies::{bare_end, script_end, style_end, template_end},
    string_quote,
};
use crate::html::{
    engine::{Hit, Lexer, Pattern},
    state::{self, Rule},
};

/// A rule of Vue's, as [`Rule::vue`] names it.
/// The HTML dispatchers send every Vue rule to one out-of-line function,
/// which matches on this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::html) enum VueRule {
    Comment,
    CommentKv,
    SelfClosing,
    Block,
    Element,
    TagStuff,
    ScriptTagStuff,
    StyleTagStuff,
    ScriptStuff,
    StyleStuff,
    LangGroup,
    Body,
    BodyWhile,
    TemplateBody,
    TemplateTag,
    TemplateTagEnd,
    Capitalized,
    CapitalizedAttrs,
    Directive,
    ExprString,
    ExprBare,
    Expr,
    Component,
}

impl Rule {
    /// The Vue rule this is, or none for HTML's and ERB's own rules.
    /// Each entry to Vue's code tests it, or the feature, first.
    pub(in crate::html) const fn vue(self) -> Option<VueRule> {
        Some(match self {
            Self::VueComment => VueRule::Comment,
            Self::VueCommentKeyValue => VueRule::CommentKv,
            Self::VueSelfClosing => VueRule::SelfClosing,
            Self::VueBlock => VueRule::Block,
            Self::VueElement => VueRule::Element,
            Self::VueTagStuff => VueRule::TagStuff,
            Self::VueScriptTagStuff => VueRule::ScriptTagStuff,
            Self::VueStyleTagStuff => VueRule::StyleTagStuff,
            Self::VueScriptStuff => VueRule::ScriptStuff,
            Self::VueStyleStuff => VueRule::StyleStuff,
            Self::VueLangGroup => VueRule::LangGroup,
            Self::VueBody => VueRule::Body,
            Self::VueBodyWhile => VueRule::BodyWhile,
            Self::VueTemplateBody => VueRule::TemplateBody,
            Self::VueTemplateTag => VueRule::TemplateTag,
            Self::VueTemplateTagEnd => VueRule::TemplateTagEnd,
            Self::VueCapitalized => VueRule::Capitalized,
            Self::VueCapitalizedAttributes => VueRule::CapitalizedAttrs,
            Self::VueDirective => VueRule::Directive,
            Self::VueExpressionString => VueRule::ExprString,
            Self::VueExpressionBare => VueRule::ExprBare,
            Self::VueExpression => VueRule::Expr,
            Self::VueComponent => VueRule::Component,
            Self::Root
            | Self::Comment
            | Self::Cdata
            | Self::Doctype
            | Self::DoctypeString
            | Self::Processing
            | Self::Tag
            | Self::Element
            | Self::ElementStart
            | Self::StyleWrap
            | Self::StyleTag
            | Self::OpenStyle
            | Self::BodyCss
            | Self::ScriptWrap
            | Self::ScriptTag
            | Self::ScriptHead
            | Self::ScriptAttributes
            | Self::ScriptJsOuter
            | Self::BodyJs
            | Self::ScriptTemplateOuter
            | Self::OpenScript
            | Self::BodyTemplate
            | Self::ScriptOtherOuter
            | Self::BodyOther
            | Self::Attribute
            | Self::AttributeValue
            | Self::AttributeValueCss
            | Self::AttributeValueJs
            | Self::WrapCss
            | Self::WrapJs
            | Self::StringPlain
            | Self::StringCss
            | Self::StringJs
            | Self::JsLineComment
            | Self::JsBlockComment
            | Self::Region
            | Self::ErbCommentWrap
            | Self::ErbTagWrap
            | Self::ErbComment
            | Self::ErbBlock
            | Self::ErbLine
            | Self::BladeComment
            | Self::BladeCommentPhpWrap
            | Self::BladeCommentPhpBlock
            | Self::BladeCommentPhpLine
            | Self::BladePhpWrap
            | Self::BladePhpBlock
            | Self::BladePhpLine
            | Self::BladePhpLineCode
            | Self::BladeEchoTriple
            | Self::BladeEcho
            | Self::BladeEchoRaw
            | Self::BladeEchoEscaped
            | Self::BladeDirective
            | Self::BladeDirectiveCustom
            | Self::BladeArgumentsComment
            | Self::BladeBalance
            | Self::BladePhpSection
            | Self::BladeAttribute => return None,
        })
    }
}

impl Lexer<'_> {
    /// Vue's own patterns in a template's HTML: a nested `<template>` and a
    /// capitalized tag.
    /// html-derivative's root patterns follow them (`patterns_at`).
    #[inline(never)]
    fn vue_html_stuff(&self, p: usize) -> Option<Hit> {
        if self.at(p) == b'<' {
            if self.starts(p + 1, b"template") {
                let end = p + 9;
                if self.at(end) == b'>' {
                    return Some(
                        Hit::new(Pattern::Vue(VuePattern::TemplateTag), p, end + 1)
                            .with([0; 5], TemplateTag::Bare.bits()),
                    );
                }
                if self.ws_len(end) > 0 || self.starts(end, b"/>") {
                    return Some(
                        Hit::new(Pattern::Vue(VuePattern::TemplateTag), p, end)
                            .with([0; 5], TemplateTag::Attributes.bits()),
                    );
                }
            }
            if self.at(p + 1).is_ascii_uppercase() {
                let end = self.name_run(p + 2);
                if self.ws_len(end) > 0 || self.at(end) == b'>' || self.starts(end, b"/>") {
                    return Some(
                        Hit::new(Pattern::Vue(VuePattern::Capitalized), p, end)
                            .with([p + 1, end, 0, 0, 0], 0),
                    );
                }
            }
        }
        None
    }

    /// The end `(?=/>)|((</)(template)(?=[>\s]))` of a nested template's
    /// inside, at `p`.
    #[inline(never)]
    fn vue_template_tag_end(&self, p: usize) -> Option<Hit> {
        if self.starts(p, b"/>") {
            return Some(Hit::new(Pattern::End, p, p));
        }
        let end = p + 10;
        (self.starts(p, b"</template") && (self.at(end) == b'>' || self.ws_len(end) > 0))
            .then(|| Hit::new(Pattern::End, p, end))
    }

    /// The patterns of a nested template's inside.
    /// They are its attributes after the tag name when the start tag may hold
    /// them, then the template's HTML.
    /// The patterns at `p`, in a Vue component, of a rule that shares the
    /// root's arm.
    /// Such a rule is Vue's root, a template's body, a nested template's
    /// inside, or a block's element.
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn vue_template_patterns(&self, rule: Rule, p: usize) -> Template {
        if rule == Rule::Root || rule == Rule::VueComponent {
            return Template::Done(self.vue_root_patterns(p));
        }
        let Some(rule) = rule.vue() else {
            return Template::Root;
        };
        let tag_stuff_first = match rule {
            VueRule::Element => {
                let block = Block::from_bits(state::carried_bits(self.top().carried));
                if block != Block::Lang(Lang::Html) {
                    return Template::Done(self.vue_element_patterns(p, block));
                }
                true
            }
            VueRule::TemplateTagEnd => {
                TemplateTag::from_bits(self.top().carried) == TemplateTag::Attributes
            }
            VueRule::TemplateBody => false,
            VueRule::Comment
            | VueRule::CommentKv
            | VueRule::SelfClosing
            | VueRule::Block
            | VueRule::TagStuff
            | VueRule::ScriptTagStuff
            | VueRule::StyleTagStuff
            | VueRule::ScriptStuff
            | VueRule::StyleStuff
            | VueRule::LangGroup
            | VueRule::Body
            | VueRule::BodyWhile
            | VueRule::TemplateTag
            | VueRule::Capitalized
            | VueRule::CapitalizedAttrs
            | VueRule::Directive
            | VueRule::ExprString
            | VueRule::ExprBare
            | VueRule::Expr
            | VueRule::Component => return Template::Done(None),
        };
        if tag_stuff_first && self.g(p) {
            Template::Done(Some(Hit::new(Pattern::Zero(Rule::VueTagStuff), p, p)))
        } else {
            self.vue_html_stuff(p)
                .map_or(Template::Root, |hit| Template::Done(Some(hit)))
        }
    }

    /// The end pattern of a Vue rule at `p`.
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn vue_end_at(&self, rule: Rule, p: usize) -> Option<Hit> {
        let rule = rule.vue()?;
        let b = self.at(p);
        let one = |len: usize| Hit::new(Pattern::End, p, p + len);
        let zero = || Hit::new(Pattern::End, p, p);
        match rule {
            VueRule::Comment | VueRule::CommentKv => self.starts(p, b"-->").then(|| one(3)),
            VueRule::SelfClosing => self.starts(p, b"/>").then(|| one(2)),
            VueRule::Block => (b == b'>').then(|| one(1)),
            VueRule::Element => self.vue_element_end(p, state::name(self.top().carried)),
            VueRule::TagStuff if self.starts(p, b"/>") => Some(zero()),
            VueRule::TagStuff => (b == b'>').then(|| one(1)),
            VueRule::CapitalizedAttrs => (b == b'>' || self.starts(p, b"/>")).then(zero),
            VueRule::ScriptTagStuff => self.vue_stuff_tag_end(p, Element::Script),
            VueRule::StyleTagStuff => self.vue_stuff_tag_end(p, Element::Style),
            VueRule::ScriptStuff => script_end(self.s, p).then(zero),
            VueRule::StyleStuff => style_end(self.s, p).then(zero),
            VueRule::LangGroup => {
                let ends = match Lang::from_bits(self.top().carried) {
                    Lang::Ts | Lang::Tsx | Lang::Jsx | Lang::Coffee => script_end(self.s, p),
                    Lang::Md
                    | Lang::Html
                    | Lang::Pug
                    | Lang::Stylus
                    | Lang::Postcss
                    | Lang::Sass
                    | Lang::Css
                    | Lang::Scss
                    | Lang::Less
                    | Lang::Js
                    | Lang::Json
                    | Lang::Jsonc
                    | Lang::Json5
                    | Lang::Yaml
                    | Lang::Toml
                    | Lang::Graphql
                    | Lang::Vue => style_end(self.s, p),
                };
                ends.then(zero)
            }
            VueRule::TemplateBody => template_end(self.s, p).then(zero),
            VueRule::TemplateTag | VueRule::Capitalized => {
                if b == b'>' {
                    Some(one(1))
                } else {
                    self.starts(p, b"/>").then(|| one(2))
                }
            }
            VueRule::TemplateTagEnd => self.vue_template_tag_end(p),
            VueRule::Directive => self.vue_directive_end(p),
            VueRule::ExprString => (b == string_quote(self.top().carried)).then(|| one(1)),
            VueRule::ExprBare => bare_end(self.s.get(..self.lim).unwrap_or(self.s), p).then(zero),
            VueRule::Component => self.starts(p, b"</").then(zero),
            VueRule::Body | VueRule::BodyWhile | VueRule::Expr => None,
        }
    }

    /// The patterns of a Vue rule at `p`, but for the rules that may hold a
    /// template's HTML, which share the root's arm (`vue_template_patterns`).
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn vue_patterns_at(&self, rule: Rule, p: usize) -> Option<Hit> {
        let rule = rule.vue()?;
        let b = self.at(p);
        match rule {
            VueRule::SelfClosing => self
                .g(p)
                .then(|| Hit::new(Pattern::Zero(Rule::VueTagStuff), p, p)),
            VueRule::Block => self.vue_block_patterns(p),
            VueRule::TagStuff
            | VueRule::ScriptTagStuff
            | VueRule::StyleTagStuff
            | VueRule::CapitalizedAttrs => self.vue_attribute_patterns(p),
            VueRule::ScriptStuff => self.vue_stuff_patterns(p, Element::Script),
            VueRule::StyleStuff => self.vue_stuff_patterns(p, Element::Style),
            VueRule::LangGroup => {
                self.vue_lang_group_patterns(p, Lang::from_bits(self.top().carried))
            }
            VueRule::TemplateTag => self.g(p).then(|| {
                let tag = TemplateTag::from_bits(self.top().carried);
                Hit::new(Pattern::Vue(VuePattern::TemplateTagEnd), p, p).with([0; 5], tag.bits())
            }),
            VueRule::Capitalized => self
                .g(p)
                .then(|| Hit::new(Pattern::Zero(Rule::VueCapitalizedAttributes), p, p)),
            VueRule::Directive => {
                self.vue_directive_patterns(p, Directive::from_carried(self.top().carried))
            }
            VueRule::ExprString => match StringOf::from_carried(self.top().carried) {
                StringOf::Directive => (p > 0
                    && matches!(self.s.get(p - 1), Some(b'"' | b'\'' | b'`')))
                .then(|| Hit::new(Pattern::Zero(Rule::VueExpression), p, p)),
                StringOf::Generic | StringOf::Style => {
                    (p < self.lim).then(|| Hit::new(Pattern::Zero(Rule::VueBody), p, p))
                }
            },
            VueRule::ExprBare => (p < self.lim && !matches!(b, b'"' | b'\'' | b'`'))
                .then(|| Hit::new(Pattern::Zero(Rule::VueExpression), p, p)),
            VueRule::CommentKv => {
                (p < self.lim).then(|| Hit::new(Pattern::Zero(Rule::VueBody), p, p))
            }
            VueRule::Comment
            | VueRule::Element
            | VueRule::Body
            | VueRule::BodyWhile
            | VueRule::TemplateBody
            | VueRule::TemplateTagEnd
            | VueRule::Expr
            | VueRule::Component => None,
        }
    }
}
