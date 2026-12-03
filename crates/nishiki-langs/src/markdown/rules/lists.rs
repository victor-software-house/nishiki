//! Pattern lists, closing rules and container scopes for Markdown containers.

use super::super::scope::S;
use super::super::state::Container;
use super::{End, List, Pattern};
use crate::Language;

const BLOCK: &[Pattern] = &[
    Pattern::FrontMatter,
    Pattern::Separator,
    Pattern::Heading,
    Pattern::Quote,
    Pattern::Bullet,
    Pattern::Ordered,
    Pattern::Fence,
    Pattern::RawBlock,
    Pattern::LinkDefinition,
    Pattern::Comment,
    #[cfg(feature = "lang-html-derivative")]
    Pattern::HtmlRaw,
    #[cfg(feature = "lang-html-derivative")]
    Pattern::HtmlBlock,
    Pattern::Table,
    Pattern::Paragraph,
];

const INLINE: &[Pattern] = &[
    Pattern::Ampersand,
    Pattern::Bracket,
    Pattern::Bold,
    Pattern::Italic,
    Pattern::Raw,
    Pattern::Strike,
    Pattern::Escape,
    Pattern::ImageInline,
    Pattern::ImageReference,
    Pattern::LinkEmail,
    Pattern::LinkInternet,
    Pattern::LinkInline,
    Pattern::LinkReference,
    Pattern::LinkReferenceLiteral,
    Pattern::LinkReferenceShortcut,
];

const HEADING_TEXT: &[Pattern] = &[
    Pattern::Ampersand,
    Pattern::Bracket,
    Pattern::Bold,
    Pattern::Italic,
    Pattern::Raw,
    Pattern::Strike,
    Pattern::Escape,
    Pattern::ImageInline,
    Pattern::ImageReference,
    Pattern::LinkEmail,
    Pattern::LinkInternet,
    Pattern::LinkInline,
    Pattern::LinkReference,
    Pattern::LinkReferenceLiteral,
    Pattern::LinkReferenceShortcut,
    #[cfg(feature = "lang-html-derivative")]
    Pattern::Html,
];

const PARAGRAPH: &[Pattern] = &[
    Pattern::Ampersand,
    Pattern::Bracket,
    Pattern::Bold,
    Pattern::Italic,
    Pattern::Raw,
    Pattern::Strike,
    Pattern::Escape,
    Pattern::ImageInline,
    Pattern::ImageReference,
    Pattern::LinkEmail,
    Pattern::LinkInternet,
    Pattern::LinkInline,
    Pattern::LinkReference,
    Pattern::LinkReferenceLiteral,
    Pattern::LinkReferenceShortcut,
    #[cfg(feature = "lang-html-derivative")]
    Pattern::Html,
    Pattern::Setext1,
    Pattern::Setext2,
];

const BOLD: &[Pattern] = &[
    #[cfg(feature = "lang-html-derivative")]
    Pattern::HtmlWrap,
    Pattern::Escape,
    Pattern::Ampersand,
    Pattern::Bracket,
    Pattern::Raw,
    Pattern::Bold,
    Pattern::Italic,
    Pattern::ImageInline,
    Pattern::LinkInline,
    Pattern::LinkInternet,
    Pattern::LinkEmail,
    Pattern::ImageReference,
    Pattern::LinkReferenceLiteral,
    Pattern::LinkReference,
    Pattern::LinkReferenceShortcut,
    Pattern::Strike,
];

const ITALIC: &[Pattern] = &[
    #[cfg(feature = "lang-html-derivative")]
    Pattern::HtmlWrap,
    Pattern::Escape,
    Pattern::Ampersand,
    Pattern::Bracket,
    Pattern::Raw,
    Pattern::Bold,
    Pattern::ImageInline,
    Pattern::LinkInline,
    Pattern::LinkInternet,
    Pattern::LinkEmail,
    Pattern::ImageReference,
    Pattern::LinkReferenceLiteral,
    Pattern::LinkReference,
    Pattern::LinkReferenceShortcut,
    Pattern::Strike,
];

const STRIKE_TEXT: &[Pattern] = &[
    #[cfg(feature = "lang-html-derivative")]
    Pattern::HtmlWrap,
    Pattern::Escape,
    Pattern::Ampersand,
    Pattern::Bracket,
    Pattern::Raw,
    Pattern::Bold,
    Pattern::Italic,
    Pattern::ImageInline,
    Pattern::LinkInline,
    Pattern::LinkInternet,
    Pattern::LinkEmail,
    Pattern::ImageReference,
    Pattern::LinkReferenceLiteral,
    Pattern::LinkReference,
    Pattern::LinkReferenceShortcut,
];

const LINK_TEXT: &[Pattern] = &[
    Pattern::Raw,
    Pattern::Bold,
    Pattern::Italic,
    Pattern::Strike,
    Pattern::ImageInline,
];

const HEADING: &[Pattern] = &[
    Pattern::Level6,
    Pattern::Level5,
    Pattern::Level4,
    Pattern::Level3,
    Pattern::Level2,
    Pattern::Level1,
];

const TABLE: &[Pattern] = &[
    Pattern::TablePipe,
    Pattern::TableSeparator,
    Pattern::TableCell,
];

/// Whether Vue's `markdown-vue` injection reaches the text of `container`
/// with its fence rule alone.
/// That text is a fence's body, or a block that another language lexes.
/// The injection applies wherever the scopes hold `text.html.markdown`.
pub(crate) const fn injects_vue_fence(container: Container) -> bool {
    if !cfg!(feature = "lang-vue") {
        return false;
    }
    match container {
        Container::Body(language) => !matches!(language, Language::Markdown),
        #[cfg(feature = "lang-html")]
        Container::BodyPhp => true,
        Container::FencePlain
        | Container::FrontMatterBody
        | Container::HtmlRawBody
        | Container::HtmlBlock => true,
        #[cfg(feature = "lang-html")]
        Container::FencePhp => false,
        Container::Base
        | Container::Quote
        | Container::ListBullet
        | Container::ListOrdered
        | Container::Fence(_)
        | Container::RawBlock
        | Container::Table
        | Container::Paragraph
        | Container::Comment
        | Container::BoldStar
        | Container::BoldUnder
        | Container::ItalicStar
        | Container::ItalicUnder
        | Container::FrontMatter
        | Container::HtmlRaw
        | Container::HtmlInline
        | Container::HtmlWrap => false,
    }
}

/// The rules that apply inside a container.
pub(crate) fn patterns(container: Container) -> &'static [Pattern] {
    if injects_vue_fence(container) {
        return &[Pattern::VueFence];
    }
    match container {
        Container::Fence(_) => &[Pattern::EmbedBegin],
        #[cfg(feature = "lang-html")]
        Container::FencePhp => &[Pattern::EmbedBegin],
        #[cfg(feature = "lang-html")]
        Container::BodyPhp => &[],
        Container::FrontMatter => &[Pattern::FrontMatterBegin],
        Container::Base | Container::Quote | Container::ListBullet | Container::ListOrdered => {
            BLOCK
        }
        Container::Body(language) => {
            if language == Language::Markdown {
                BLOCK
            } else {
                &[]
            }
        }
        Container::FencePlain
        | Container::FrontMatterBody
        | Container::RawBlock
        | Container::Comment => &[],
        #[cfg(feature = "lang-html-derivative")]
        Container::HtmlRaw => &[Pattern::HtmlRawBody],
        #[cfg(not(feature = "lang-html-derivative"))]
        Container::HtmlRaw => &[],
        Container::HtmlRawBody
        | Container::HtmlBlock
        | Container::HtmlInline
        | Container::HtmlWrap => &[],
        Container::Table => TABLE,
        Container::Paragraph => PARAGRAPH,
        Container::BoldStar | Container::BoldUnder => BOLD,
        Container::ItalicStar | Container::ItalicUnder => ITALIC,
    }
}

/// The rules that a capture group's text is handed to.
pub(crate) fn list_patterns(list: List) -> &'static [Pattern] {
    match list {
        List::Heading => HEADING,
        List::Inline => INLINE,
        List::HeadingText => HEADING_TEXT,
        List::LinkText => LINK_TEXT,
        List::StrikeText => STRIKE_TEXT,
    }
}

/// The rule that closes a container, if it has one.
pub(crate) fn end(container: Container) -> Option<End> {
    match container {
        Container::FrontMatter => Some(End::FrontMatter),
        Container::Fence(_) | Container::FencePlain => Some(End::Fence),
        #[cfg(feature = "lang-html")]
        Container::FencePhp => Some(End::Fence),
        #[cfg(feature = "lang-html")]
        Container::BodyPhp => None,
        Container::Comment => Some(End::Comment),
        Container::BoldStar | Container::BoldUnder => Some(End::Bold),
        Container::ItalicStar | Container::ItalicUnder => Some(End::Italic),
        #[cfg(feature = "lang-html-derivative")]
        Container::HtmlRaw => Some(End::HtmlRaw),
        #[cfg(not(feature = "lang-html-derivative"))]
        Container::HtmlRaw => None,
        Container::HtmlRawBody
        | Container::HtmlBlock
        | Container::HtmlInline
        | Container::HtmlWrap => None,
        Container::Base
        | Container::Quote
        | Container::ListBullet
        | Container::ListOrdered
        | Container::Body(_)
        | Container::FrontMatterBody
        | Container::RawBlock
        | Container::Table
        | Container::Paragraph => None,
    }
}

/// The scopes a container adds to everything inside it, the text that opens
/// and closes it included.
pub(crate) fn names(container: Container) -> &'static [S] {
    match container {
        Container::Base
        | Container::Body(_)
        | Container::FrontMatter
        | Container::FrontMatterBody
        | Container::HtmlRaw
        | Container::HtmlRawBody
        | Container::HtmlBlock
        | Container::HtmlInline
        | Container::HtmlWrap => &[],
        Container::Quote => &[S::Quote],
        Container::ListBullet => &[S::ListBullet],
        Container::ListOrdered => &[S::ListOrdered],
        Container::Fence(_) | Container::FencePlain => &[S::Fence],
        #[cfg(feature = "lang-html")]
        Container::FencePhp => &[S::Fence],
        #[cfg(feature = "lang-html")]
        Container::BodyPhp => &[],
        Container::RawBlock => &[S::Raw],
        Container::Table => &[S::Table],
        Container::Paragraph => &[S::Paragraph],
        Container::Comment => &[S::CommentHtml],
        Container::BoldStar | Container::BoldUnder => &[S::Bold],
        Container::ItalicStar | Container::ItalicUnder => &[S::Italic],
    }
}
