//! The contexts the TOML lexer opens.
//! Each is a frame of the interned state.

use super::scope::S;
use crate::tag;

/// The high byte that marks a frame as one of TOML's.
const TAG: u16 = tag::TOML;

tag::frame_rules! {
    /// An open context.
    pub(crate) enum Rule: TAG {
        /// Outside every context: a table of key/value pairs.
        Top,
        /// `[` up to `]`.
        /// The carried value is an [`ArrayNext`].
        Array,
        /// `{` up to `}`.
        /// The carried value is an [`InlineComments`].
        InlineTable,
        /// `"` up to `"`.
        Basic,
        /// `'` up to `'`.
        Literal,
        /// `"""` up to `"""`.
        MultilineBasic,
        /// `'''` up to `'''`.
        MultilineLiteral,
    }
}

impl Rule {
    /// The scope the context adds to every token inside it, begin and end
    /// included.
    pub(crate) fn scope(self) -> Option<S> {
        match self {
            Self::Top => None,
            Self::Array => Some(S::MetaArray),
            Self::InlineTable => Some(S::MetaInline),
            Self::Basic => Some(S::StrDouble),
            Self::Literal => Some(S::StrSingle),
            Self::MultilineBasic => Some(S::StrTripleDouble),
            Self::MultilineLiteral => Some(S::StrTripleSingle),
        }
    }
}

/// What the array being read expects next, kept in its frame's carried value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArrayNext {
    /// A value: the array has opened or read a comma.
    Value,
    /// The comma after the value that ended.
    Comma,
}

impl ArrayNext {
    pub(crate) fn carried(self) -> u32 {
        match self {
            Self::Value => 0,
            Self::Comma => 1,
        }
    }

    pub(crate) fn from_carried(carried: u32) -> Self {
        if carried == 0 { Self::Value } else { Self::Comma }
    }
}

/// Whether a comment may start a line of the inline table being read.
/// It is kept in the frame's carried value.
/// A comment may start a line only after `{` and `,`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InlineComments {
    Allowed,
    Barred,
}

impl InlineComments {
    pub(crate) fn carried(self) -> u32 {
        match self {
            Self::Barred => 0,
            Self::Allowed => 1,
        }
    }

    pub(crate) fn from_carried(carried: u32) -> Self {
        if carried == 0 { Self::Barred } else { Self::Allowed }
    }
}
