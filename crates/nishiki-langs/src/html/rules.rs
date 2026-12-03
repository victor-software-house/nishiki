//! What each rule is called, and the scopes of its captures.
//! This is the data of the grammar's begin, end and match rules, apart from
//! where they match.

mod begin;
mod captures;
mod elements;
mod vue;

use super::engine::{Lexer, Part};
use super::scope::S;
use super::state::{
    AttributeRule, Category, ElementClass, Flavor, Rule, TagClass, TagRule, carried_bits, name,
};

impl Lexer<'_> {
    /// The scopes of a rule's begin and end text and everything inside it,
    /// on `base`.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per rule, in the order of the grammar"
    )]
    pub(super) fn name_stack(&mut self, base: u32, rule: Rule, carried: u32) -> u32 {
        let bits = carried_bits(carried);
        let word = name(carried);
        match rule {
            Rule::Root
            | Rule::StyleWrap
            | Rule::ScriptWrap
            | Rule::ScriptHead
            | Rule::ScriptJsOuter
            | Rule::ScriptTemplateOuter
            | Rule::ScriptOtherOuter
            | Rule::AttributeValue
            | Rule::AttributeValueCss
            | Rule::AttributeValueJs
            | Rule::BodyJs
            | Rule::Region
            | Rule::ErbCommentWrap
            | Rule::ErbTagWrap => base,
            Rule::ErbComment => self.path(base, &[S::ErbComment]),
            Rule::ErbBlock => self.path(base, &[S::ErbBlock]),
            Rule::ErbLine => self.path(base, &[S::ErbLine]),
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
            | Rule::BladeAttribute => self.blade_name_stack(base, rule),
            Rule::Comment => self.path(base, &[S::CommentBlock]),
            Rule::Cdata => self.path(base, &[S::TagCdata]),
            Rule::Doctype => self.path(base, &[S::TagDoctype]),
            Rule::DoctypeString => self.path(base, &[S::StringDouble]),
            Rule::Processing => self.path(base, &[S::TagProcessing]),
            Rule::Tag => {
                let tag = TagClass::from_bits(bits);
                let suffix = match tag.rule {
                    TagRule::Start => ".start.html",
                    TagRule::End => ".end.html",
                    TagRule::Void => ".void.html",
                    TagRule::CustomStart => return self.path(base, &[S::TagCustomStart]),
                    TagRule::CustomEnd => return self.path(base, &[S::TagCustomEnd]),
                    TagRule::Derivative => return self.path(base, &[S::TagDerivative]),
                    TagRule::Unrecognized => {
                        return self.dynamic(
                            base,
                            &[
                                Part::Lit("meta.tag.other."),
                                Part::Name(word),
                                Part::Lit(".html"),
                            ],
                        );
                    }
                };
                self.dynamic(
                    base,
                    &[
                        Part::Lit("meta.tag."),
                        Part::Lit(tag.category.word()),
                        Part::Lit("."),
                        Part::Name(word),
                        Part::Lit(suffix),
                    ],
                )
            }
            Rule::Element => {
                let element = ElementClass::from_bits(bits);
                if element.flavor == Flavor::Invalid {
                    return self.path(base, &[S::ElementOtherInvalid]);
                }
                if element.root {
                    return self.dynamic(
                        base,
                        &[
                            Part::Lit("meta.element."),
                            Part::Lit(element.category.word()),
                            Part::Lit("."),
                            Part::Name(word),
                            Part::Lit(".html"),
                        ],
                    );
                }
                self.dynamic(
                    base,
                    &[
                        Part::Lit("meta.element."),
                        Part::Lit(element.category.word()),
                        Part::Lit("."),
                        Part::Lit(element.namespace.word()),
                        Part::Lit("."),
                        Part::Name(word),
                        Part::Lit(".html"),
                    ],
                )
            }
            Rule::ElementStart => {
                let element = ElementClass::from_bits(bits);
                let scope = if element.root {
                    S::TagStartStructure
                } else if element.flavor == Flavor::Invalid {
                    S::TagOtherInvalidStart
                } else if element.flavor == Flavor::Deprecated {
                    S::TagStartOther
                } else {
                    match element.category {
                        Category::Metadata => S::TagStartMetadata,
                        Category::Structure => S::TagStartStructure,
                        Category::Inline => S::TagStartInline,
                        Category::Object => S::TagStartObject,
                        Category::Other => S::TagStartOther,
                    }
                };
                self.path(base, &[scope])
            }
            Rule::StyleTag | Rule::ScriptTag => self.path(base, &[S::Embedded]),
            Rule::OpenStyle => self.path(base, &[S::TagStyleStart]),
            Rule::OpenScript | Rule::ScriptAttributes => self.path(base, &[S::TagScriptStart]),
            Rule::BodyCss => self.path(base, &[S::SourceCss]),
            Rule::BodyTemplate => self.path(base, &[S::TextHtmlBasic]),
            Rule::BodyOther => self.path(base, &[S::SourceUnknown]),
            Rule::Attribute => {
                let prefix = match AttributeRule::from_bits(bits) {
                    AttributeRule::Style => return self.path(base, &[S::AttributeStyle]),
                    AttributeRule::Known | AttributeRule::Deprecated => "meta.attribute.",
                    AttributeRule::Event => "meta.attribute.event-handler.",
                    AttributeRule::Data => "meta.attribute.data-x.",
                    AttributeRule::Unrecognized => "meta.attribute.unrecognized.",
                };
                self.dynamic(
                    base,
                    &[Part::Lit(prefix), Part::Name(word), Part::Lit(".html")],
                )
            }
            Rule::WrapCss => self.path(base, &[S::EmbeddedLineCss]),
            Rule::WrapJs => self.path(base, &[S::EmbeddedLineJs]),
            Rule::StringPlain | Rule::StringCss | Rule::StringJs => {
                let quote = if carried == u32::from(b'"') {
                    S::StringDouble
                } else {
                    S::StringSingle
                };
                self.path(base, &[quote])
            }
            Rule::JsLineComment => self.path(base, &[S::CommentLineJs]),
            Rule::JsBlockComment => self.path(base, &[S::CommentBlockJs]),
            Rule::VueComment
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
            | Rule::VueComponent => self.vue_name_stack(base, rule, carried),
        }
    }

    /// The scopes of a rule's content only, on its name's stack.
    pub(super) fn content_stack(&mut self, name: u32, rule: Rule, carried: u32) -> u32 {
        match rule {
            Rule::VueComment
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
            | Rule::VueComponent => self.vue_content_stack(name, rule, carried),
            Rule::Cdata => self.path(name, &[S::InlineData]),
            Rule::StringCss => self.path(name, &[S::SourceCss]),
            Rule::StringJs => self.path(name, &[S::SourceJs]),
            Rule::ErbBlock | Rule::ErbLine => self.path(name, &[S::SourceRuby]),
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
            | Rule::BladeAttribute => self.blade_content_stack(name, rule),
            Rule::Root
            | Rule::Comment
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
            | Rule::WrapCss
            | Rule::WrapJs
            | Rule::StringPlain
            | Rule::JsLineComment
            | Rule::JsBlockComment
            | Rule::Region
            | Rule::ErbCommentWrap
            | Rule::ErbTagWrap
            | Rule::ErbComment => name,
        }
    }
}
