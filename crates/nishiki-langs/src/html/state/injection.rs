//! Injection eligibility and tie-breaking for HTML, ERB, and Blade rules.

use super::Rule;

impl Rule {
    /// Whether the text inside the rule sits under a scope that the
    /// grammar's injection leaves alone: a comment, or `meta.embedded`.
    pub(crate) fn shuts_out_injection(self) -> bool {
        matches!(
            self,
            Self::Comment
                | Self::StyleTag
                | Self::ScriptTag
                | Self::WrapCss
                | Self::WrapJs
                | Self::VueComment
                | Self::VueCommentKeyValue
        )
    }

    /// Whether a template's injection applies inside the rule, opened where
    /// it applies as `parent` shows: not under a `comment` scope.
    /// It reads [`ERB_SHUT_OUT`] by the rule's discriminant.
    pub(crate) fn injection(self, parent: Injection) -> Injection {
        if ERB_SHUT_OUT
            .get(usize::from(self.code() & 0xff))
            .copied()
            .unwrap_or(false)
        {
            Injection::ShutOut
        } else {
            parent
        }
    }

    /// Whether ERB's injection stays out of the rule's text, for
    /// [`ERB_SHUT_OUT`].
    const fn erb_shuts_out(self) -> bool {
        match self {
            Self::Comment
            | Self::ErbComment
            | Self::JsLineComment
            | Self::JsBlockComment
            | Self::VueComment
            | Self::VueCommentKeyValue => true,
            Self::Root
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
            | Self::Region
            | Self::ErbCommentWrap
            | Self::ErbTagWrap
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
            | Self::BladeAttribute
            | Self::VueSelfClosing
            | Self::VueBlock
            | Self::VueElement
            | Self::VueTagStuff
            | Self::VueScriptTagStuff
            | Self::VueStyleTagStuff
            | Self::VueScriptStuff
            | Self::VueStyleStuff
            | Self::VueLangGroup
            | Self::VueBody
            | Self::VueBodyWhile
            | Self::VueTemplateBody
            | Self::VueTemplateTag
            | Self::VueTemplateTagEnd
            | Self::VueCapitalized
            | Self::VueCapitalizedAttributes
            | Self::VueDirective
            | Self::VueExpressionString
            | Self::VueExpressionBare
            | Self::VueExpression
            | Self::VueComponent => false,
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
            Self::BladeComment | Self::BladePhpSection => Injection::ShutOut,
            Self::Cdata
            | Self::Doctype
            | Self::Processing
            | Self::Tag
            | Self::ElementStart
            | Self::OpenStyle
            | Self::OpenScript
            | Self::ScriptAttributes => Injection::Leads,
            Self::StyleTag
            | Self::ScriptTag
            | Self::WrapCss
            | Self::WrapJs
            | Self::BladePhpBlock
            | Self::BladePhpLine
            | Self::BladeCommentPhpWrap
            | Self::BladeCommentPhpBlock
            | Self::BladeCommentPhpLine => {
                if parent == Injection::Leads {
                    Injection::Leads
                } else {
                    Injection::ShutOut
                }
            }
            Self::Root
            | Self::Comment
            | Self::DoctypeString
            | Self::Element
            | Self::StyleWrap
            | Self::BodyCss
            | Self::ScriptWrap
            | Self::ScriptHead
            | Self::ScriptJsOuter
            | Self::BodyJs
            | Self::ScriptTemplateOuter
            | Self::BodyTemplate
            | Self::ScriptOtherOuter
            | Self::BodyOther
            | Self::Attribute
            | Self::AttributeValue
            | Self::AttributeValueCss
            | Self::AttributeValueJs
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
            | Self::BladePhpWrap
            | Self::BladePhpLineCode
            | Self::BladeEchoTriple
            | Self::BladeEcho
            | Self::BladeEchoRaw
            | Self::BladeEchoEscaped
            | Self::BladeDirective
            | Self::BladeDirectiveCustom
            | Self::BladeArgumentsComment
            | Self::BladeBalance
            | Self::BladeAttribute
            | Self::VueComment
            | Self::VueCommentKeyValue
            | Self::VueSelfClosing
            | Self::VueBlock
            | Self::VueElement
            | Self::VueTagStuff
            | Self::VueScriptTagStuff
            | Self::VueStyleTagStuff
            | Self::VueScriptStuff
            | Self::VueStyleStuff
            | Self::VueLangGroup
            | Self::VueBody
            | Self::VueBodyWhile
            | Self::VueTemplateBody
            | Self::VueTemplateTag
            | Self::VueTemplateTagEnd
            | Self::VueCapitalized
            | Self::VueCapitalizedAttributes
            | Self::VueDirective
            | Self::VueExpressionString
            | Self::VueExpressionBare
            | Self::VueExpression
            | Self::VueComponent => parent,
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
    let mut rules = Rule::ALL.as_slice();
    let mut slots = table.as_mut_slice();
    while let (Some((&rule, rest_rules)), Some((slot, rest_slots))) =
        (rules.split_first(), slots.split_first_mut())
    {
        *slot = rule.erb_shuts_out();
        rules = rest_rules;
        slots = rest_slots;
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
            Self::Applies | Self::ShutOut => at < candidate,
            Self::Leads => at <= candidate,
        }
    }
}
