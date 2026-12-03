//! The patterns of Blade's injection, as plain functions of the line.
//! The injection opens Blade's own rules wherever it applies
//! ([`Rule::blade_injection`](super::state::Rule::blade_injection)).
//!
//! The grammar's patterns, in order:
//!
//! 1. `\{\{--`: a comment, up to `--}}`;
//! 2. `(?<!@)\{\{\{`, 3. `(?<![@{])\{\{`, 4. `(?<!@)\{!!` and 5. `(@)\{\{`:
//!    echoes, up to `}}}`, `}}`, `!!}` and `}}`;
//! 6. a directive of [`directives::ARGS_PHP`] and its `(`, up to `)`;
//! 7. a directive of [`directives::ARGS_COMMENT`] and its `(`, up to `)`;
//! 8. a directive of [`directives::KEYWORDS`] alone;
//! 9. a directive of [`directives::BLOCKS`], after an optional `end`, alone;
//! 10. `@php` or `@setup`, up to `@endphp` or `@endsetup`;
//! 11. `@endphp` or `@endsetup` and its `(`, up to `)`;
//! 12. `@endphp` or `@endsetup` alone;
//! 13. any other directive and its `(`, up to `)`;
//! 14. any other directive alone;
//! 15. `(:[-a-z]+)(=)(")`: a bound attribute, up to `"`;
//! 16. `^(\s*)(?=<\?(?![^?]*\?>))`: the blanks before PHP that the line does
//!     not close;
//! 17. `<\?(?i:php|=)?(?![^?]*\?>)`: PHP that the line does not close;
//! 18. `<\?(?i:php|=)?`: PHP, up to `>`.
//!
//! The directives 6 to 14 need no word character, `[0-9@-Z_a-z]`, before
//! their `@`.

mod directives;
/// Blade's own expressions, answered for `oracle/onig.ts` through the
/// matchers above.
/// `oracle/blade-grammar.ts` writes them with the same ids.
#[cfg(test)]
#[cfg(all(feature = "json", feature = "lang-blade"))]
pub(crate) mod probe;
mod rules;
mod scan;

#[cfg(test)]
#[cfg(all(feature = "json", feature = "lang-blade"))]
use scan::empty_tag;
pub(super) use scan::{PhpHalt, at, begins, find, find_rules, lex_php, php_start, rules_at};

use super::state::Rule;

/// One of the injection's patterns, or of the patterns of Blade's rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Blade {
    /// 1: `{{--`.
    Comment,
    /// 2: `{{{`.
    EchoTriple,
    /// 3: `{{`.
    Echo,
    /// 4: `{!!`.
    EchoRaw,
    /// 5: `@{{`.
    EchoEscaped,
    /// 6: a directive whose `(…)` contains PHP. The value is where `(` stands.
    Directive(usize),
    /// 7 and 11: a directive whose `(…)` is a comment. The value is where `(`
    /// stands; `ends_php` is set for `@endphp(`.
    ArgumentsComment { paren: usize, ends_php: bool },
    /// 8 and 9: a directive alone, `keyword.blade`.
    Keyword,
    /// 10: `@php` or `@setup`.
    PhpSection,
    /// 12: `@endphp` or `@endsetup` alone.
    EndPhp,
    /// 13: any other directive and its `(`. The value is where `(` stands.
    Custom(usize),
    /// 14: any other directive alone.
    Function,
    /// 15: a bound attribute. The value is where `=` stands.
    Attribute(usize),
    /// 16: the blanks at the start of a line, before PHP it does not close.
    PhpWrap,
    /// 17: PHP that its line does not close.
    PhpBlock,
    /// 18: PHP, up to `>`.
    PhpLine,
    /// In a comment: the blanks at the start of a line, before PHP it does not
    /// close.
    CommentPhpWrap,
    /// In a comment: PHP that its line does not close.
    CommentPhpBlock,
    /// In a comment: PHP, up to `>`.
    CommentPhpLine,
    /// `\G(\s*)((\?))(?=>)`, the empty code of `<? ?>`. The value is where `?`
    /// stands.
    EmptyTag(usize),
    /// `\G`, which opens the code of `<? … ?>`.
    LineCode,
    /// `(` in a directive's comment.
    Paren,
    /// `[^()]+` in a directive's comment.
    ArgsText,
}

/// A rule of Blade's, as [`Rule::blade`] gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BladeRule {
    /// `{{--` up to `--}}`.
    Comment,
    /// The blanks before `<?` in a comment that the line does not close.
    CommentPhpWrap,
    /// `<?php` in a comment that the line does not close, up to `?>`.
    CommentPhpBlock,
    /// `<?php` in a comment, up to `>`.
    CommentPhpLine,
    /// The blanks before `<?` that the line does not close.
    PhpWrap,
    /// `<?php` that the line does not close, up to `?>`.
    PhpBlock,
    /// `<?php` up to `>`.
    PhpLine,
    /// The code of such a tag, up to `?` before `>`.
    PhpLineCode,
    /// `{{{` up to `}}}`.
    EchoTriple,
    /// `{{` up to `}}`.
    Echo,
    /// `{!!` up to `!!}`.
    EchoRaw,
    /// `@{{` up to `}}`.
    EchoEscaped,
    /// A directive and its PHP, up to `)`.
    Directive,
    /// Any other directive and its PHP, up to `)`.
    DirectiveCustom,
    /// A directive whose `(…)` is a comment, up to `)`.
    ArgumentsComment,
    /// `(` up to `)` in such a comment.
    Balance,
    /// `@php` up to `@endphp`.
    PhpSection,
    /// A bound attribute, up to `"`.
    Attribute,
}

impl BladeRule {
    /// Whether the rule's text is PHP, which Blade's PHP lexer takes.
    pub(super) fn holds_php(self) -> bool {
        match self {
            BladeRule::CommentPhpBlock
            | BladeRule::PhpBlock
            | BladeRule::PhpLineCode
            | BladeRule::EchoTriple
            | BladeRule::Echo
            | BladeRule::EchoRaw
            | BladeRule::EchoEscaped
            | BladeRule::Directive
            | BladeRule::DirectiveCustom
            | BladeRule::PhpSection
            | BladeRule::Attribute => true,
            BladeRule::Comment
            | BladeRule::CommentPhpWrap
            | BladeRule::CommentPhpLine
            | BladeRule::PhpWrap
            | BladeRule::PhpLine
            | BladeRule::ArgumentsComment
            | BladeRule::Balance => false,
        }
    }

    /// The end of the rule's end pattern at `p`, for a rule whose text is PHP.
    /// The PHP lexer tests it while none of its rules is open.
    pub(super) fn php_end(self, s: &[u8], p: usize) -> Option<usize> {
        let rest = s.get(p..).unwrap_or_default();
        let lit = |end: &[u8]| rest.starts_with(end).then_some(p + end.len());
        match self {
            BladeRule::CommentPhpBlock | BladeRule::PhpBlock => lit(b"?>"),
            BladeRule::PhpLineCode => (rest.starts_with(b"?>")).then_some(p + 1),
            BladeRule::EchoTriple => lit(b"}}}"),
            BladeRule::Echo | BladeRule::EchoEscaped => lit(b"}}"),
            BladeRule::EchoRaw => lit(b"!!}"),
            BladeRule::Directive | BladeRule::DirectiveCustom => lit(b")"),
            BladeRule::Attribute => lit(br#"""#),
            BladeRule::PhpSection => directives::ends_section(s, p).then_some(p),
            BladeRule::Comment
            | BladeRule::CommentPhpWrap
            | BladeRule::CommentPhpLine
            | BladeRule::PhpWrap
            | BladeRule::PhpLine
            | BladeRule::ArgumentsComment
            | BladeRule::Balance => None,
        }
    }
}

impl Rule {
    /// The rule as one of Blade's, or `None` for a rule of another grammar.
    pub(super) const fn blade(self) -> Option<BladeRule> {
        Some(match self {
            Rule::BladeComment => BladeRule::Comment,
            Rule::BladeCommentPhpWrap => BladeRule::CommentPhpWrap,
            Rule::BladeCommentPhpBlock => BladeRule::CommentPhpBlock,
            Rule::BladeCommentPhpLine => BladeRule::CommentPhpLine,
            Rule::BladePhpWrap => BladeRule::PhpWrap,
            Rule::BladePhpBlock => BladeRule::PhpBlock,
            Rule::BladePhpLine => BladeRule::PhpLine,
            Rule::BladePhpLineCode => BladeRule::PhpLineCode,
            Rule::BladeEchoTriple => BladeRule::EchoTriple,
            Rule::BladeEcho => BladeRule::Echo,
            Rule::BladeEchoRaw => BladeRule::EchoRaw,
            Rule::BladeEchoEscaped => BladeRule::EchoEscaped,
            Rule::BladeDirective => BladeRule::Directive,
            Rule::BladeDirectiveCustom => BladeRule::DirectiveCustom,
            Rule::BladeArgumentsComment => BladeRule::ArgumentsComment,
            Rule::BladeBalance => BladeRule::Balance,
            Rule::BladePhpSection => BladeRule::PhpSection,
            Rule::BladeAttribute => BladeRule::Attribute,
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
            | Rule::WrapCss
            | Rule::WrapJs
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
            | Rule::VueComponent => return None,
        })
    }
}
