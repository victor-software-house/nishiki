//! The patterns of each rule, in the grammar's order.

use super::scope::S;
use super::state::Rule;
use crate::scope::{Scopes, scopes};

/// A pattern of the grammar: a rule that matches text, or one that opens a
/// [`Rule`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pattern {
    // Matches.
    /// `((?<!@)@)\b(\w+)\b`
    Variable,
    /// `\[|\]\]` inside brackets.
    BracketChar,
    /// `create ... table name`
    Create,
    /// `drop ... table`
    Drop,
    /// `drop table name cascade`
    DropTable,
    /// `alter ... table`
    Alter,
    /// The type names.
    Types,
    /// `primary key`, `references` and the like.
    Modifier,
    /// `\b\d+\b`
    Number,
    /// `select`, `from`, `join` and the like.
    Dml,
    /// `on`, `off`, `null`.
    Ddl,
    /// `values`
    Values,
    /// `begin`, `commit` and the like.
    Luw,
    /// `grant` and `revoke`.
    Authorization,
    /// `in`
    In,
    /// `comment on table`
    CommentOn,
    /// `as`
    As,
    /// `asc` and `desc`.
    Order,
    /// `*`
    Star,
    /// `=`, `<>`, `<` and the like.
    Comparison,
    /// `-`, `+` and `/`.
    Math,
    /// `||`
    Concat,
    /// `name(` of a function.
    Function,
    /// `database.table`
    DbTable,
    /// `'...'` closed on the line.
    StringSingleFull,
    /// `` `...` `` closed on the line.
    StringBacktickFull,
    /// `"..."` closed on the line.
    StringDoubleFull,
    /// Every other word of the keyword rule.
    Keyword,
    /// `()`
    Parens,
    /// `\\.` inside a string.
    Escape,
    /// `#{...}` inside a string.
    Interpolation,
    /// The end pattern of the innermost rule.
    End,
    // Begins.
    BracketBegin,
    CommentDashBegin,
    CommentHashBegin,
    LineCommentBegin,
    BlockBegin,
    StringSingleBegin,
    StringBacktickBegin,
    StringDoubleBegin,
    StringBraceBegin,
    StringRegexBegin,
}

impl Pattern {
    /// The rule the pattern opens, or `None` for a pattern that matches text
    /// and is done.
    pub(crate) fn opens(self) -> Option<Rule> {
        match self {
            Self::BracketBegin => Some(Rule::Bracket),
            Self::CommentDashBegin => Some(Rule::CommentDash),
            Self::CommentHashBegin => Some(Rule::CommentHash),
            Self::LineCommentBegin => Some(Rule::LineComment),
            Self::BlockBegin => Some(Rule::BlockComment),
            Self::StringSingleBegin => Some(Rule::StringSingle),
            Self::StringBacktickBegin => Some(Rule::StringBacktick),
            Self::StringDoubleBegin => Some(Rule::StringDouble),
            Self::StringBraceBegin => Some(Rule::StringBrace),
            Self::StringRegexBegin => Some(Rule::StringRegex),
            Self::Variable
            | Self::BracketChar
            | Self::Create
            | Self::Drop
            | Self::DropTable
            | Self::Alter
            | Self::Types
            | Self::Modifier
            | Self::Number
            | Self::Dml
            | Self::Ddl
            | Self::Values
            | Self::Luw
            | Self::Authorization
            | Self::In
            | Self::CommentOn
            | Self::As
            | Self::Order
            | Self::Star
            | Self::Comparison
            | Self::Math
            | Self::Concat
            | Self::Function
            | Self::DbTable
            | Self::StringSingleFull
            | Self::StringBacktickFull
            | Self::StringDoubleFull
            | Self::Keyword
            | Self::Parens
            | Self::Escape
            | Self::Interpolation
            | Self::End => None,
        }
    }

    /// The scopes a pattern that matches text gives the whole match.
    pub(crate) fn name(self) -> Scopes<S> {
        match self {
            Self::Variable => scopes![S::Variable],
            Self::BracketChar => scopes![S::BracketChar],
            Self::Create => scopes![S::MetaCreate],
            Self::Drop | Self::DropTable => scopes![S::MetaDrop],
            Self::Alter => scopes![S::MetaAlter],
            Self::Modifier => scopes![S::StorageModifier],
            Self::Number => scopes![S::Numeric],
            Self::Dml => scopes![S::KwDml],
            Self::Ddl => scopes![S::KwDdl],
            Self::Values => scopes![S::KwDmlValues],
            Self::Luw => scopes![S::KwLuw],
            Self::Authorization => scopes![S::KwAuthorization],
            Self::In => scopes![S::KwIntegrity],
            Self::CommentOn => scopes![S::KwComments],
            Self::As => scopes![S::KwAlias],
            Self::Order => scopes![S::KwOrder],
            Self::Star => scopes![S::OpStar],
            Self::Comparison => scopes![S::OpComparison],
            Self::Math => scopes![S::OpMath],
            Self::Concat => scopes![S::OpConcat],
            Self::StringSingleFull => scopes![S::StrSingle],
            Self::StringBacktickFull => scopes![S::StrBacktick],
            Self::StringDoubleFull => scopes![S::StrDouble],
            Self::Keyword => scopes![S::KwOther],
            Self::Parens => scopes![S::MetaBlock],
            Self::Escape => scopes![S::Escape],
            Self::Interpolation => scopes![S::StrInterp],
            Self::Types
            | Self::Function
            | Self::DbTable
            | Self::BracketBegin
            | Self::CommentDashBegin
            | Self::CommentHashBegin
            | Self::LineCommentBegin
            | Self::BlockBegin
            | Self::StringSingleBegin
            | Self::StringBacktickBegin
            | Self::StringDoubleBegin
            | Self::StringBraceBegin
            | Self::StringRegexBegin
            | Self::End => S::NO_SCOPES,
        }
    }
}

/// The patterns a rule tries, after its end pattern (before it, in a bracket).
pub(crate) fn patterns(rule: Rule) -> &'static [Pattern] {
    match rule {
        Rule::Root => &[
            Pattern::Variable,
            Pattern::BracketBegin,
            Pattern::CommentDashBegin,
            Pattern::CommentHashBegin,
            Pattern::BlockBegin,
            Pattern::Create,
            Pattern::Drop,
            Pattern::DropTable,
            Pattern::Alter,
            Pattern::Types,
            Pattern::Modifier,
            Pattern::Number,
            Pattern::Dml,
            Pattern::Ddl,
            Pattern::Values,
            Pattern::Luw,
            Pattern::Authorization,
            Pattern::In,
            Pattern::CommentOn,
            Pattern::As,
            Pattern::Order,
            Pattern::Star,
            Pattern::Comparison,
            Pattern::Math,
            Pattern::Concat,
            Pattern::Function,
            Pattern::DbTable,
            Pattern::StringSingleFull,
            Pattern::StringSingleBegin,
            Pattern::StringBacktickFull,
            Pattern::StringBacktickBegin,
            Pattern::StringDoubleFull,
            Pattern::StringDoubleBegin,
            Pattern::StringBraceBegin,
            Pattern::StringRegexBegin,
            Pattern::Keyword,
            Pattern::Parens,
        ],
        Rule::Bracket => &[Pattern::BracketChar],
        Rule::CommentDash => &[Pattern::LineCommentBegin],
        Rule::BlockComment => &[Pattern::BlockBegin],
        Rule::StringSingle | Rule::StringBacktick => &[Pattern::Escape],
        Rule::StringDouble | Rule::StringBrace | Rule::StringRegex => &[Pattern::Interpolation],
        Rule::CommentHash | Rule::LineComment => &[],
    }
}
