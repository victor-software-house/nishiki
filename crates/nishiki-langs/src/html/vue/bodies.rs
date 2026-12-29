//! Vue embedded body lexers, halt predicates, and body scope mappings.

use super::{Block, Lang, StringOf, string_quote};
#[cfg(feature = "lang-json")]
use crate::json::Dialect as JsonDialect;
use crate::{
    classes::is_space,
    html::{
        scope::S,
        state::{self, Rule},
    },
    typescript::Dialect,
    utf8,
};

/// The length of the `\s` character at `i` of `s`, or 0 where none stands.
/// `\s` is Oniguruma's Unicode white space, such as U+00A0, as
/// [`classes::is_space`] contains it.
fn space_len(s: &[u8], i: usize) -> usize {
    utf8::char_at(s, i)
        .filter(|&(c, _)| is_space(c))
        .map_or(0, |(_, n)| n)
}

/// The end of `\s*` from `i`: the white space that stands on a line.
pub(in crate::html) fn blanks_end(s: &[u8], mut i: usize) -> usize {
    loop {
        let n = space_len(s, i);
        if n == 0 {
            return i;
        }
        i += n;
    }
}

/// `</` at `p` of `s`: the end of a block's body.
fn body_end(s: &[u8], p: usize) -> bool {
    s.get(p..).is_some_and(|rest| rest.starts_with(b"</"))
}

/// `-->` at `p` of `s`: the end of a key-value comment's JSON.
#[cfg(feature = "lang-json")]
fn comment_end(s: &[u8], p: usize) -> bool {
    s.get(p..).is_some_and(|rest| rest.starts_with(b"-->"))
}

/// `</name[>\s]` at `p` of `s`.
/// The end of the line counts as white space: Shiki's lines end in a line feed.
fn end_tag(s: &[u8], p: usize, name: &[u8]) -> bool {
    let after = p + 2 + name.len();
    body_end(s, p)
        && s.get(p + 2..after) == Some(name)
        && (s.get(after).is_none_or(|&b| b == b'>') || space_len(s, after) > 0)
}

/// `</script[>\s]` at `p` of `s`.
pub(in crate::html) fn script_end(s: &[u8], p: usize) -> bool {
    end_tag(s, p, b"script")
}

/// `</style[>\s]` at `p` of `s`.
pub(super) fn style_end(s: &[u8], p: usize) -> bool {
    end_tag(s, p, b"style")
}

/// `</template[>\s]` at `p` of `s`.
pub(super) fn template_end(s: &[u8], p: usize) -> bool {
    end_tag(s, p, b"template")
}

/// The end of the value in the string that has `carried`: its quote.
fn quote_halt(carried: u32) -> VueHalt {
    match string_quote(carried) {
        b'\'' => single_quote,
        b'`' => backtick,
        _ => double_quote,
    }
}

/// `"` at `p` of `s`: the end of a directive's value in double quotes.
fn double_quote(s: &[u8], p: usize) -> bool {
    s.get(p) == Some(&b'"')
}

/// `'` at `p` of `s`.
fn single_quote(s: &[u8], p: usize) -> bool {
    s.get(p) == Some(&b'\'')
}

/// A backtick at `p` of `s`.
fn backtick(s: &[u8], p: usize) -> bool {
    s.get(p) == Some(&b'`')
}

/// `(?=([>\s]|/>))` at `p` of `s`: the end of a directive's value that no
/// quote opened.
pub(super) fn bare_end(s: &[u8], p: usize) -> bool {
    match s.get(p) {
        Some(&b'>') | None => true,
        Some(&b'/') => s.get(p + 1) == Some(&b'>'),
        Some(_) => space_len(s, p) > 0,
    }
}

/// The lexer that reads a Vue body or directive value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::html) enum Lexed {
    Css,
    Scss,
    Less,
    /// JavaScript, TypeScript, JSX or TSX.
    Script(Dialect),
    Yaml,
    Graphql,
    /// Sass, through `Language::Sass`.
    #[cfg(feature = "lang-sass")]
    Sass,
    /// CoffeeScript, through `Language::CoffeeScript`.
    #[cfg(feature = "lang-coffee")]
    Coffee,
    /// Markdown.
    #[cfg(feature = "lang-markdown")]
    Markdown,
    /// JSON or JSONC.
    #[cfg(feature = "lang-json")]
    Json(JsonDialect),
    /// JSON5.
    #[cfg(feature = "lang-json5")]
    Json5,
    #[cfg(feature = "lang-toml")]
    Toml,
    /// A TypeScript expression: a directive's value.
    Expression,
    /// TypeScript type parameters: the value of `generic`.
    TypeParameters,
    /// CSS declarations: the value of `style`.
    StyleAttribute,
}

/// The lexer of `lang`'s body; none for a language that nishiki does not
/// lex, whose body is plain text.
fn lexed(lang: Lang) -> Option<Lexed> {
    match lang {
        Lang::Css => Some(Lexed::Css),
        Lang::Scss => Some(Lexed::Scss),
        Lang::Less => Some(Lexed::Less),
        Lang::Js => Some(Lexed::Script(Dialect::JavaScript)),
        Lang::Ts => Some(Lexed::Script(Dialect::TypeScript)),
        Lang::Jsx => Some(Lexed::Script(Dialect::Jsx)),
        Lang::Tsx => Some(Lexed::Script(Dialect::Tsx)),
        Lang::Yaml => Some(Lexed::Yaml),
        Lang::Graphql => Some(Lexed::Graphql),
        #[cfg(feature = "lang-sass")]
        Lang::Sass => Some(Lexed::Sass),
        #[cfg(not(feature = "lang-sass"))]
        Lang::Sass => None,
        #[cfg(feature = "lang-coffee")]
        Lang::Coffee => Some(Lexed::Coffee),
        #[cfg(not(feature = "lang-coffee"))]
        Lang::Coffee => None,
        #[cfg(feature = "lang-markdown")]
        Lang::Md => Some(Lexed::Markdown),
        #[cfg(feature = "lang-json")]
        Lang::Json => Some(Lexed::Json(JsonDialect::Json)),
        #[cfg(feature = "lang-json")]
        Lang::Jsonc => Some(Lexed::Json(JsonDialect::Jsonc)),
        #[cfg(feature = "lang-json5")]
        Lang::Json5 => Some(Lexed::Json5),
        #[cfg(feature = "lang-toml")]
        Lang::Toml => Some(Lexed::Toml),
        #[cfg(not(feature = "lang-markdown"))]
        Lang::Md => None,
        #[cfg(not(feature = "lang-json"))]
        Lang::Json | Lang::Jsonc => None,
        #[cfg(not(feature = "lang-json5"))]
        Lang::Json5 => None,
        #[cfg(not(feature = "lang-toml"))]
        Lang::Toml => None,
        Lang::Vue | Lang::Html | Lang::Pug | Lang::Stylus | Lang::Postcss => None,
    }
}

/// The language of the body that `parent`, a rule with `carried`, opened.
pub(in crate::html) fn body_lang(parent: Rule, carried: u32) -> Option<Lang> {
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "only four HTML rules open a typed Vue body"
    )]
    match parent {
        Rule::VueElement => match Block::from_bits(state::carried_bits(carried)) {
            Block::Lang(lang) => Some(lang),
            Block::Template | Block::Script | Block::Style | Block::Other => None,
        },
        Rule::VueScriptStuff => Some(Lang::Js),
        Rule::VueStyleStuff => Some(Lang::Css),
        Rule::VueLangGroup => Some(Lang::from_bits(carried)),
        _ => None,
    }
}

/// What reads the text of `rule`, a Vue body, directive value or comment
/// value inside `parent`, and where the text ends.
/// The answer is the lexer, if any, and the halt.
/// The halt is none for a body that runs to the end of each line.
pub(in crate::html) fn target(
    rule: Rule,
    parent: Rule,
    carried: u32,
) -> (Option<Lexed>, Option<VueHalt>) {
    match (rule, parent) {
        (Rule::VueExpression, _) => {
            let halt: VueHalt =
                if parent == Rule::VueExpressionString { quote_halt(carried) } else { bare_end };
            (Some(Lexed::Expression), Some(halt))
        }
        (_, Rule::VueExpressionString) => {
            let lexed = match StringOf::from_carried(carried) {
                StringOf::Generic => Lexed::TypeParameters,
                StringOf::Style => Lexed::StyleAttribute,
                StringOf::Directive => Lexed::Expression,
            };
            (Some(lexed), Some(quote_halt(carried)))
        }
        #[cfg(feature = "lang-json")]
        (_, Rule::VueCommentKeyValue) => (Some(Lexed::Json(JsonDialect::Json)), Some(comment_end)),
        (Rule::VueBodyWhile, _) => (body_lang(parent, carried).and_then(lexed), None),
        _ => {
            let lang = body_lang(parent, carried);
            let script_group = lang.is_some_and(|lang| {
                matches!(lang, Lang::Ts | Lang::Tsx | Lang::Jsx | Lang::Coffee)
            });
            let halt: VueHalt = if parent == Rule::VueScriptStuff
                || (parent == Rule::VueLangGroup && script_group)
                || (parent == Rule::VueElement && lang.is_some_and(Lang::ends_at_script))
            {
                script_end
            } else if parent == Rule::VueStyleStuff || parent == Rule::VueLangGroup {
                style_end
            } else {
                body_end
            };
            (lang.and_then(lexed), Some(halt))
        }
    }
}

/// Where a Vue body or directive value ends: a test of the text at a place.
pub(in crate::html) type VueHalt = fn(&[u8], usize) -> bool;

/// A halt that never stops a line, for a body that a `while` rule holds.
pub(in crate::html) fn never(_: &[u8], _: usize) -> bool {
    false
}

/// The first place at or after `from` of `s` where `halt` holds.
pub(in crate::html) fn halt_at(s: &[u8], from: usize, halt: VueHalt) -> Option<usize> {
    (from..=s.len()).find(|&at| halt(s, at))
}

/// The scope of `lang`'s body in a block.
pub(in crate::html) fn lang_scope(lang: Lang) -> S {
    match lang {
        Lang::Md => S::TextHtmlMarkdown,
        Lang::Html => S::TextHtmlDerivative,
        Lang::Pug => S::TextPug,
        Lang::Stylus => S::SourceStylus,
        Lang::Postcss => S::SourcePostcss,
        Lang::Sass => S::SourceSass,
        Lang::Css => S::SourceCss,
        Lang::Scss => S::SourceScss,
        Lang::Less => S::SourceLess,
        Lang::Js => S::SourceJs,
        Lang::Ts => S::SourceTs,
        Lang::Jsx => S::SourceJsx,
        Lang::Tsx => S::SourceTsx,
        Lang::Coffee => S::SourceCoffee,
        Lang::Json => S::SourceJson,
        Lang::Jsonc => S::SourceJsonComments,
        Lang::Json5 => S::SourceJson5,
        Lang::Yaml => S::SourceYaml,
        Lang::Toml => S::SourceToml,
        Lang::Graphql => S::SourceGraphql,
        Lang::Vue => S::TextHtmlVue,
    }
}
