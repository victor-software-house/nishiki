//! What each rule of the grammar is called, which rules apply where, and which
//! scope each of a rule's capture groups gets.

mod captures;
mod lists;

pub(crate) use captures::{Capture, capture, end_capture, match_name};
pub(crate) use lists::{end, injects_vue_fence, list_patterns, names, patterns};

use super::{scope::S, state::Container};
use crate::Language;

/// A rule that matches text: a `match` rule, or the `begin` of a rule that
/// opens a container.
/// The closing rules ([`End`]) are separate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pattern {
    // Blocks.
    /// The zero-width beginning of front matter: `\A(?=(-{3,}))`.
    FrontMatter,
    Separator,
    Heading,
    Quote,
    Bullet,
    Ordered,
    /// A fence of any language.
    /// Matching decides which of the two below it is.
    Fence,
    /// The fence rule of Shiki's `markdown-vue` injection: a `vue` fence
    /// alone.
    /// Matching makes it [`Pattern::FenceLanguage`].
    VueFence,
    FenceLanguage,
    FencePlain,
    RawBlock,
    LinkDefinition,
    Comment,
    /// A raw HTML block: `<script>`, `<style>` or `<pre>`.
    /// Its line does not close it.
    #[cfg(feature = "lang-html-derivative")]
    HtmlRaw,
    /// `(\s*|$)`.
    /// It starts the lines inside a raw HTML block.
    #[cfg(feature = "lang-html-derivative")]
    HtmlRawBody,
    /// The two other HTML blocks, whose matches are the same.
    #[cfg(feature = "lang-html-derivative")]
    HtmlBlock,
    Table,
    Paragraph,
    /// The rule inside an embedded fence that takes its lines.
    EmbedBegin,
    /// The rule inside front matter that takes its first line.
    FrontMatterBegin,
    // Inside a table.
    TablePipe,
    TableSeparator,
    TableCell,
    // Inside a paragraph.
    Setext1,
    Setext2,
    // Inside a heading's first group, one rule per level.
    Level1,
    Level2,
    Level3,
    Level4,
    Level5,
    Level6,
    // Inline.
    Ampersand,
    Bracket,
    Bold,
    Italic,
    Raw,
    Strike,
    Escape,
    ImageInline,
    ImageReference,
    LinkEmail,
    LinkInternet,
    LinkInline,
    LinkReference,
    LinkReferenceLiteral,
    LinkReferenceShortcut,
    /// The root patterns of html-derivative.
    /// A paragraph and a heading include them after the inline rules.
    #[cfg(feature = "lang-html-derivative")]
    Html,
    /// `(?=<[^>]*?>)`.
    /// Emphasis tries it first.
    #[cfg(feature = "lang-html-derivative")]
    HtmlWrap,
}

/// Where in its line a block rule is tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockPlace {
    /// `^` or `\G` matches there.
    Start,
    /// Neither matches.
    Later,
}

impl Pattern {
    /// Whether a block rule can match at a position.
    ///
    /// It takes the byte there (`at`) and the first byte after the blanks that
    /// follow (`first`). It also takes whether `^` or `\G` matches there
    /// (`place`).
    ///
    /// Every block rule but the definition starts at such a position, and each
    /// begins by testing one of the two bytes.
    /// The lexer asserts in debug builds that a rule this skips would have
    /// failed.
    pub(crate) fn opens_block(self, place: BlockPlace, at: u8, first: u8) -> bool {
        if place == BlockPlace::Later {
            return self == Self::LinkDefinition;
        }
        match self {
            Self::FrontMatter => at == b'-',
            Self::Separator => matches!(first, b'-' | b'*' | b'_'),
            Self::Heading => first == b'#',
            Self::Quote => first == b'>',
            Self::Bullet => matches!(first, b'-' | b'*' | b'+'),
            Self::Ordered => first.is_ascii_digit(),
            Self::Fence | Self::VueFence => matches!(first, b'`' | b'~'),
            Self::RawBlock => matches!(at, b' ' | b'\t'),
            Self::LinkDefinition => first == b'[',
            Self::Comment => first == b'<',
            #[cfg(feature = "lang-html-derivative")]
            Self::HtmlRaw | Self::HtmlBlock => first == b'<',
            #[cfg(feature = "lang-html-derivative")]
            Self::HtmlRawBody | Self::Html | Self::HtmlWrap => true,
            Self::Table => at == b'|',
            Self::Paragraph
            | Self::FenceLanguage
            | Self::FencePlain
            | Self::EmbedBegin
            | Self::FrontMatterBegin
            | Self::TablePipe
            | Self::TableSeparator
            | Self::TableCell
            | Self::Setext1
            | Self::Setext2
            | Self::Level1
            | Self::Level2
            | Self::Level3
            | Self::Level4
            | Self::Level5
            | Self::Level6
            | Self::Ampersand
            | Self::Bracket
            | Self::Bold
            | Self::Italic
            | Self::Raw
            | Self::Strike
            | Self::Escape
            | Self::ImageInline
            | Self::ImageReference
            | Self::LinkEmail
            | Self::LinkInternet
            | Self::LinkInline
            | Self::LinkReference
            | Self::LinkReferenceLiteral
            | Self::LinkReferenceShortcut => true,
        }
    }

    /// Whether an inline rule can start with `byte`.
    /// The lexer then tries only those that can.
    /// The block rules answer true, because they are not chosen by their first
    /// byte.
    pub(crate) fn opens_with(self, byte: u8) -> bool {
        match self {
            Self::Ampersand => byte == b'&',
            Self::Bracket | Self::LinkEmail | Self::LinkInternet => byte == b'<',
            Self::Bold | Self::Italic => matches!(byte, b'*' | b'_'),
            Self::Raw => byte == b'`',
            Self::Strike => byte == b'~',
            Self::Escape => byte == b'\\',
            Self::ImageInline | Self::ImageReference => byte == b'!',
            Self::LinkInline
            | Self::LinkReference
            | Self::LinkReferenceLiteral
            | Self::LinkReferenceShortcut => byte == b'[',
            Self::Setext1 => byte == b'=',
            Self::Setext2 => byte == b'-',
            #[cfg(feature = "lang-html-derivative")]
            Self::Html => matches!(byte, b'<' | b'&'),
            #[cfg(feature = "lang-html-derivative")]
            Self::HtmlWrap => byte == b'<',
            #[cfg(feature = "lang-html-derivative")]
            Self::HtmlRaw | Self::HtmlRawBody | Self::HtmlBlock => true,
            Self::FrontMatter
            | Self::FrontMatterBegin
            | Self::Separator
            | Self::Heading
            | Self::Quote
            | Self::Bullet
            | Self::Ordered
            | Self::Fence
            | Self::VueFence
            | Self::FenceLanguage
            | Self::FencePlain
            | Self::RawBlock
            | Self::LinkDefinition
            | Self::Comment
            | Self::Table
            | Self::Paragraph
            | Self::EmbedBegin
            | Self::TablePipe
            | Self::TableSeparator
            | Self::TableCell
            | Self::Level1
            | Self::Level2
            | Self::Level3
            | Self::Level4
            | Self::Level5
            | Self::Level6 => true,
        }
    }
}

/// The rule that closes a container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    FrontMatter,
    Fence,
    Comment,
    Bold,
    Italic,
    /// `(?i)(.*)((</)(script|style|pre)(>))`.
    /// It closes a raw HTML block.
    #[cfg(feature = "lang-html-derivative")]
    HtmlRaw,
}

/// The rules a capture group hands its text to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum List {
    /// A heading's first group: the rule for its level.
    Heading,
    /// The text of a table cell.
    Inline,
    /// The text of a heading: the inline rules, then html-derivative.
    HeadingText,
    /// The text of a link.
    LinkText,
    /// The text of a strikethrough.
    StrikeText,
}

/// The scopes each embedded language's fence adds to its text, sorted by
/// language.
/// Each adds one, except C++, whose `contentName` also names `source.cpp`.
/// Shiki's Markdown grammar has no rule that embeds TOML or GraphQL, so they
/// have none.
/// Neither has a language whose feature is off.
const EMBEDDED: &[(Language, &[S])] = &[
    #[cfg(feature = "lang-bat")]
    (Language::Bat, &[S::EmbeddedDosbatch]),
    #[cfg(feature = "lang-c")]
    (Language::C, &[S::EmbeddedC]),
    #[cfg(feature = "lang-coffee")]
    (Language::CoffeeScript, &[S::EmbeddedCoffee]),
    #[cfg(feature = "lang-cpp")]
    (Language::Cpp, &[S::EmbeddedCpp, S::SourceCpp]),
    #[cfg(feature = "lang-csharp")]
    (Language::CSharp, &[S::EmbeddedCsharp]),
    #[cfg(feature = "lang-css")]
    (Language::Css, &[S::EmbeddedCss]),
    #[cfg(feature = "lang-dart")]
    (Language::Dart, &[S::EmbeddedDart]),
    #[cfg(feature = "lang-diff")]
    (Language::Diff, &[S::EmbeddedDiff]),
    #[cfg(feature = "lang-dockerfile")]
    (Language::Dockerfile, &[S::EmbeddedDockerfile]),
    #[cfg(feature = "lang-elixir")]
    (Language::Elixir, &[S::EmbeddedElixir]),
    #[cfg(feature = "lang-git-commit")]
    (Language::GitCommit, &[S::EmbeddedGitCommit]),
    #[cfg(feature = "lang-git-rebase")]
    (Language::GitRebase, &[S::EmbeddedGitRebase]),
    #[cfg(feature = "lang-go")]
    (Language::Go, &[S::EmbeddedGo]),
    #[cfg(feature = "lang-html")]
    (Language::Html, &[S::EmbeddedHtml]),
    #[cfg(feature = "lang-ini")]
    (Language::Ini, &[S::EmbeddedIni]),
    #[cfg(feature = "lang-java")]
    (Language::Java, &[S::EmbeddedJava]),
    #[cfg(feature = "lang-javascript")]
    (Language::JavaScript, &[S::EmbeddedJavascript]),
    #[cfg(feature = "lang-json")]
    (Language::Json, &[S::EmbeddedJson]),
    #[cfg(feature = "lang-json")]
    (Language::Jsonc, &[S::EmbeddedJsonc]),
    #[cfg(feature = "lang-json")]
    (Language::Jsonl, &[S::EmbeddedJsonl]),
    #[cfg(feature = "lang-jsx")]
    (Language::Jsx, &[S::EmbeddedJavascript]),
    #[cfg(feature = "lang-julia")]
    (Language::Julia, &[S::EmbeddedJulia]),
    #[cfg(feature = "lang-latex")]
    (Language::Latex, &[S::EmbeddedLatex]),
    #[cfg(feature = "lang-less")]
    (Language::Less, &[S::EmbeddedLess]),
    #[cfg(feature = "lang-log")]
    (Language::Log, &[S::EmbeddedLog]),
    #[cfg(feature = "lang-lua")]
    (Language::Lua, &[S::EmbeddedLua]),
    #[cfg(feature = "lang-make")]
    (Language::Make, &[S::EmbeddedMake]),
    (Language::Markdown, &[S::EmbeddedMarkdown]),
    #[cfg(feature = "lang-objective-c")]
    (Language::ObjectiveC, &[S::EmbeddedObjc]),
    #[cfg(feature = "lang-perl")]
    (Language::Perl, &[S::EmbeddedPerl]),
    #[cfg(feature = "lang-php")]
    (Language::Php, &[S::EmbeddedPhp]),
    #[cfg(feature = "lang-powershell")]
    (Language::PowerShell, &[S::EmbeddedPowershell]),
    #[cfg(feature = "lang-python")]
    (Language::Python, &[S::EmbeddedPython]),
    #[cfg(feature = "lang-r")]
    (Language::R, &[S::EmbeddedR]),
    #[cfg(feature = "lang-ruby")]
    (Language::Ruby, &[S::EmbeddedRuby]),
    #[cfg(feature = "lang-rust")]
    (Language::Rust, &[S::EmbeddedRust]),
    #[cfg(feature = "lang-scala")]
    (Language::Scala, &[S::EmbeddedScala]),
    #[cfg(feature = "lang-scss")]
    (Language::Scss, &[S::EmbeddedScss]),
    #[cfg(feature = "lang-shell")]
    (Language::Shell, &[S::EmbeddedShell]),
    #[cfg(feature = "lang-sql")]
    (Language::Sql, &[S::EmbeddedSql]),
    #[cfg(feature = "lang-swift")]
    (Language::Swift, &[S::EmbeddedSwift]),
    #[cfg(feature = "lang-tsx")]
    (Language::Tsx, &[S::EmbeddedTypescriptreact]),
    #[cfg(feature = "lang-typescript")]
    (Language::TypeScript, &[S::EmbeddedTypeScript]),
    #[cfg(feature = "lang-vb")]
    (Language::Vb, &[S::EmbeddedVsNet]),
    #[cfg(feature = "lang-xml")]
    (Language::Xml, &[S::EmbeddedXml]),
    #[cfg(feature = "lang-yaml")]
    (Language::Yaml, &[S::EmbeddedYaml]),
];

/// The scopes of [`EMBEDDED`], at each language's [`Language::index`].
/// A language without a row gets none.
const BY_LANGUAGE: [&[S]; Language::ALL.len()] = {
    let mut table: [&[S]; Language::ALL.len()] = [&[]; Language::ALL.len()];
    let mut rows = EMBEDDED;
    while let Some((&(language, scopes), rest)) = rows.split_first() {
        let idx = language.index();
        if idx < table.len()
            && let Some((slot, _)) = table.split_at_mut(idx).1.split_first_mut()
        {
            *slot = scopes;
        }
        rows = rest;
    }
    table
};

/// The scopes a container adds to the text between its opening and closing.
pub(crate) fn content_name(container: Container) -> &'static [S] {
    match container {
        Container::Body(language) => BY_LANGUAGE.get(language.index()).copied().unwrap_or(&[]),
        #[cfg(feature = "lang-html")]
        Container::BodyPhp => &[S::EmbeddedPhp],
        #[cfg(feature = "lang-html")]
        Container::FencePhp => &[],
        Container::FrontMatterBody => &[S::EmbeddedFrontMatter],
        Container::Base
        | Container::Quote
        | Container::ListBullet
        | Container::ListOrdered
        | Container::Fence(_)
        | Container::FencePlain
        | Container::FrontMatter
        | Container::RawBlock
        | Container::Table
        | Container::Paragraph
        | Container::Comment
        | Container::BoldStar
        | Container::BoldUnder
        | Container::ItalicStar
        | Container::ItalicUnder
        | Container::HtmlRaw
        | Container::HtmlRawBody
        | Container::HtmlBlock
        | Container::HtmlInline
        | Container::HtmlWrap => &[],
    }
}
