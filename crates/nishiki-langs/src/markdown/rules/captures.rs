//! Match scopes and capture-group actions for Markdown rules.

use super::{End, List, Pattern};
use crate::markdown::scope::S;

/// The scope of a rule that matches text and opens no container.
pub(crate) fn match_name(rule: Pattern) -> Option<S> {
    Some(match rule {
        Pattern::Separator => S::Separator,
        Pattern::Heading => S::Heading,
        Pattern::Level1 => S::Heading1,
        Pattern::Level2 => S::Heading2,
        Pattern::Level3 => S::Heading3,
        Pattern::Level4 => S::Heading4,
        Pattern::Level5 => S::Heading5,
        Pattern::Level6 => S::Heading6,
        Pattern::LinkDefinition => S::LinkDef,
        Pattern::TablePipe => S::TablePunct,
        Pattern::Setext1 => S::Setext1,
        Pattern::Setext2 => S::Setext2,
        Pattern::Ampersand => S::Ampersand,
        Pattern::Bracket => S::Bracket,
        Pattern::Raw => S::InlineRaw,
        Pattern::Strike => S::Strike,
        Pattern::Escape => S::Escape,
        Pattern::ImageInline => S::ImageInline,
        Pattern::ImageReference => S::ImageRef,
        Pattern::LinkEmail => S::LinkEmail,
        Pattern::LinkInternet => S::LinkInet,
        Pattern::LinkInline => S::LinkInline,
        Pattern::LinkReference | Pattern::LinkReferenceShortcut => S::LinkRef,
        Pattern::LinkReferenceLiteral => S::LinkRefLiteral,
        Pattern::Quote
        | Pattern::Bullet
        | Pattern::Ordered
        | Pattern::Fence
        | Pattern::VueFence
        | Pattern::FenceLanguage
        | Pattern::FencePlain
        | Pattern::RawBlock
        | Pattern::Comment
        | Pattern::Table
        | Pattern::Paragraph
        | Pattern::EmbedBegin
        | Pattern::FrontMatter
        | Pattern::FrontMatterBegin
        | Pattern::TableSeparator
        | Pattern::TableCell
        | Pattern::Bold
        | Pattern::Italic => return None,
        #[cfg(feature = "lang-html-derivative")]
        Pattern::HtmlRaw
        | Pattern::HtmlRawBody
        | Pattern::HtmlBlock
        | Pattern::Html
        | Pattern::HtmlWrap => return None,
    })
}

/// What a capture group does with its text: add a scope, hand it to a list of
/// rules, or both.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Capture {
    pub(crate) scope: Option<S>,
    pub(crate) list: Option<List>,
}

impl Capture {
    /// Whether the group has no scope and no rules.
    pub(crate) fn is_none(self) -> bool {
        self.scope.is_none() && self.list.is_none()
    }
}

/// A group that does nothing.
const NONE: Capture = Capture {
    scope: None,
    list: None,
};

const fn scope(scope: S) -> Capture {
    Capture {
        scope: Some(scope),
        list: None,
    }
}

const fn list(list: List) -> Capture {
    Capture {
        scope: None,
        list: Some(list),
    }
}

const fn both(scope: S, list: List) -> Capture {
    Capture {
        scope: Some(scope),
        list: Some(list),
    }
}

/// `capture` when `group` is `only`, and nothing otherwise.
const fn only(group: usize, only: usize, capture: Capture) -> Capture {
    if group == only { capture } else { NONE }
}

/// The title groups of a link, image or definition, starting at group
/// `first`.
/// They are the parenthesised, double-quoted and single-quoted forms.
fn title(group: usize, first: usize) -> Capture {
    match group.checked_sub(first) {
        Some(0 | 3 | 6) => scope(S::TitleName),
        Some(1 | 4 | 7) => scope(S::TitleBegin),
        Some(2 | 5 | 8) => scope(S::TitleEnd),
        _ => NONE,
    }
}

/// The scope or rules of group `group` of `rule`'s match.
pub(crate) fn capture(rule: Pattern, group: usize) -> Capture {
    match rule {
        Pattern::Heading => only(group, 1, list(List::Heading)),
        Pattern::Level1
        | Pattern::Level2
        | Pattern::Level3
        | Pattern::Level4
        | Pattern::Level5
        | Pattern::Level6 => match group {
            1 | 3 => scope(S::HeadingPunct),
            2 => both(S::HeadingName, List::HeadingText),
            _ => NONE,
        },
        Pattern::Quote => only(group, 2, scope(S::QuotePunct)),
        Pattern::Bullet | Pattern::Ordered => only(group, 3, scope(S::ListPunct)),
        Pattern::FenceLanguage => match group {
            3 => scope(S::FencePunct),
            4 => scope(S::FenceLang),
            5 => scope(S::FenceAttrs),
            _ => NONE,
        },
        Pattern::FencePlain => match group {
            3 => scope(S::FencePunct),
            4 => scope(S::FenceInfo),
            _ => NONE,
        },
        Pattern::FrontMatterBegin => match group {
            1 => scope(S::FrontMatterBegin),
            2 => scope(S::FrontMatterComment),
            _ => NONE,
        },
        Pattern::Comment => only(group, 2, scope(S::CommentHtmlPunct)),
        Pattern::Table => only(group, 2, scope(S::TablePunct)),
        Pattern::TableSeparator => only(group, 1, scope(S::TableSeparator)),
        Pattern::TableCell => only(group, 1, list(List::Inline)),
        Pattern::LinkDefinition => match group {
            1 | 3 => scope(S::ConstPunct),
            2 => scope(S::ConstRef),
            4 => scope(S::KeyValue),
            5 | 7 => scope(S::LinkPunct),
            6 | 8 => scope(S::UnderlineLink),
            _ => title(group, 9),
        },
        Pattern::FrontMatter
        | Pattern::Separator
        | Pattern::Fence
        | Pattern::VueFence
        | Pattern::RawBlock
        | Pattern::Paragraph
        | Pattern::EmbedBegin
        | Pattern::TablePipe
        | Pattern::Setext1
        | Pattern::Setext2
        | Pattern::Ampersand
        | Pattern::Bracket
        | Pattern::Escape => NONE,
        #[cfg(feature = "lang-html-derivative")]
        Pattern::HtmlRaw
        | Pattern::HtmlRawBody
        | Pattern::HtmlBlock
        | Pattern::Html
        | Pattern::HtmlWrap => NONE,
        Pattern::Bold
        | Pattern::Italic
        | Pattern::Raw
        | Pattern::Strike
        | Pattern::ImageInline
        | Pattern::ImageReference
        | Pattern::LinkEmail
        | Pattern::LinkInternet
        | Pattern::LinkInline
        | Pattern::LinkReference
        | Pattern::LinkReferenceLiteral
        | Pattern::LinkReferenceShortcut => inline_capture(rule, group),
    }
}

/// [`capture`] for the inline rules.
///
/// [`capture`] has taken every rule that is not inline, so the last arm
/// gives the rest none.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "`capture` handles every rule that is not inline"
)]
fn inline_capture(rule: Pattern, group: usize) -> Capture {
    match rule {
        Pattern::Bold => only(group, 1, scope(S::BoldPunct)),
        Pattern::Italic => only(group, 1, scope(S::ItalicPunct)),
        Pattern::Raw => match group {
            1 | 3 => scope(S::RawPunct),
            _ => NONE,
        },
        Pattern::Strike => match group {
            1 | 3 => scope(S::StrikePunct),
            2 => list(List::StrikeText),
            _ => NONE,
        },
        Pattern::ImageInline => match group {
            1 => scope(S::DescBegin),
            2 => scope(S::DescName),
            4 => scope(S::DescEnd),
            5 | 21 => scope(S::Metadata),
            7 | 9 => scope(S::LinkPunct),
            8 | 10 => scope(S::UnderlineImage),
            _ => title(group, 12),
        },
        Pattern::ImageReference => match group {
            1 => scope(S::DescBegin),
            2 => scope(S::DescName),
            4 => scope(S::DescEnd),
            5 | 7 => scope(S::ConstPunct),
            6 => scope(S::ConstRef),
            _ => NONE,
        },
        Pattern::LinkEmail => match group {
            1 => scope(S::LinkPunct),
            2 => scope(S::UnderlineLink),
            _ => NONE,
        },
        Pattern::LinkInternet => match group {
            1 | 3 => scope(S::LinkPunct),
            2 => scope(S::UnderlineLink),
            _ => NONE,
        },
        Pattern::LinkInline => match group {
            1 => scope(S::TitleBeginLink),
            2 => both(S::LinkTitle, List::LinkText),
            4 => scope(S::TitleEndLink),
            5 | 21 => scope(S::Metadata),
            7 | 9 => scope(S::LinkPunct),
            8 | 10 => scope(S::UnderlineLink),
            _ => title(group, 12),
        },
        Pattern::LinkReference => match group {
            1 => scope(S::TitleBeginLink),
            2 => both(S::LinkTitle, List::LinkText),
            4 => scope(S::TitleEndLink),
            5 => scope(S::ConstBegin),
            6 => scope(S::ConstRef),
            7 => scope(S::ConstEnd),
            _ => NONE,
        },
        Pattern::LinkReferenceLiteral => match group {
            1 => scope(S::TitleBeginLink),
            2 => scope(S::LinkTitle),
            4 => scope(S::TitleEndLink),
            5 => scope(S::ConstBegin),
            6 => scope(S::ConstEnd),
            _ => NONE,
        },
        Pattern::LinkReferenceShortcut => match group {
            1 => scope(S::TitleBeginLink),
            2 => scope(S::LinkTitle),
            3 => scope(S::TitleEndLink),
            _ => NONE,
        },
        _ => NONE,
    }
}

/// The scope of group `group` of the closing rule `end`.
pub(crate) fn end_capture(end: End, group: usize) -> Capture {
    match (end, group) {
        (End::FrontMatter, 0) => scope(S::FrontMatterEnd),
        (End::Fence, 3) => scope(S::FencePunct),
        (End::Comment, 1) => scope(S::CommentHtmlPunct),
        (End::Bold, 1) => scope(S::BoldPunct),
        (End::Italic, 1) => scope(S::ItalicPunct),
        _ => NONE,
    }
}
