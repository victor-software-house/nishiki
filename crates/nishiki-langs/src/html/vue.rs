//! The rules of the `vue` grammar that Shiki bundles, from
//! vuejs/language-tools.
//! They cover a single-file component's blocks, the tags of its template
//! that Vue names itself, and their directives.
//!
//! The grammar's injection grammars (`vue-directives`, `vue-interpolations`
//! and the style variable injection) do not apply in Shiki's output.
//! So `{{ x }}` in a template is text, and a directive on an HTML tag is an
//! HTML attribute.
//!
//! Directives apply only in the tags of Vue's own rules.
//! Those are a block's start tag, a nested `<template>`, and a tag whose name
//! starts with a capital.

mod blocks;
mod bodies;
mod directives;
mod rules;

pub(super) use bodies::{
    Lexed, VueHalt, blanks_end, body_lang, halt_at, lang_scope, never, script_end, target,
};
pub(super) use rules::VueRule;

use super::engine::Hit;

/// A language that a block names in its `lang` attribute, in the order the
/// grammar tries them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Lang {
    Md,
    Html,
    Pug,
    Stylus,
    Postcss,
    Sass,
    Css,
    Scss,
    Less,
    Js,
    Ts,
    Jsx,
    Tsx,
    Coffee,
    Json,
    Jsonc,
    Json5,
    Yaml,
    Toml,
    Graphql,
    Vue,
}

impl Lang {
    /// Every language, in the grammar's order.
    const ALL: [Self; 21] = [
        Self::Md,
        Self::Html,
        Self::Pug,
        Self::Stylus,
        Self::Postcss,
        Self::Sass,
        Self::Css,
        Self::Scss,
        Self::Less,
        Self::Js,
        Self::Ts,
        Self::Jsx,
        Self::Tsx,
        Self::Coffee,
        Self::Json,
        Self::Jsonc,
        Self::Json5,
        Self::Yaml,
        Self::Toml,
        Self::Graphql,
        Self::Vue,
    ];

    /// The values of `lang` that name the language.
    fn words(self) -> &'static [&'static [u8]] {
        match self {
            Self::Md => &[b"md"],
            Self::Html => &[b"html"],
            Self::Pug => &[b"pug"],
            Self::Stylus => &[b"stylus"],
            Self::Postcss => &[b"postcss"],
            Self::Sass => &[b"sass"],
            Self::Css => &[b"css"],
            Self::Scss => &[b"scss"],
            Self::Less => &[b"less"],
            Self::Js => &[b"js"],
            Self::Ts => &[b"ts"],
            Self::Jsx => &[b"jsx"],
            Self::Tsx => &[b"tsx"],
            Self::Coffee => &[b"coffee"],
            Self::Json => &[b"json"],
            Self::Jsonc => &[b"jsonc"],
            Self::Json5 => &[b"json5"],
            Self::Yaml => &[b"yaml"],
            Self::Toml => &[b"toml"],
            Self::Graphql => &[b"gql", b"graphql"],
            Self::Vue => &[b"vue"],
        }
    }

    /// The language a carried value's bits name.
    pub(crate) fn from_bits(bits: u32) -> Self {
        usize::try_from(bits)
            .ok()
            .and_then(|index| Self::ALL.get(index).copied())
            .unwrap_or(Self::Js)
    }

    /// The language's bits in a carried value.
    #[expect(
        clippy::as_conversions,
        reason = "a fieldless `repr(u8)` enum has no `From` impl for its discriminant"
    )]
    pub(crate) const fn bits(self) -> u32 {
        self as u32
    }

    /// Whether the grammar of the language exists here.
    /// nishiki does not lex Pug, Stylus or `PostCSS`.
    /// It lexes Sass, `CoffeeScript`, Markdown, JSON, JSON5 and TOML only with
    /// their features.
    /// vscode-textmate skips a rule whose only pattern includes a missing
    /// grammar, so such a block opens no body.
    /// Its text stays the block's.
    pub(crate) const fn has_grammar(self) -> bool {
        match self {
            Self::Pug | Self::Stylus | Self::Postcss => false,
            Self::Sass => cfg!(feature = "lang-sass"),
            Self::Coffee => cfg!(feature = "lang-coffee"),
            Self::Md => cfg!(feature = "lang-markdown"),
            Self::Json | Self::Jsonc => cfg!(feature = "lang-json"),
            Self::Json5 => cfg!(feature = "lang-json5"),
            Self::Toml => cfg!(feature = "lang-toml"),
            Self::Html
            | Self::Css
            | Self::Scss
            | Self::Less
            | Self::Js
            | Self::Ts
            | Self::Jsx
            | Self::Tsx
            | Self::Yaml
            | Self::Graphql
            | Self::Vue => true,
        }
    }

    /// Whether its body in a block ends at `</script`, as TypeScript's and
    /// TSX's do, not at any `</`.
    pub(crate) const fn ends_at_script(self) -> bool {
        matches!(self, Self::Ts | Self::Tsx)
    }
}

/// What a block's tag name opened: a block whose `lang` names a language,
/// or one of the grammar's named blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Block {
    /// A block whose `lang` attribute names a language.
    Lang(Lang),
    /// `<template>`.
    Template,
    /// `<script>`.
    Script,
    /// `<style>`.
    Style,
    /// Any other tag.
    Other,
}

impl Block {
    /// The block's bits in a carried value.
    pub(crate) fn bits(self) -> u32 {
        match self {
            Self::Lang(lang) => lang.bits(),
            Self::Template => 32,
            Self::Script => 33,
            Self::Style => 34,
            Self::Other => 35,
        }
    }

    /// The block a carried value's bits name.
    pub(crate) fn from_bits(bits: u32) -> Self {
        match bits {
            32 => Self::Template,
            33 => Self::Script,
            34 => Self::Style,
            35 => Self::Other,
            lang => Self::Lang(Lang::from_bits(lang)),
        }
    }
}

/// Which element's end a multi-line block's rules stop at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Element {
    Script,
    Style,
}

/// The directive rule that matched, which names its scope.
/// The grammar lists the rules of `generic` and `style` among its directives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Directive {
    /// `v-for`, `v-if`, `v-else-if` or `v-else`.
    Control,
    /// Any other `v-` name, or `:`, `.`, `@` or `#`.
    Original,
    /// `generic`, whose string contains TypeScript type parameters.
    Generic,
    /// `style`, whose string contains CSS.
    Style,
}

impl Directive {
    /// The directive a directive rule's carried value names.
    pub(crate) fn from_carried(carried: u32) -> Self {
        match carried {
            1 => Self::Control,
            2 => Self::Generic,
            3 => Self::Style,
            _ => Self::Original,
        }
    }

    /// The directive's carried value in its rule.
    pub(crate) const fn carried(self) -> u32 {
        match self {
            Self::Original => 0,
            Self::Control => 1,
            Self::Generic => 2,
            Self::Style => 3,
        }
    }
}

/// Whose value a quoted string of Vue's holds.
/// A string's carried value contains its quote in the low byte, and this above
/// it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StringOf {
    /// A directive's: a TypeScript expression.
    Directive,
    /// `generic`'s: TypeScript type parameters.
    Generic,
    /// `style`'s: CSS.
    Style,
}

impl StringOf {
    /// Whose value the string with `carried` holds.
    pub(crate) fn from_carried(carried: u32) -> Self {
        match carried >> 8 {
            1 => Self::Generic,
            2 => Self::Style,
            _ => Self::Directive,
        }
    }

    /// The carried value of a string that `quote` opens, containing this value.
    pub(crate) fn carried(self, quote: u8) -> u32 {
        let owner = match self {
            Self::Directive => 0,
            Self::Generic => 1,
            Self::Style => 2,
        };
        u32::from(quote) | (owner << 8)
    }
}

/// The quote of the string with `carried`.
pub(crate) fn string_quote(carried: u32) -> u8 {
    u8::try_from(carried & 0xff).unwrap_or(b'"')
}

/// A match of one of Vue's patterns.
///
/// It contains no data, so `Pattern` keeps a plain tag byte.
/// The block, language or template tag of a match is in its `Hit::bits`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VuePattern {
    /// `<!-- @name`: a comment that contains JSON.
    CommentKv,
    /// `<!--`.
    Comment,
    /// `<name` of a tag that its line closes with `/>`.
    SelfClosing,
    /// `<` of a block.
    Block,
    /// A block's tag name; its bits are the `Block`'s.
    Element,
    /// The `lang` attribute of a block whose start tag runs across lines; its
    /// bits are the `Lang`'s.
    LangGroup,
    /// `<template` of a nested template; its bits are the `TemplateTag`'s.
    TemplateTag,
    /// The inside of a nested template, from its start tag; its bits are
    /// the `TemplateTag`'s.
    TemplateTagEnd,
    /// `<Name` of a tag whose name starts with a capital.
    Capitalized,
    /// The name of a directive the grammar's control rule takes, such as
    /// `v-if`.
    DirectiveControl,
    /// The name of any other directive.
    /// Its hit's fifth slot contains the [`Argument`]'s code.
    DirectiveOriginal,
    /// `.name`: a directive's modifier.
    Modifier,
    /// `=` and the quote of a directive's value.
    ExprString,
    /// `=` before a directive's value that no quote opens.
    ExprBare,
    /// `generic=` or `style=`, the start of a rule of Vue's own.
    /// Its bits are the [`Directive`]'s carried value.
    /// Its hit's first two slots hold where the name ends and where `=` is.
    AttributeDirective,
    /// The quote of the value of `generic` or `style`.
    /// Its bits are the string's carried value ([`StringOf::carried`]).
    AttributeString,
}

/// What follows a directive's name: no argument, `[expression]`, or a plain
/// name.
/// The directive's [`Hit`] carries it in its fifth slot, as
/// [`Argument::code`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Argument {
    /// No argument.
    Absent,
    /// A dynamic argument in brackets, such as `[key]`.
    Bracketed,
    /// A plain argument, such as `click` in `@click`.
    Plain,
}

impl Argument {
    /// The argument as a [`Hit`] slot contains it.
    pub(super) const fn code(self) -> usize {
        match self {
            Self::Absent => 0,
            Self::Bracketed => 1,
            Self::Plain => 2,
        }
    }

    /// The argument that [`Argument::code`] gave `code`.
    pub(super) const fn from_code(code: usize) -> Self {
        match code {
            1 => Self::Bracketed,
            2 => Self::Plain,
            _ => Self::Absent,
        }
    }
}

/// Which of the grammar's two rules a nested `<template>` opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TemplateTag {
    /// `(<)(template)\b(>)`: a start tag with no attributes.
    Bare,
    /// `(<)(template)(?=\s|/?>)`: a start tag that may hold attributes.
    Attributes,
}

impl TemplateTag {
    pub(crate) const fn bits(self) -> u32 {
        match self {
            Self::Bare => 1,
            Self::Attributes => 2,
        }
    }

    pub(crate) const fn from_bits(bits: u32) -> Self {
        if bits == 1 { Self::Bare } else { Self::Attributes }
    }
}

/// What Vue's own patterns decide at a place of a rule that may hold a
/// template's HTML.
pub(super) enum Template {
    /// The rule's answer: a match, or none.
    Done(Option<Hit>),
    /// html-derivative's root patterns decide, after Vue's own.
    Root,
}
