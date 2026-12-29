//! Vue rule scope stacks, rule openings, and begin/end captures.

#[cfg(feature = "lang-vue")]
use crate::html::engine::{Part, packed};
#[cfg(feature = "lang-vue")]
use crate::html::scope::S;
#[cfg(feature = "lang-vue")]
use crate::html::state::{carried_bits, name};
#[cfg(feature = "lang-vue")]
use crate::html::vue::Argument;
#[cfg(feature = "lang-vue")]
use crate::html::vue::Block;
#[cfg(feature = "lang-vue")]
use crate::html::vue::Directive;
#[cfg(feature = "lang-vue")]
use crate::html::vue::Lang;
#[cfg(feature = "lang-vue")]
use crate::html::vue::StringOf;
#[cfg(feature = "lang-vue")]
use crate::html::vue::{self, TemplateTag, VuePattern, VueRule};
use crate::html::{
    engine::{Frame, Hit, Lexer},
    state::Rule,
};

impl Lexer<'_> {
    /// `base`: without the `lang-vue` feature no rule is Vue's.
    #[cfg(not(feature = "lang-vue"))]
    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_ref_mut,
        reason = "it takes `self` as the Vue build's method does, so the call sites need no cfg"
    )]
    pub(super) fn vue_name_stack(&mut self, base: u32, _rule: Rule, _carried: u32) -> u32 {
        base
    }

    /// The scopes of a Vue rule's name on `base`, as [`Self::name_stack`] gives
    /// them.
    #[cfg(feature = "lang-vue")]
    #[cold]
    #[inline(never)]
    pub(super) fn vue_name_stack(&mut self, base: u32, rule: Rule, carried: u32) -> u32 {
        let Some(rule) = rule.vue() else {
            return base;
        };
        match rule {
            VueRule::Block
            | VueRule::Element
            | VueRule::ScriptStuff
            | VueRule::StyleStuff
            | VueRule::LangGroup
            | VueRule::CapitalizedAttrs
            | VueRule::ExprBare => base,
            VueRule::Comment | VueRule::CommentKv => self.path(base, &[S::VueComment]),
            VueRule::Component => self.path(base, &[S::TextHtmlVue]),
            VueRule::SelfClosing => self.path(base, &[S::SelfClosingTag]),
            VueRule::TagStuff | VueRule::ScriptTagStuff | VueRule::StyleTagStuff => {
                self.path(base, &[S::TagStuff])
            }
            VueRule::Body
                if matches!(
                    self.top().rule,
                    Rule::VueCommentKeyValue | Rule::VueExpressionString
                ) =>
            {
                base
            }
            VueRule::Body | VueRule::BodyWhile => {
                let parent = *self.top();
                let scope =
                    vue::body_lang(parent.rule, parent.carried).map_or(S::Text, vue::lang_scope);
                self.path(base, &[scope])
            }
            VueRule::TemplateBody => self.path(base, &[S::TextHtmlDerivative]),
            VueRule::TemplateTag => self.path(base, &[S::TemplateTagStart]),
            VueRule::TemplateTagEnd => self.path(base, &[S::TemplateTagEnd]),
            VueRule::Capitalized => self.dynamic(
                base,
                &[
                    Part::Lit("meta.tag.structure."),
                    Part::Name(carried),
                    Part::Lit(".start.html.vue"),
                ],
            ),
            VueRule::Directive => {
                let scope = match Directive::from_carried(carried) {
                    Directive::Control => S::DirectiveControl,
                    Directive::Original => S::DirectiveVue,
                    Directive::Generic => S::GenericAttribute,
                    Directive::Style => S::StyleAttribute,
                };
                self.path(base, &[scope])
            }
            VueRule::ExprString => match StringOf::from_carried(carried) {
                StringOf::Directive => base,
                StringOf::Generic => self.path(base, &[S::TypeParameters]),
                StringOf::Style => self.path(base, &[S::CssEmbedded]),
            },
            VueRule::Expr => self.path(base, &[S::TsEmbedded]),
        }
    }

    /// `name`: without the `lang-vue` feature no rule is Vue's.
    #[cfg(not(feature = "lang-vue"))]
    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_ref_mut,
        reason = "it takes `self` as the Vue build's method does, so the call sites need no cfg"
    )]
    pub(super) fn vue_content_stack(&mut self, name: u32, _rule: Rule, _carried: u32) -> u32 {
        name
    }

    /// The scopes of a Vue rule's content on `name`: an html block contains
    /// html-derivative.
    #[cfg(feature = "lang-vue")]
    #[cold]
    #[inline(never)]
    pub(super) fn vue_content_stack(&mut self, name: u32, rule: Rule, carried: u32) -> u32 {
        if rule.vue() == Some(VueRule::Element)
            && Block::from_bits(carried_bits(carried)) == Block::Lang(Lang::Html)
        {
            return self.path(name, &[S::TextHtmlDerivative]);
        }
        name
    }

    /// Nothing: without the `lang-vue` feature no rule is Vue's.
    #[cfg(not(feature = "lang-vue"))]
    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_ref_mut,
        reason = "it takes `self` as the Vue build's method does, so the call sites need no cfg"
    )]
    pub(super) fn vue_end_captures(&mut self, _top: &Frame, _hit: &Hit) {}

    /// The end captures of a Vue rule, as [`Self::end_captures`] emits them.
    #[cfg(feature = "lang-vue")]
    #[cold]
    #[inline(never)]
    pub(super) fn vue_end_captures(&mut self, top: &Frame, hit: &Hit) {
        let base = top.name;
        let (start, end) = (hit.start, hit.end);
        let Some(rule) = top.rule.vue() else {
            return;
        };
        match rule {
            VueRule::Comment | VueRule::CommentKv => {
                self.capture(base, start, end, &[S::VueCommentPunctuation]);
            }
            VueRule::SelfClosing
            | VueRule::Block
            | VueRule::TagStuff
            | VueRule::ScriptTagStuff
            | VueRule::StyleTagStuff
            | VueRule::TemplateTag
            | VueRule::Capitalized => self.capture(base, start, end, &[S::VueTagEnd]),
            VueRule::Element => {
                let [name_start, name_end, ..] = hit.at;
                self.capture(base, start, start + 2, &[S::VueTagBegin]);
                let stack = self.vue_tag_name(base, name(top.carried));
                self.capture_stack(base, name_start, name_end, stack);
            }
            VueRule::TemplateTagEnd if end > start => {
                self.capture(base, start, start + 2, &[S::VueTagBegin]);
                let stack = self.dynamic(base, &[Part::Lit("entity.name.tag.template.html.vue")]);
                self.capture_stack(base, start + 2, end, stack);
            }
            VueRule::ExprString => self.capture(base, start, end, &[S::VueStringEnd]),
            VueRule::TemplateTagEnd
            | VueRule::ScriptStuff
            | VueRule::StyleStuff
            | VueRule::LangGroup
            | VueRule::Body
            | VueRule::BodyWhile
            | VueRule::TemplateBody
            | VueRule::CapitalizedAttrs
            | VueRule::Directive
            | VueRule::ExprBare
            | VueRule::Expr
            | VueRule::Component => {}
        }
    }

    /// The rule a begin match of one of Vue's patterns opens, as
    /// [`Self::opens`] gives it.
    /// Without the `lang-vue` feature it opens none, and its code folds away.
    #[cfg(feature = "lang-vue")]
    #[cold]
    #[inline(never)]
    pub(super) fn vue_opens(&mut self, pattern: VuePattern, hit: &Hit) -> Option<(Rule, u32)> {
        if !cfg!(feature = "lang-vue") {
            return None;
        }
        let [from, to, ..] = hit.at;
        Some(match pattern {
            VuePattern::CommentKv => (Rule::VueCommentKeyValue, 0),
            VuePattern::Comment => (Rule::VueComment, 0),
            VuePattern::SelfClosing => (Rule::VueSelfClosing, 0),
            VuePattern::Block => (Rule::VueBlock, 0),
            VuePattern::Element => {
                let word = self.intern(from, to);
                (Rule::VueElement, packed(hit.bits, word))
            }
            VuePattern::LangGroup => (Rule::VueLangGroup, hit.bits),
            VuePattern::TemplateTag => (Rule::VueTemplateTag, hit.bits),
            VuePattern::TemplateTagEnd => (Rule::VueTemplateTagEnd, hit.bits),
            VuePattern::Capitalized => (Rule::VueCapitalized, self.intern(from, to)),
            VuePattern::DirectiveControl => (Rule::VueDirective, 1),
            VuePattern::DirectiveOriginal => (Rule::VueDirective, 0),
            VuePattern::ExprString | VuePattern::AttributeString => {
                (Rule::VueExpressionString, hit.bits)
            }
            VuePattern::ExprBare => (Rule::VueExpressionBare, 0),
            VuePattern::AttributeDirective => (Rule::VueDirective, hit.bits),
            VuePattern::Modifier => return None,
        })
    }

    /// The scope `entity.name.tag.NAME.html.vue` of a Vue block's tag name
    /// on `base`, for the interned `word`.
    #[cfg(feature = "lang-vue")]
    #[inline(never)]
    fn vue_tag_name(&mut self, base: u32, word: u32) -> u32 {
        self.dynamic(
            base,
            &[
                Part::Lit("entity.name.tag."),
                Part::Name(word),
                Part::Lit(".html.vue"),
            ],
        )
    }

    /// Emits the capture groups of a begin match of one of Vue's patterns.
    /// Without the `lang-vue` feature it emits none, and its code folds away.
    #[cfg(feature = "lang-vue")]
    #[cold]
    #[inline(never)]
    pub(super) fn vue_begin_captures(&mut self, hit: &Hit, pattern: VuePattern, frame: &Frame) {
        if !cfg!(feature = "lang-vue") {
            return;
        }
        let base = frame.name;
        let (start, end) = (hit.start, hit.end);
        let at = hit.at;
        match pattern {
            VuePattern::CommentKv => {
                self.capture(base, start, start + 4, &[S::VueCommentPunctuation]);
                self.capture(base, at[0], at[1], &[S::VueBlockTag]);
                self.capture(base, at[1], end, &[S::VueStorageClass]);
            }
            VuePattern::Comment => self.capture(base, start, end, &[S::VueCommentPunctuation]),
            VuePattern::SelfClosing => {
                self.capture(base, start, start + 1, &[S::VueTagBegin]);
                let word = self.intern(at[0], at[1]);
                let stack = self.vue_tag_name(base, word);
                self.capture_stack(base, at[0], at[1], stack);
            }
            VuePattern::Block => self.capture(base, start, end, &[S::VueTagBegin]),
            VuePattern::Element => {
                let stack = self.vue_tag_name(base, name(frame.carried));
                self.capture_stack(base, start, end, stack);
            }
            VuePattern::TemplateTag => {
                let tag = TemplateTag::from_bits(hit.bits);
                self.capture(base, start, start + 1, &[S::VueTagBegin]);
                let stack = self.dynamic(base, &[Part::Lit("entity.name.tag.template.html.vue")]);
                self.capture_stack(base, start + 1, start + 9, stack);
                if tag == TemplateTag::Bare {
                    self.capture(base, start + 9, end, &[S::VueTagEnd]);
                }
            }
            VuePattern::Capitalized => {
                self.capture(base, start, start + 1, &[S::VueTagBegin]);
                self.capture(base, at[0], at[1], &[S::VueNameTag]);
            }
            VuePattern::DirectiveControl => {
                let scope = if hit.bits == 1 { S::LoopVue } else { S::ConditionalVue };
                self.capture(base, start, end, &[scope]);
            }
            VuePattern::DirectiveOriginal => {
                let [name_end, colon_end, argument_start, argument_end, argument] = at;
                match u8::try_from(hit.bits).unwrap_or(b'v') {
                    b'.' | b':' => self.capture(base, start, name_end, &[S::ShorthandBind]),
                    b'@' => self.capture(base, start, name_end, &[S::ShorthandEvent]),
                    b'#' => self.capture(base, start, name_end, &[S::ShorthandSlot]),
                    _ => {
                        self.capture(base, start, name_end, &[S::VueAttributeName]);
                        self.capture(base, name_end, colon_end, &[S::VueKeyValue]);
                    }
                }
                match Argument::from_code(argument) {
                    Argument::Bracketed => {
                        self.capture(base, argument_start, argument_start + 1, &[S::VueKeyValue]);
                        self.vue_argument(base, argument_start + 1, argument_end);
                        self.capture(base, argument_end, argument_end + 1, &[S::VueKeyValue]);
                    }
                    Argument::Plain => {
                        self.capture(base, argument_start, argument_end, &[S::VueAttributeName]);
                    }
                    Argument::Absent => {}
                }
            }
            VuePattern::ExprString => {
                self.capture(base, start, start + 1, &[S::VueKeyValue]);
                self.capture(base, at[0], end, &[S::VueStringBegin]);
            }
            VuePattern::ExprBare => self.capture(base, start, end, &[S::VueKeyValue]),
            VuePattern::AttributeDirective => {
                let [name_end, equals, ..] = at;
                self.capture(base, start, name_end, &[S::VueAttributeName]);
                self.capture(base, equals, end, &[S::VueKeyValue]);
            }
            VuePattern::AttributeString => self.capture(base, start, end, &[S::VueStringBegin]),
            VuePattern::LangGroup | VuePattern::TemplateTagEnd | VuePattern::Modifier => {}
        }
    }
}
