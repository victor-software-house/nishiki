//! The contexts the JSON lexer opens.
//! Each is a frame of the interned state.

use super::scope::S;
use crate::tag;

/// The high byte that marks a frame as one of JSON's.
const TAG: u16 = tag::JSON;

crate::tag::frame_rules! {
    /// An open context: a begin/end rule of the JSON grammar.
    pub(crate) enum Rule: TAG {
        /// Outside every context.
        Top,
        /// `[` up to `]`.
        Array,
        /// `{` up to `}`.
        Object,
        /// `:` up to `,` or the `}` that closes the object.
        Pair,
        /// A property name: `"` up to `"`.
        Key,
        /// A string value: `"` up to `"`.
        String,
        /// `/*` up to `*/`.
        Block,
        /// `/**` up to `*/`.
        Doc,
    }
}

impl Rule {
    /// The scopes the context adds to every token inside it, begin and end
    /// included.
    pub(crate) fn scopes(self) -> &'static [S] {
        match self {
            Self::Top => &[],
            Self::Array => &[S::MetaArray],
            Self::Object => &[S::MetaDict],
            Self::Pair => &[S::MetaPair],
            Self::Key => &[S::KeyString, S::KeyName],
            Self::String => &[S::StrQuoted],
            Self::Block => &[S::CommentBlock],
            Self::Doc => &[S::CommentDoc],
        }
    }
}
