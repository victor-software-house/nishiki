//! The patterns of each rule, in the grammar's order.

use super::scope::S;
use super::state::Rule;
use crate::scope::{Scopes, scopes};

/// A pattern of the grammar: a rule that matches text, or one that opens a
/// [`Rule`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pattern {
    /// The end pattern of the innermost rule.
    /// `Lexer::matcher` answers it by rule.
    End,
    // Matches.
    /// `\$[^(){}]`
    SimpleVar,
    /// `,`
    Comma,
    /// `%`
    Percent,
    /// `%|\*`
    PercentStar,
    /// `\\\n`
    Continuation,
    /// `[^\s]+`
    AnyWord,
    /// The builtin variable names inside `$(`.
    BuiltinParen,
    /// The builtin variable names inside `${`.
    BuiltinBrace,
    /// `^\s*(\.(PHONY|...))\s*$`
    SpecialTarget,
    // Begins.
    Comment,
    CommentHash,
    VariableParen,
    VariableBrace,
    FunctionParen,
    FunctionBrace,
    FlavorParen,
    FlavorBrace,
    VariableNameParen,
    VariableNameBrace,
    NestedParen,
    NestedBrace,
    Include,
    Vpath,
    Define,
    DefineHead,
    Export,
    OverridePrivate,
    Unexport,
    Conditional,
    Condition,
    Else,
    Target,
    Prerequisites,
    TargetName,
    Recipe,
    Assignment,
}

impl Pattern {
    /// The rule the pattern opens, or `None` for a pattern that matches text
    /// and is done.
    pub(crate) fn opens(self) -> Option<Rule> {
        match self {
            Self::End
            | Self::SimpleVar
            | Self::Comma
            | Self::Percent
            | Self::PercentStar
            | Self::Continuation
            | Self::AnyWord
            | Self::BuiltinParen
            | Self::BuiltinBrace
            | Self::SpecialTarget => None,
            Self::Comment => Some(Rule::Comment),
            Self::CommentHash => Some(Rule::CommentHash),
            Self::VariableParen => Some(Rule::VariableParen),
            Self::VariableBrace => Some(Rule::VariableBrace),
            Self::FunctionParen => Some(Rule::FunctionParen),
            Self::FunctionBrace => Some(Rule::FunctionBrace),
            Self::FlavorParen => Some(Rule::FlavorParen),
            Self::FlavorBrace => Some(Rule::FlavorBrace),
            Self::VariableNameParen => Some(Rule::VariableNameParen),
            Self::VariableNameBrace => Some(Rule::VariableNameBrace),
            Self::NestedParen => Some(Rule::NestedParen),
            Self::NestedBrace => Some(Rule::NestedBrace),
            Self::Include => Some(Rule::Include),
            Self::Vpath => Some(Rule::Vpath),
            Self::Define => Some(Rule::Define),
            Self::DefineHead => Some(Rule::DefineHead),
            Self::Export => Some(Rule::Export),
            Self::OverridePrivate => Some(Rule::OverridePrivate),
            Self::Unexport => Some(Rule::Unexport),
            Self::Conditional => Some(Rule::Conditional),
            Self::Condition => Some(Rule::Condition),
            Self::Else => Some(Rule::Else),
            Self::Target => Some(Rule::Target),
            Self::Prerequisites => Some(Rule::Prerequisites),
            Self::TargetName => Some(Rule::TargetName),
            Self::Recipe => Some(Rule::Recipe),
            Self::Assignment => Some(Rule::Assignment),
        }
    }

    /// The scopes a pattern that matches text gives the whole match.
    pub(crate) fn name(self) -> Scopes<S> {
        match self {
            Self::SimpleVar | Self::BuiltinParen | Self::BuiltinBrace => {
                scopes![S::VarLanguage]
            }
            Self::Comma => scopes![S::Comma],
            Self::Percent | Self::PercentStar => scopes![S::Placeholder],
            Self::Continuation => scopes![S::Continuation],
            Self::AnyWord => scopes![S::VarOther],
            Self::End
            | Self::SpecialTarget
            | Self::Comment
            | Self::CommentHash
            | Self::VariableParen
            | Self::VariableBrace
            | Self::FunctionParen
            | Self::FunctionBrace
            | Self::FlavorParen
            | Self::FlavorBrace
            | Self::VariableNameParen
            | Self::VariableNameBrace
            | Self::NestedParen
            | Self::NestedBrace
            | Self::Include
            | Self::Vpath
            | Self::Define
            | Self::DefineHead
            | Self::Export
            | Self::OverridePrivate
            | Self::Unexport
            | Self::Conditional
            | Self::Condition
            | Self::Else
            | Self::Target
            | Self::Prerequisites
            | Self::TargetName
            | Self::Recipe
            | Self::Assignment => S::NO_SCOPES,
        }
    }
}

/// `#variables`
const VARS: [Pattern; 3] = [
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
];

/// The grammar's top-level patterns.
/// `$self` includes them.
const TOP: &[Pattern] = &[
    Pattern::Comment,
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
    Pattern::Assignment,
    Pattern::Include,
    Pattern::Vpath,
    Pattern::Define,
    Pattern::Export,
    Pattern::OverridePrivate,
    Pattern::Unexport,
    Pattern::Conditional,
    Pattern::Recipe,
    Pattern::Target,
];

const INCLUDE: &[Pattern] = &[
    Pattern::Comment,
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
    Pattern::Percent,
];

const DEFINE: &[Pattern] = &[
    Pattern::DefineHead,
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
    Pattern::Include,
    Pattern::Vpath,
    Pattern::Define,
    Pattern::Export,
    Pattern::OverridePrivate,
    Pattern::Unexport,
    Pattern::Conditional,
];

const CONDITIONAL: &[Pattern] = &[
    Pattern::Condition,
    Pattern::Else,
    Pattern::Comment,
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
    Pattern::Assignment,
    Pattern::Include,
    Pattern::Vpath,
    Pattern::Define,
    Pattern::Export,
    Pattern::OverridePrivate,
    Pattern::Unexport,
    Pattern::Conditional,
    Pattern::Recipe,
    Pattern::Target,
];

const CONDITION: &[Pattern] = &[
    Pattern::Comma,
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
    Pattern::Comment,
];

const PREREQ: &[Pattern] = &[
    Pattern::Continuation,
    Pattern::PercentStar,
    Pattern::Comment,
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
];

const TARGET_NAME: &[Pattern] = &[
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
    Pattern::Percent,
];

const RECIPE: &[Pattern] = &[
    Pattern::Continuation,
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
];

const ASSIGN: &[Pattern] = &[
    Pattern::Continuation,
    Pattern::Comment,
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
];

const VAR_PAREN: &[Pattern] = &[
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
    Pattern::BuiltinParen,
    Pattern::FunctionParen,
    Pattern::FlavorParen,
    Pattern::VariableNameParen,
];

const VAR_BRACE: &[Pattern] = &[
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
    Pattern::BuiltinBrace,
    Pattern::FunctionBrace,
    Pattern::FlavorBrace,
    Pattern::VariableNameBrace,
];

const FUNC: &[Pattern] = &[
    Pattern::Comma,
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
    Pattern::NestedParen,
    Pattern::NestedBrace,
    Pattern::PercentStar,
    Pattern::Continuation,
];

const ANOTHER: &[Pattern] = &[
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
    Pattern::Continuation,
];

const INTERP: &[Pattern] = &[
    Pattern::SimpleVar,
    Pattern::VariableParen,
    Pattern::VariableBrace,
    Pattern::NestedParen,
    Pattern::NestedBrace,
];

/// The patterns a rule tries, after its end pattern.
pub(crate) fn patterns(rule: Rule) -> &'static [Pattern] {
    match rule {
        Rule::Root => TOP,
        Rule::Comment => &[Pattern::CommentHash],
        Rule::CommentHash => &[Pattern::Continuation],
        Rule::Include | Rule::Vpath => INCLUDE,
        Rule::Define => DEFINE,
        Rule::DefineHead => &[Pattern::Comment],
        Rule::Export => &[Pattern::Comment, Pattern::Assignment, Pattern::AnyWord],
        Rule::OverridePrivate => &[Pattern::Comment, Pattern::Assignment],
        Rule::Unexport => &[Pattern::Comment, Pattern::AnyWord],
        Rule::Conditional => CONDITIONAL,
        Rule::Condition | Rule::Else => CONDITION,
        Rule::Target => &[Pattern::Prerequisites],
        Rule::Prerequisites => PREREQ,
        Rule::TargetName => TARGET_NAME,
        Rule::Recipe => RECIPE,
        Rule::Assignment => ASSIGN,
        Rule::VariableParen => VAR_PAREN,
        Rule::VariableBrace => VAR_BRACE,
        Rule::FunctionParen | Rule::FunctionBrace => FUNC,
        Rule::FlavorParen | Rule::FlavorBrace | Rule::RetokenisedVariable => &VARS,
        Rule::VariableNameParen | Rule::VariableNameBrace => ANOTHER,
        Rule::NestedParen | Rule::NestedBrace => INTERP,
        Rule::RetokenisedTargets => &[Pattern::SpecialTarget, Pattern::TargetName],
    }
}
