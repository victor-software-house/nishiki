//! The rules the lexer opens.
//! Each is a frame of the interned state.

use super::scope::S;
use crate::{
    scope::{Scopes, scopes},
    tag,
};

/// The high byte that marks a frame as one of the SQL lexer's.
const TAG: u16 = tag::SQL;

tag::frame_rules! {
    /// A rule of the grammar that can stay open at the end of a line.
    pub(crate) enum Rule: TAG {
        /// Outside every rule.
        Root,
        /// `[` up to `]`.
        Bracket,
        /// The outer rule of a `--` comment.
        /// It closes right after the comment.
        CommentDash,
        /// The outer rule of a `#` comment.
        /// It contains nothing and closes at once.
        CommentHash,
        /// `--` up to the line feed.
        LineComment,
        /// `/*` up to `*/`.
        /// It nests.
        BlockComment,
        /// `'` up to `'`.
        StringSingle,
        /// `` ` `` up to `` ` ``.
        StringBacktick,
        /// `"` up to `"`.
        StringDouble,
        /// `%{` up to `}`.
        StringBrace,
        /// `%r{` up to `}`.
        StringRegex,
    }
}

impl Rule {
    /// The scopes the rule adds to its begin, its content and its end.
    pub(crate) fn name(self) -> Scopes<S> {
        match self {
            Self::Bracket => scopes![S::Bracketed],
            Self::LineComment => scopes![S::CommentDash],
            Self::BlockComment => scopes![S::CommentBlock],
            Self::StringSingle => scopes![S::StrSingle],
            Self::StringBacktick => scopes![S::StrBacktick],
            Self::StringDouble => scopes![S::StrDouble],
            Self::StringBrace => scopes![S::StrBraces],
            Self::StringRegex => scopes![S::StrModr],
            Self::Root | Self::CommentDash | Self::CommentHash => S::NO_SCOPES,
        }
    }
}
