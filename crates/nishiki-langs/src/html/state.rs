//! The rules the lexer opens, which are frames of the interned state, and
//! what a frame carries.

mod carried;
mod injection;

pub(crate) use carried::{
    AttributeRule, Category, ElementClass, Flavor, Namespace, TagClass, TagRule, carried_bits,
    name, pack,
};
pub(crate) use injection::Injection;

use crate::tag;

/// The high byte that marks a frame as one of the HTML lexer's.
const TAG: u16 = tag::HTML;

/// A begin/end rule of the grammar, which can stay open at the end of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Rule {
    /// Outside every rule.
    /// The carried value is [`ROOT_EMBEDDED`] or [`ROOT_DERIVATIVE_FIRST`]
    /// where another grammar embeds HTML.
    Root,
    /// `<!--` up to `-->`.
    Comment,
    /// `<![CDATA[` up to `]]>`.
    Cdata,
    /// `<!DOCTYPE` up to `>`.
    Doctype,
    /// A `"` string of a doctype.
    DoctypeString,
    /// `<?xml` up to `?>`.
    Processing,
    /// A tag of the grammar's own list, a custom element or an unrecognized
    /// tag, up to its `>`. The carried value is a [`TagClass`].
    Tag,
    /// An `svg` or `math` element, up to its end tag. The carried value is an
    /// [`ElementClass`].
    Element,
    /// The start tag of an element whose attributes the line did not hold.
    ElementStart,
    /// The leading blanks and line around a `<style>` element.
    StyleWrap,
    /// The `<style>` element itself.
    StyleTag,
    /// The start tag of a `<style>` element, up to `>`.
    OpenStyle,
    /// The CSS of a `<style>` element. The carried value is the CSS lexer's
    /// state.
    BodyCss,
    /// The leading blanks and line around a `<script>` element.
    ScriptWrap,
    /// The `<script>` element itself.
    ScriptTag,
    /// What follows `<script` up to its end tag.
    ScriptHead,
    /// The attributes of a `<script>` tag up to the `>` or a `type` that is
    /// not JavaScript.
    ScriptAttributes,
    /// A `>` up to the `<` of the end tag, around JavaScript.
    ScriptJsOuter,
    /// The JavaScript of a `<script>` element. The carried value is the lexer's
    /// state.
    BodyJs,
    /// A `<script>` whose `type` is an HTML template.
    ScriptTemplateOuter,
    /// The start tag of a `<script>` that contains a template or another type.
    OpenScript,
    /// The HTML of a template.
    BodyTemplate,
    /// A `<script>` whose `type` is neither JavaScript nor a template.
    ScriptOtherOuter,
    /// The text of such a `<script>`.
    BodyOther,
    /// An attribute, up to the next one. The carried value is an
    /// [`AttributeInfo`].
    Attribute,
    /// `=` and the value after it.
    AttributeValue,
    /// `=` and the value of a `style` attribute.
    AttributeValueCss,
    /// `=` and the value of an event handler.
    AttributeValueJs,
    /// The first value of a `style` attribute.
    WrapCss,
    /// The first value of an event handler.
    WrapJs,
    /// A quoted value. The carried value is the quote.
    StringPlain,
    /// A quoted value of a `style` attribute.
    StringCss,
    /// A quoted value of an event handler.
    StringJs,
    /// A `//` comment in an event handler. The carried value is the quote.
    JsLineComment,
    /// A `/* */` comment in an event handler. The carried value is the quote.
    JsBlockComment,
    /// The text of a capture group that the grammar tokenizes with the
    /// attribute rules. It never outlives the line.
    Region,
    /// ERB: the blanks at the start of a line, before a comment that the line
    /// does not close, up to the comment's end.
    ErbCommentWrap,
    /// ERB: the blanks at the start of a line, before code that the line does
    /// not close, up to the code's end.
    ErbTagWrap,
    /// ERB: `<%#` up to `%>`.
    ErbComment,
    /// ERB: code that its line does not close, up to `%>`. The carried value is
    /// the Ruby lexer's state.
    ErbBlock,
    /// ERB: code, up to `%>`. The carried value is the Ruby lexer's state.
    ErbLine,
    /// Vue: `<!--` up to `-->`.
    VueComment,
    /// Vue: `<!-- @name` up to `-->`.
    VueCommentKeyValue,
    /// Vue: a tag that its line closes with `/>`, up to `/>`.
    VueSelfClosing,
    /// Vue: the `<` of a block up to its `>`.
    VueBlock,
    /// Vue: a block from its tag name to its end tag. The carried value packs a
    /// [`Block`](super::vue::Block) and the interned name.
    VueElement,
    /// Vue: `meta.tag-stuff`, a start tag's attributes up to `>`.
    VueTagStuff,
    /// Vue: a multi-line `<script>` block's attributes up to `>` or a `lang`
    /// of its own.
    VueScriptTagStuff,
    /// Vue: a multi-line `<style>` block's attributes up to `>` or a `lang` of
    /// its own.
    VueStyleTagStuff,
    /// Vue: a `<script>` block's rules after its tag name.
    VueScriptStuff,
    /// Vue: a `<style>` block's rules after its tag name.
    VueStyleStuff,
    /// Vue: the rule that a `lang` opens in a multi-line block. The carried
    /// value is the [`Lang`](super::vue::Lang).
    VueLangGroup,
    /// Vue: a block's body, which its language's lexer reads. The carried value
    /// is that lexer's state.
    /// Inside a key-value comment, it is the comment's JSON, with no scope.
    VueBody,
    /// Vue: a TypeScript body that runs while no line starts with `</script`.
    /// The carried value is the lexer's state.
    VueBodyWhile,
    /// Vue: a template's HTML.
    VueTemplateBody,
    /// Vue: a nested `<template>` up to its start tag's end. The carried value
    /// is its [`TemplateTag`](super::vue::TemplateTag).
    VueTemplateTag,
    /// Vue: a nested template's inside up to `</template`. The carried value is
    /// its [`TemplateTag`](super::vue::TemplateTag).
    VueTemplateTagEnd,
    /// Vue: a tag whose name starts with a capital, up to `/?>`. The carried
    /// value is the interned name.
    VueCapitalized,
    /// Vue: the attributes of such a tag.
    VueCapitalizedAttributes,
    /// Vue: a directive and its value. The carried value is 1 for a control
    /// directive.
    VueDirective,
    /// Vue: a directive's quoted value. The carried value is the quote.
    VueExpressionString,
    /// Vue: a directive's value that no quote opened.
    VueExpressionBare,
    /// Vue: the TypeScript of a directive's value. The carried value is the
    /// lexer's state.
    VueExpression,
    /// Blade: `{{--` up to `--}}`.
    BladeComment,
    /// Blade: the blanks before `<?` in a comment, when the line does not close
    /// the tag, up to the tag's end.
    BladeCommentPhpWrap,
    /// Blade: `<?php` in a comment that the line does not close, up to `?>`.
    /// The carried value is the PHP lexer's state.
    BladeCommentPhpBlock,
    /// Blade: `<?php` in a comment, up to `>`.
    BladeCommentPhpLine,
    /// Blade: the blanks before `<?` that the line does not close, up to the
    /// tag's end.
    BladePhpWrap,
    /// Blade: `<?php` that the line does not close, up to `?>`. The carried
    /// value is the PHP lexer's state.
    BladePhpBlock,
    /// Blade: `<?php` up to `>`.
    BladePhpLine,
    /// Blade: the code of such a tag, up to `?` before `>`. The carried value
    /// is the PHP lexer's state.
    BladePhpLineCode,
    /// Blade: `{{{` up to `}}}`. The carried value is the PHP lexer's state.
    BladeEchoTriple,
    /// Blade: `{{` up to `}}`. The carried value is the PHP lexer's state.
    BladeEcho,
    /// Blade: `{!!` up to `!!}`. The carried value is the PHP lexer's state.
    BladeEchoRaw,
    /// Blade: `@{{` up to `}}`. The carried value is the PHP lexer's state.
    BladeEchoEscaped,
    /// Blade: a directive of the grammar's list and its `(`, up to `)`. The
    /// carried value is the PHP lexer's state.
    BladeDirective,
    /// Blade: any other directive and its `(`, up to `)`. The carried value is
    /// the PHP lexer's state.
    BladeDirectiveCustom,
    /// Blade: the arguments of a closing directive, such as `@endif(`, up to
    /// `)`, as `comment.blade`.
    BladeArgumentsComment,
    /// Blade: a `(` in those arguments, up to its `)`.
    BladeBalance,
    /// Blade: `@php` up to `@endphp`. The carried value is the PHP lexer's
    /// state.
    BladePhpSection,
    /// Blade: a `:name="` binding up to its `"`. The carried value is the PHP
    /// lexer's state.
    BladeAttribute,
    /// Vue: the component inside a block in `lang="vue"`, up to `</`.
    /// Its patterns are Vue's root's.
    /// It runs on the stack of the component around it, as in vscode-textmate.
    VueComponent,
}

impl Rule {
    /// The rules in code order, which [`Rule::code`] numbers.
    const ALL: [Self; 82] = [
        Self::Root,
        Self::Comment,
        Self::Cdata,
        Self::Doctype,
        Self::DoctypeString,
        Self::Processing,
        Self::Tag,
        Self::Element,
        Self::ElementStart,
        Self::StyleWrap,
        Self::StyleTag,
        Self::OpenStyle,
        Self::BodyCss,
        Self::ScriptWrap,
        Self::ScriptTag,
        Self::ScriptHead,
        Self::ScriptAttributes,
        Self::ScriptJsOuter,
        Self::BodyJs,
        Self::ScriptTemplateOuter,
        Self::OpenScript,
        Self::BodyTemplate,
        Self::ScriptOtherOuter,
        Self::BodyOther,
        Self::Attribute,
        Self::AttributeValue,
        Self::AttributeValueCss,
        Self::AttributeValueJs,
        Self::WrapCss,
        Self::WrapJs,
        Self::StringPlain,
        Self::StringCss,
        Self::StringJs,
        Self::JsLineComment,
        Self::JsBlockComment,
        Self::Region,
        Self::ErbCommentWrap,
        Self::ErbTagWrap,
        Self::ErbComment,
        Self::ErbBlock,
        Self::ErbLine,
        Self::VueComment,
        Self::VueCommentKeyValue,
        Self::VueSelfClosing,
        Self::VueBlock,
        Self::VueElement,
        Self::VueTagStuff,
        Self::VueScriptTagStuff,
        Self::VueStyleTagStuff,
        Self::VueScriptStuff,
        Self::VueStyleStuff,
        Self::VueLangGroup,
        Self::VueBody,
        Self::VueBodyWhile,
        Self::VueTemplateBody,
        Self::VueTemplateTag,
        Self::VueTemplateTagEnd,
        Self::VueCapitalized,
        Self::VueCapitalizedAttributes,
        Self::VueDirective,
        Self::VueExpressionString,
        Self::VueExpressionBare,
        Self::VueExpression,
        Self::BladeComment,
        Self::BladeCommentPhpWrap,
        Self::BladeCommentPhpBlock,
        Self::BladeCommentPhpLine,
        Self::BladePhpWrap,
        Self::BladePhpBlock,
        Self::BladePhpLine,
        Self::BladePhpLineCode,
        Self::BladeEchoTriple,
        Self::BladeEcho,
        Self::BladeEchoRaw,
        Self::BladeEchoEscaped,
        Self::BladeDirective,
        Self::BladeDirectiveCustom,
        Self::BladeArgumentsComment,
        Self::BladeBalance,
        Self::BladePhpSection,
        Self::BladeAttribute,
        Self::VueComponent,
    ];

    /// The rule as a frame stores it: the HTML tag in the high byte, the
    /// discriminant in the low one.
    #[expect(
        clippy::as_conversions,
        reason = "a fieldless `repr(u8)` enum has no `From` impl for its discriminant"
    )]
    pub(crate) const fn code(self) -> u16 {
        TAG | self as u16
    }

    /// The rule a frame's code names; [`Rule::Root`] for a code that is not
    /// the HTML lexer's.
    pub(crate) fn from_code(code: u16) -> Self {
        if code & 0xff00 != TAG {
            return Self::Root;
        }
        Self::ALL
            .get(usize::from(code & 0xff))
            .copied()
            .unwrap_or(Self::Root)
    }
}

/// The carried value of the root frame of a Markdown fence.
/// The injection of the grammar does not apply there, as it does not when
/// another grammar embeds this one.
pub(crate) const ROOT_EMBEDDED: u32 = 1;

/// The carried value of the root frame of HTML embedded in a document whose
/// grammar compiles html-derivative's rules first.
/// Such HTML sits in a Markdown fence, or in PHP or Perl inside one, also in
/// a Svelte `@component` comment.
/// The injection does not apply, as with [`ROOT_EMBEDDED`].
/// The document is lexed as [`Document::DerivativeFirst`].
///
/// [`Document::DerivativeFirst`]: super::engine::Document::DerivativeFirst
pub(crate) const ROOT_DERIVATIVE_FIRST: u32 = 2;

/// The carried value of the root frame of HTML in a Svelte document: the HTML
/// of an `@component` comment's Markdown.
/// It is [`ROOT_DERIVATIVE_FIRST`] in every way but one.
/// Svelte's grammar injects its `$` prefixes into the document's every
/// `source.js`, so a `<script>`'s JavaScript takes them.
pub(crate) const ROOT_SVELTE: u32 = 3;

/// The carried value of the root frame of the HTML of a Blade heredoc,
/// `<<<BLADE`, in Blade's PHP.
/// The heredoc's patterns are `text.html.basic` and then Blade's own rules,
/// without the PHP tags that only Blade's injection holds.
///
/// Its `meta.embedded.blade` scope shuts the injection out of every rule it
/// opens but the tags, where the injection's `L:` selector still leads.
/// The document is lexed as [`Document::Blade`].
///
/// [`Document::Blade`]: super::engine::Document::Blade
pub(crate) const ROOT_BLADE_HEREDOC: u32 = 4;

/// The carried value of the root frame of a Blade heredoc's HTML under an
/// `@php` section or a Blade comment.
/// Their scopes shut Blade's injection out of the tags too.
/// It is [`ROOT_BLADE_HEREDOC`] in every other way.
pub(crate) const ROOT_BLADE_HEREDOC_SEALED: u32 = 5;
