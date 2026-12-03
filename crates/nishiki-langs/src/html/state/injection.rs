//! Injection eligibility and tie-breaking for HTML, ERB, and Blade rules.

use super::Rule;

impl Rule {
    /// Whether the text inside the rule sits under a scope that the
    /// grammar's injection leaves alone: a comment, or `meta.embedded`.
    pub(crate) fn shuts_out_injection(self) -> bool {
        matches!(
            self,
            Rule::Comment
                | Rule::StyleTag
                | Rule::ScriptTag
                | Rule::WrapCss
                | Rule::WrapJs
                | Rule::VueComment
                | Rule::VueCommentKeyValue
        )
    }

    /// Whether a template's injection applies inside the rule, opened where
    /// it applies as `parent` shows: not under a `comment` scope.
    /// It reads [`ERB_SHUT_OUT`] by the rule's discriminant.
    pub(crate) fn injection(self, parent: Injection) -> Injection {
        if ERB_SHUT_OUT[usize::from(self.code() & 0xff)] {
            Injection::ShutOut
        } else {
            parent
        }
    }

    /// Whether ERB's injection stays out of the rule's text, for
    /// [`ERB_SHUT_OUT`].
    const fn erb_shuts_out(self) -> bool {
        match self {
            Rule::Comment
            | Rule::ErbComment
            | Rule::JsLineComment
            | Rule::JsBlockComment
            | Rule::VueComment
            | Rule::VueCommentKeyValue => true,
            Rule::Root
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
            | Rule::WrapCss
            | Rule::WrapJs
            | Rule::StringPlain
            | Rule::StringCss
            | Rule::StringJs
            | Rule::Region
            | Rule::ErbCommentWrap
            | Rule::ErbTagWrap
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
            | Rule::VueComponent => false,
        }
    }

    /// Whether Blade's injection applies inside the rule, opened where it
    /// applies as `parent` shows, and how it ranks there.
    ///
    /// The injection has two selectors:
    /// - `text.html.php.blade - (meta.embedded | meta.tag |
    ///   comment.block.blade)`, which loses a tie;
    /// - `L:(text.html.php.blade meta.tag - (comment.block.blade |
    ///   meta.embedded.block.blade))`, which wins one.
    ///
    /// So inside a tag it leads, even in an attribute's embedded CSS or
    /// JavaScript, until a Blade comment or an `@php` section shuts it out.
    pub(crate) fn blade_injection(self, parent: Injection) -> Injection {
        match self {
            Rule::BladeComment | Rule::BladePhpSection => Injection::ShutOut,
            Rule::Cdata
            | Rule::Doctype
            | Rule::Processing
            | Rule::Tag
            | Rule::ElementStart
            | Rule::OpenStyle
            | Rule::OpenScript
            | Rule::ScriptAttributes => Injection::Leads,
            Rule::StyleTag
            | Rule::ScriptTag
            | Rule::WrapCss
            | Rule::WrapJs
            | Rule::BladePhpBlock
            | Rule::BladePhpLine
            | Rule::BladeCommentPhpWrap
            | Rule::BladeCommentPhpBlock
            | Rule::BladeCommentPhpLine => {
                if parent == Injection::Leads {
                    Injection::Leads
                } else {
                    Injection::ShutOut
                }
            }
            Rule::Root
            | Rule::Comment
            | Rule::DoctypeString
            | Rule::Element
            | Rule::StyleWrap
            | Rule::BodyCss
            | Rule::ScriptWrap
            | Rule::ScriptHead
            | Rule::ScriptJsOuter
            | Rule::BodyJs
            | Rule::ScriptTemplateOuter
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
            | Rule::BladePhpWrap
            | Rule::BladePhpLineCode
            | Rule::BladeEchoTriple
            | Rule::BladeEcho
            | Rule::BladeEchoRaw
            | Rule::BladeEchoEscaped
            | Rule::BladeDirective
            | Rule::BladeDirectiveCustom
            | Rule::BladeArgumentsComment
            | Rule::BladeBalance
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
            | Rule::VueComponent => parent,
        }
    }
}

/// [`Rule::erb_shuts_out`] by the rule's discriminant, the low byte of its
/// code.
/// A load replaces a `match` over more rules than a 64-bit mask contains,
/// which LLVM lowers to a jump table on every frame push.
/// Every byte indexes it, so the read needs no bounds check.
const ERB_SHUT_OUT: [bool; 256] = {
    let mut table = [false; 256];
    let mut i = 0;
    while i < Rule::ALL.len() {
        table[i] = Rule::ALL[i].erb_shuts_out();
        i += 1;
    }
    table
};

/// Whether a template language's injection, such as ERB's, applies to a
/// rule's text.
/// It also marks how its matches rank against the rule's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Injection {
    /// It applies, and loses a tie: a match of the rule that starts at the
    /// same place comes first.
    /// A selector without `L:` ranks an injection after the rule's patterns.
    Applies,
    /// It applies, and wins a tie: an `L:` selector ranks the injection
    /// before the rule's patterns.
    /// Blade's injection leads this way inside a `meta.tag` scope.
    Leads,
    /// It does not: the text sits under a `comment` scope.
    ShutOut,
}

impl Injection {
    /// Whether the injection's match at `at` comes before the rule's match
    /// at `candidate`.
    pub(crate) fn precedes(self, at: usize, candidate: usize) -> bool {
        match self {
            Injection::Applies | Injection::ShutOut => at < candidate,
            Injection::Leads => at <= candidate,
        }
    }
}
