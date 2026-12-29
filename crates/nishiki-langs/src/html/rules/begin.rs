//! Rule transitions and begin-match captures for HTML, ERB, Blade, and Vue.

use super::super::engine::{Frame, Hit, Lexer, Pattern, packed};
use super::super::erb::Erb;
use super::super::scope::S;
use super::super::state::{AttributeRule, Rule, TagClass, TagRule, carried_bits};

impl Lexer<'_> {
    /// The rule that a begin match opens and what the rule carries.
    /// `$1` loses its leading dots, which would make the scope invalid.
    pub(in crate::html) fn opens(&mut self, hit: &Hit, top: &Frame) -> Option<(Rule, u32)> {
        let [from, to, ..] = hit.at;
        Some(match hit.pattern {
            Pattern::Zero(Rule::ElementStart) => {
                (Rule::ElementStart, packed(carried_bits(top.carried), 0))
            }
            Pattern::Zero(rule) => (rule, 0),
            Pattern::Processing => (Rule::Processing, 0),
            Pattern::Comment => (Rule::Comment, 0),
            Pattern::Doctype => (Rule::Doctype, 0),
            Pattern::Cdata => (Rule::Cdata, 0),
            Pattern::StyleWrap => (Rule::StyleWrap, 0),
            Pattern::ScriptWrap => (Rule::ScriptWrap, 0),
            Pattern::Tag => self.tag_opens(hit, from, to),
            Pattern::Element => {
                let word = self.intern(from, to);
                (Rule::Element, packed(hit.bits, word))
            }
            Pattern::StyleTag => (Rule::StyleTag, 0),
            Pattern::ScriptTag => (Rule::ScriptTag, 0),
            Pattern::ScriptJs => (Rule::ScriptJsOuter, 0),
            Pattern::Attribute => self.attribute_opens(hit, from, to),
            Pattern::Equals => (value_rule(carried_bits(top.carried)), 0),
            Pattern::Quote => (string_rule(top.rule), hit.bits),
            Pattern::DoctypeQuote => (Rule::DoctypeString, 0),
            Pattern::JsLine => (Rule::JsLineComment, top.carried),
            Pattern::JsBlock => (Rule::JsBlockComment, top.carried),
            Pattern::Erb(erb) => (erb_rule(erb), 0),
            Pattern::Blade(blade) => (Self::blade_opens(blade)?, 0),
            #[cfg(feature = "lang-vue")]
            Pattern::Vue(pattern) => return self.vue_opens(pattern, hit),
            Pattern::End
            | Pattern::Inject
            | Pattern::ElementVoid
            | Pattern::EntityNamed
            | Pattern::EntityDecimal
            | Pattern::EntityHexadecimal
            | Pattern::EntityAmbiguous
            | Pattern::AttributeIllegal
            | Pattern::EqualsIllegal
            | Pattern::CommentIllegal
            | Pattern::DoctypeKeyword
            | Pattern::DoctypeWord
            | Pattern::Unquoted
            | Pattern::UnquotedCss
            | Pattern::UnquotedJs
            | Pattern::JsText
            | Pattern::ErbHash
            | Pattern::BladeMatch(_) => return None,
        })
    }

    /// The tag rule a `Pattern::Tag` match opens, carrying its `TagRule` and,
    /// unless it is a custom element, its interned name.
    fn tag_opens(&mut self, hit: &Hit, from: usize, to: usize) -> (Rule, u32) {
        let tag = TagClass::from_bits(hit.bits & 0x3f);
        let word = match tag.rule {
            TagRule::CustomStart | TagRule::CustomEnd => 0,
            TagRule::Start
            | TagRule::End
            | TagRule::Void
            | TagRule::Unrecognized
            | TagRule::Derivative => self.intern(from, to),
        };
        (Rule::Tag, packed(hit.bits & 0x3f, word))
    }

    /// The attribute rule a `Pattern::Attribute` match opens, carrying its
    /// `AttributeRule` and, unless it is `style`, its interned name without
    /// leading dots.
    fn attribute_opens(&mut self, hit: &Hit, from: usize, to: usize) -> (Rule, u32) {
        let from = from
            + self
                .s
                .get(from..to)
                .unwrap_or_default()
                .iter()
                .take_while(|&&b| b == b'.')
                .count();
        let word = if hit.bits == AttributeRule::Style.bits() { 0 } else { self.intern(from, to) };
        (Rule::Attribute, packed(hit.bits, word))
    }

    /// Emits the capture groups of a begin match, on the rule's name stack
    /// `frame.name`.
    pub(in crate::html) fn begin_captures(&mut self, hit: &Hit, frame: &Frame, _parent: &Frame) {
        let base = frame.name;
        let (start, end) = (hit.start, hit.end);
        let [from, to, ..] = hit.at;
        match hit.pattern {
            Pattern::Processing => {
                self.capture(base, start, start + 2, &[S::TagPunctuation]);
                self.capture(base, start + 2, end, &[S::NameTag]);
            }
            Pattern::Comment => self.capture(base, start, end, &[S::CommentPunctuation]),
            Pattern::Doctype | Pattern::Cdata => self.capture(base, start, end, &[S::TagBegin]),
            Pattern::StyleWrap | Pattern::ScriptWrap => {
                self.capture(base, start, end, &[S::WhitespaceLeading]);
            }
            Pattern::Tag => {
                self.capture(base, start, from, &[S::TagBegin]);
                let rule = TagClass::from_bits(hit.bits & 0x3f).rule;
                let scopes: &[S] = match (rule, hit.bits >> 8) {
                    (TagRule::Unrecognized, _) => &[S::NameTag, S::UnrecognizedTag],
                    (_, 1) => &[S::NameTag, S::Deprecated],
                    (_, 2) => &[S::NameTag, S::NoLongerSupported],
                    _ => &[S::NameTag],
                };
                self.capture(base, from, to, scopes);
            }
            Pattern::Element => self.element_begin_captures(hit, frame),
            Pattern::StyleTag => self.embedded_start(base, start, end, S::TagStyleStart),
            Pattern::ScriptTag => self.embedded_start(base, start, end, S::TagScriptStart),
            Pattern::ScriptJs => {
                self.capture(base, start, end, &[S::TagScriptStart, S::TagEnd]);
            }
            Pattern::Attribute => {
                let scope = if AttributeRule::from_bits(hit.bits) == AttributeRule::Deprecated {
                    S::AttributeNameDeprecated
                } else {
                    S::AttributeName
                };
                self.capture(base, start, end, &[scope]);
            }
            Pattern::Equals => self.capture(base, start, end, &[S::KeyValue]),
            Pattern::Quote => self.capture(base, start, end, &[S::StringBegin]),
            Pattern::JsLine => self.capture(base, start, end, &[S::CommentPunctuationJs]),
            Pattern::JsBlock => self.capture(base, start, end, &[S::CommentBeginJs]),
            Pattern::Erb(erb) => {
                let scope = match erb {
                    Erb::CommentWrap => S::ErbCommentLeading,
                    Erb::TagWrap => S::ErbEmbeddedLeading,
                    Erb::Comment => S::ErbCommentBegin,
                    Erb::Block | Erb::Line => S::ErbBegin,
                };
                self.capture(base, start, end, &[scope]);
            }
            Pattern::Blade(blade) => self.blade_begin_captures(base, blade, start, end),
            #[cfg(feature = "lang-vue")]
            Pattern::Vue(pattern) => self.vue_begin_captures(hit, pattern, frame),
            Pattern::End
            | Pattern::Inject
            | Pattern::Zero(_)
            | Pattern::ElementVoid
            | Pattern::DoctypeQuote
            | Pattern::EntityNamed
            | Pattern::EntityDecimal
            | Pattern::EntityHexadecimal
            | Pattern::EntityAmbiguous
            | Pattern::AttributeIllegal
            | Pattern::EqualsIllegal
            | Pattern::CommentIllegal
            | Pattern::DoctypeKeyword
            | Pattern::DoctypeWord
            | Pattern::Unquoted
            | Pattern::UnquotedCss
            | Pattern::UnquotedJs
            | Pattern::JsText
            | Pattern::ErbHash
            | Pattern::BladeMatch(_) => {}
        }
    }

    /// The begin of a `<style>` or `<script>` element: the whole match is
    /// the start tag, with the bracket and the name in it.
    fn embedded_start(&mut self, base: u32, start: usize, end: usize, tag: S) {
        let tag_stack = self.path(base, &[tag]);
        let stack = self.path(tag_stack, &[S::TagBegin]);
        self.capture_stack(base, start, start + 1, stack);
        let stack = self.path(tag_stack, &[S::NameTag]);
        self.capture_stack(base, start + 1, end, stack);
    }
}

/// The value rule that the `=` of an attribute with the rule `bits` opens.
fn value_rule(bits: u32) -> Rule {
    match AttributeRule::from_bits(bits) {
        AttributeRule::Style => Rule::AttributeValueCss,
        AttributeRule::Event => Rule::AttributeValueJs,
        AttributeRule::Known
        | AttributeRule::Data
        | AttributeRule::Deprecated
        | AttributeRule::Unrecognized => Rule::AttributeValue,
    }
}

/// The string rule that a quote opens inside `rule`.
fn string_rule(rule: Rule) -> Rule {
    match rule {
        Rule::WrapCss => Rule::StringCss,
        Rule::WrapJs => Rule::StringJs,
        Rule::Root
        | Rule::Comment
        | Rule::Cdata
        | Rule::Doctype
        | Rule::DoctypeString
        | Rule::Processing
        | Rule::Tag
        | Rule::Element
        | Rule::ElementStart
        | Rule::StyleWrap
        | Rule::StyleTag
        | Rule::OpenStyle
        | Rule::BodyCss
        | Rule::ScriptWrap
        | Rule::ScriptTag
        | Rule::ScriptHead
        | Rule::ScriptAttributes
        | Rule::ScriptJsOuter
        | Rule::BodyJs
        | Rule::ScriptTemplateOuter
        | Rule::OpenScript
        | Rule::BodyTemplate
        | Rule::ScriptOtherOuter
        | Rule::BodyOther
        | Rule::Attribute
        | Rule::AttributeValue
        | Rule::AttributeValueCss
        | Rule::AttributeValueJs
        | Rule::StringPlain
        | Rule::StringCss
        | Rule::StringJs
        | Rule::JsLineComment
        | Rule::JsBlockComment
        | Rule::Region
        | Rule::ErbCommentWrap
        | Rule::ErbTagWrap
        | Rule::ErbComment
        | Rule::ErbBlock
        | Rule::ErbLine
        | Rule::BladeComment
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
        | Rule::BladeAttribute
        | Rule::VueComment
        | Rule::VueCommentKeyValue
        | Rule::VueSelfClosing
        | Rule::VueBlock
        | Rule::VueElement
        | Rule::VueTagStuff
        | Rule::VueScriptTagStuff
        | Rule::VueStyleTagStuff
        | Rule::VueScriptStuff
        | Rule::VueStyleStuff
        | Rule::VueLangGroup
        | Rule::VueBody
        | Rule::VueBodyWhile
        | Rule::VueTemplateBody
        | Rule::VueTemplateTag
        | Rule::VueTemplateTagEnd
        | Rule::VueCapitalized
        | Rule::VueCapitalizedAttributes
        | Rule::VueDirective
        | Rule::VueExpressionString
        | Rule::VueExpressionBare
        | Rule::VueExpression
        | Rule::VueComponent => Rule::StringPlain,
    }
}

/// The rule that a pattern of ERB's injection opens.
fn erb_rule(erb: Erb) -> Rule {
    match erb {
        Erb::CommentWrap => Rule::ErbCommentWrap,
        Erb::TagWrap => Rule::ErbTagWrap,
        Erb::Comment => Rule::ErbComment,
        Erb::Block => Rule::ErbBlock,
        Erb::Line => Rule::ErbLine,
    }
}
