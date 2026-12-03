//! Match-rule and end-match capture emitters for HTML, ERB, Blade, and Vue.

use super::super::engine::{Frame, Hit, Lexer, Part, Pattern};
use super::super::scope::S;
use super::super::state::Rule;
#[cfg(feature = "lang-vue")]
use super::super::vue::VuePattern;

impl Lexer<'_> {
    /// Emits a match rule's text under its scopes.
    /// The group that the JavaScript lexes does not carry the scope of the
    /// group around it.
    pub(in crate::html) fn match_captures(&mut self, hit: &Hit, top: &Frame) {
        let base = top.content;
        let (start, end) = (hit.start, hit.end);
        let [from, to, semi, ..] = hit.at;
        match hit.pattern {
            Pattern::EntityNamed => {
                let word = self.intern(from, to);
                let stack = self.dynamic(
                    base,
                    &[
                        Part::Lit("constant.character.entity.named."),
                        Part::Name(word),
                        Part::Lit(".html"),
                    ],
                );
                let punctuation = self.path(stack, &[S::EntityPunctuation]);
                self.capture_stack(base, start, start + 1, punctuation);
                self.capture_stack(base, start + 1, semi, stack);
                self.capture_stack(base, semi, end, punctuation);
            }
            Pattern::EntityDecimal | Pattern::EntityHexadecimal => {
                let scope = if hit.pattern == Pattern::EntityDecimal {
                    S::EntityDecimal
                } else {
                    S::EntityHexadecimal
                };
                let stack = self.path(base, &[scope]);
                let punctuation = self.path(stack, &[S::EntityPunctuation]);
                self.capture_stack(base, start, start + 1, punctuation);
                self.capture_stack(base, start + 1, end, stack);
            }
            Pattern::EntityAmbiguous => self.capture(base, start, end, &[S::AmbiguousAmpersand]),
            Pattern::AttributeIllegal => self.capture(base, start, end, &[S::CharacterNotAllowed]),
            Pattern::EqualsIllegal => self.capture(base, start, end, &[S::UnexpectedEquals]),
            Pattern::CommentIllegal => self.capture(base, start, end, &[S::CommentIllegal]),
            Pattern::DoctypeKeyword => self.capture(base, start, end, &[S::NameTag]),
            Pattern::DoctypeWord => self.capture(base, start, end, &[S::AttributeName]),
            Pattern::Unquoted => self.capture(base, start, end, &[S::Unquoted]),
            Pattern::UnquotedCss => self.capture(base, start, end, &[S::Unquoted, S::SourceCss]),
            Pattern::UnquotedJs => {
                let stack = self.path(base, &[S::Unquoted]);
                self.javascript(start, end, stack);
            }
            Pattern::JsText => self.javascript(start, end, base),
            Pattern::ErbHash => {
                let stack = self.path(base, &[S::ErbHashComment]);
                let punctuation = self.path(stack, &[S::ErbHashPunctuation]);
                self.capture_stack(base, start, start + 1, punctuation);
                self.capture_stack(base, start + 1, end, stack);
            }
            Pattern::BladeMatch(blade) => {
                let base = self.blade_base(top.rule, top.state, top.content);
                self.blade_match_captures(base, blade, start, end);
            }
            #[cfg(feature = "lang-vue")]
            Pattern::Vue(VuePattern::Modifier) => {
                self.capture(base, start, start + 1, &[S::VueKeyValue]);
                self.capture(base, start + 1, end, &[S::VueAttributeName]);
            }
            Pattern::End
            | Pattern::Inject
            | Pattern::Zero(_)
            | Pattern::Processing
            | Pattern::Comment
            | Pattern::Doctype
            | Pattern::Cdata
            | Pattern::StyleWrap
            | Pattern::ScriptWrap
            | Pattern::Tag
            | Pattern::Element
            | Pattern::ElementVoid
            | Pattern::StyleTag
            | Pattern::ScriptTag
            | Pattern::ScriptJs
            | Pattern::Attribute
            | Pattern::Equals
            | Pattern::Quote
            | Pattern::DoctypeQuote
            | Pattern::JsLine
            | Pattern::JsBlock
            | Pattern::Erb(_)
            | Pattern::Blade(_) => {}
            #[cfg(feature = "lang-vue")]
            Pattern::Vue(
                VuePattern::CommentKv
                | VuePattern::Comment
                | VuePattern::SelfClosing
                | VuePattern::Block
                | VuePattern::Element
                | VuePattern::LangGroup
                | VuePattern::TemplateTag
                | VuePattern::TemplateTagEnd
                | VuePattern::Capitalized
                | VuePattern::DirectiveControl
                | VuePattern::DirectiveOriginal
                | VuePattern::ExprString
                | VuePattern::ExprBare
                | VuePattern::AttributeDirective
                | VuePattern::AttributeString,
            ) => {}
        }
    }

    /// Emits the capture groups of an end match, on the rule's name stack.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per rule, in the order of the grammar"
    )]
    pub(in crate::html) fn end_captures(&mut self, top: &Frame, hit: &Hit) {
        let base = top.name;
        let (start, end) = (hit.start, hit.end);
        match top.rule {
            Rule::Comment => self.capture(base, start, end, &[S::CommentPunctuation]),
            Rule::Processing => self.capture(base, start, end, &[S::TagPunctuation]),
            Rule::Cdata | Rule::Doctype | Rule::OpenStyle | Rule::OpenScript | Rule::Tag => {
                self.capture(base, start, end, &[S::TagEnd]);
            }
            Rule::ElementStart => self.capture(base, start, end, &[S::TagEnd]),
            Rule::Element => self.element_end_captures(top, hit),
            Rule::StyleWrap | Rule::ScriptWrap => {
                self.capture(base, start, end, &[S::WhitespaceTrailing]);
            }
            Rule::StyleTag => {
                let [name_start, name_end, gt, ..] = hit.at;
                let tag = self.path(base, &[S::TagStyleEnd]);
                let open = self.path(tag, &[S::TagBegin]);
                let ignored = self.path(open, &[S::CssIgnored]);
                self.capture_stack(base, start, start + 1, ignored);
                self.capture_stack(base, start + 1, start + 2, open);
                let name_stack = self.path(tag, &[S::NameTag]);
                self.capture_stack(base, name_start, name_end, name_stack);
                self.tok(tag, gt);
                let close = self.path(tag, &[S::TagEnd]);
                self.capture_stack(base, gt, end, close);
                self.tok(tag, end);
            }
            Rule::ScriptTag => {
                let tag = self.path(base, &[S::TagScriptEnd]);
                let open = self.path(tag, &[S::TagBegin]);
                self.capture_stack(base, start, start + 1, open);
                let name_stack = self.path(tag, &[S::NameTag]);
                self.capture_stack(base, start + 1, end - 1, name_stack);
                let close = self.path(tag, &[S::TagEnd]);
                self.capture_stack(base, end - 1, end, close);
            }
            Rule::ScriptJsOuter => {
                self.capture(
                    base,
                    start,
                    end,
                    &[S::TagScriptEnd, S::TagBegin, S::JsIgnored],
                );
            }
            Rule::ScriptTemplateOuter => {
                self.capture(
                    base,
                    start,
                    end,
                    &[S::TagScriptEnd, S::TagBegin, S::TextHtmlBasic],
                );
            }
            Rule::ScriptOtherOuter => {
                self.capture(base, start, end, &[S::TagScriptEnd, S::TagBegin]);
            }
            Rule::StringPlain => self.capture(base, start, end, &[S::StringEnd]),
            Rule::StringCss => self.capture(base, start, end, &[S::StringEnd, S::SourceCss]),
            Rule::StringJs => self.capture(base, start, end, &[S::StringEnd, S::SourceJs]),
            Rule::JsBlockComment if end > start => {
                self.capture(base, start, end, &[S::CommentEndJs]);
            }
            Rule::ErbCommentWrap => self.capture(base, start, end, &[S::ErbCommentTrailing]),
            Rule::ErbTagWrap => self.capture(base, start, end, &[S::ErbEmbeddedTrailing]),
            Rule::ErbComment => self.capture(base, start, end, &[S::ErbCommentEnd]),
            Rule::ErbBlock | Rule::ErbLine => {
                let gt = hit.at[0];
                self.capture(base, start, gt, &[S::ErbEnd, S::SourceRuby]);
                self.capture(base, gt, end, &[S::ErbEnd]);
            }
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
            | Rule::BladeAttribute => self.blade_end_captures(base, top.rule, start, end),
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
            | Rule::VueComponent => self.vue_end_captures(top, hit),
            Rule::JsBlockComment
            | Rule::Root
            | Rule::DoctypeString
            | Rule::BodyCss
            | Rule::ScriptHead
            | Rule::ScriptAttributes
            | Rule::BodyJs
            | Rule::BodyTemplate
            | Rule::BodyOther
            | Rule::Attribute
            | Rule::AttributeValue
            | Rule::AttributeValueCss
            | Rule::AttributeValueJs
            | Rule::WrapCss
            | Rule::WrapJs
            | Rule::JsLineComment
            | Rule::Region => {}
        }
    }
}
