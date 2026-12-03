//! Shared pattern groups and rule-definition constructors.

use super::super::scope::S;
use super::{Pattern, RuleDefinition};
use crate::scope::Scopes;

type Group = &'static [Pattern];

pub(super) const COMMENT: Group = &[Pattern::Comment];
const PIPELINE: Group = &[Pattern::PipeTime, Pattern::PipeOperator];
const SEP: Group = &[Pattern::Separator];
const LOGICAL_DOUBLE: Group = &[Pattern::LogicalDoubleBegin];
const LOGICAL_SINGLE: Group = &[Pattern::LogicalSingleBegin];
const ASSIGNMENT: Group = &[
    Pattern::ArrayValueBegin,
    Pattern::ModifiedBegin,
    Pattern::NormalAssignBegin,
];
const CASE: Group = &[Pattern::CaseBegin];
const FOR: Group = &[Pattern::ForInBegin, Pattern::ForBegin];
const LOOP: Group = &[
    Pattern::LoopForBegin,
    Pattern::LoopWhileBegin,
    Pattern::LoopSelectBegin,
    Pattern::LoopIfBegin,
];
const FUNCTION: Group = &[Pattern::FunctionBegin];
pub(super) const LINE_CONTINUATION: Group = &[Pattern::LineContinuation];
pub(super) const ARITHMETIC_DOUBLE: Group = &[Pattern::ArithmeticDoubleBegin];
const MISC_RANGES: Group = &[
    Pattern::LogicalSingleBegin,
    Pattern::LogicalDoubleBegin,
    Pattern::SubshellBegin,
    Pattern::GroupBegin,
];
pub(super) const VARIABLE: Group = &[
    Pattern::VariableAt,
    Pattern::VariableDigit,
    Pattern::VariableSpecial,
    Pattern::VariablePositionalBegin,
    Pattern::VariableBraceBegin,
    Pattern::VariableName,
];
pub(super) const INTERPOLATION: Group = &[Pattern::SubshellBegin, Pattern::BacktickBegin];
pub(super) const HEREDOC: Group = &[
    Pattern::HeredocQuotedIndentBegin,
    Pattern::HeredocQuotedBegin,
    Pattern::HeredocIndentBegin,
    Pattern::HeredocBegin,
];
const HERESTRING: Group = &[
    Pattern::HerestringSingleBegin,
    Pattern::HerestringDoubleBegin,
    Pattern::HerestringWord,
];
const REDIRECTION: Group = &[Pattern::ProcessSubstitutionBegin, Pattern::RedirectOperator];
const PATHNAME: Group = &[Pattern::Tilde, Pattern::Glob, Pattern::ExtglobBegin];
const FLOATING_KEYWORD: Group = &[Pattern::FloatingKeyword];
const ALIAS: Group = &[Pattern::AliasBegin];
const NORMAL_STATEMENT: Group = &[Pattern::NormalStatementBegin];
pub(super) const STRING: Group = &[
    Pattern::Escape,
    Pattern::StringSingleBegin,
    Pattern::StringDoubleBegin,
    Pattern::StringAnsiBegin,
];
const SUPPORT: Group = &[Pattern::Support];
const BOOLEAN: Group = &[Pattern::Boolean];
const REDIRECT_NUMBER: Group = &[Pattern::RedirectNumber];
pub(super) const NUMERIC: Group = &[Pattern::Numeric];
pub(super) const PAREN: Group = &[Pattern::ParenBegin];
pub(super) const UNQUOTED: Group = &[Pattern::Unquoted];
pub(super) const DQ_ESCAPE: Group = &[Pattern::DoubleQuoteEscape];
pub(super) const ARGUMENT_MATCH: Group = &[Pattern::ArgumentMatch];
pub(super) const MATH: Group = &[
    Pattern::MathOperator,
    Pattern::MathHex,
    Pattern::MathSemicolon,
    Pattern::MathOctal,
    Pattern::MathOther,
    Pattern::MathInteger,
    Pattern::MathName,
];
pub(super) const MATH_OPERATORS: Group = &[
    Pattern::MathOperator,
    Pattern::MathHex,
    Pattern::MathOctal,
    Pattern::MathOther,
    Pattern::MathInteger,
];
pub(super) const CASE_CONTEXT: Group = &[
    Pattern::CaseStar,
    Pattern::CasePlus,
    Pattern::CaseQuestion,
    Pattern::CaseAt,
    Pattern::CasePipe,
    Pattern::Escape,
    Pattern::CaseParenOpen,
    Pattern::CaseGroupBegin,
    Pattern::CaseClassBegin,
];
pub(super) const OPTION_BEGIN: Group = &[Pattern::OptionBegin];
pub(super) const ARG_B: Group = &[Pattern::ArgumentBegin];

pub(super) const NORMAL_CONTEXT: &[Group] = &[
    COMMENT,
    PIPELINE,
    SEP,
    MISC_RANGES,
    BOOLEAN,
    REDIRECT_NUMBER,
    NUMERIC,
    STRING,
    VARIABLE,
    INTERPOLATION,
    HEREDOC,
    HERESTRING,
    REDIRECTION,
    PATHNAME,
    FLOATING_KEYWORD,
    SUPPORT,
    PAREN,
];

pub(super) const INITIAL_CONTEXT: &[Group] = &[
    COMMENT,
    PIPELINE,
    SEP,
    LOGICAL_DOUBLE,
    LOGICAL_SINGLE,
    ASSIGNMENT,
    CASE,
    FOR,
    LOOP,
    FUNCTION,
    LINE_CONTINUATION,
    ARITHMETIC_DOUBLE,
    MISC_RANGES,
    VARIABLE,
    INTERPOLATION,
    HEREDOC,
    HERESTRING,
    REDIRECTION,
    PATHNAME,
    FLOATING_KEYWORD,
    ALIAS,
    NORMAL_STATEMENT,
    STRING,
    SUPPORT,
];

pub(super) const TYPICAL_STATEMENTS: &[Group] = &[
    ASSIGNMENT,
    CASE,
    FOR,
    &[Pattern::WhileBegin],
    FUNCTION,
    &[Pattern::CommandStatementBegin],
    LINE_CONTINUATION,
    ARITHMETIC_DOUBLE,
    // `normal_context`
    COMMENT,
    PIPELINE,
    SEP,
    MISC_RANGES,
    BOOLEAN,
    REDIRECT_NUMBER,
    NUMERIC,
    STRING,
    VARIABLE,
    INTERPOLATION,
    HEREDOC,
    HERESTRING,
    REDIRECTION,
    PATHNAME,
    FLOATING_KEYWORD,
    SUPPORT,
    PAREN,
];

pub(super) const LOGICAL_CONTEXT: &[Group] = &[
    &[Pattern::RegexCompare],
    &[Pattern::ArithmeticSingleBegin],
    &[
        Pattern::ArithmeticSingleBegin,
        Pattern::LogicalOperator,
        Pattern::LogicalTest,
    ],
    LOGICAL_SINGLE,
    LOGICAL_DOUBLE,
    COMMENT,
    BOOLEAN,
    REDIRECT_NUMBER,
    NUMERIC,
    PIPELINE,
    SEP,
    STRING,
    VARIABLE,
    INTERPOLATION,
    HEREDOC,
    HERESTRING,
    PATHNAME,
    FLOATING_KEYWORD,
    SUPPORT,
];

pub(super) const OPTION_CONTEXT: &[Group] = &[
    MISC_RANGES,
    STRING,
    VARIABLE,
    INTERPOLATION,
    HEREDOC,
    HERESTRING,
    REDIRECTION,
    PATHNAME,
    FLOATING_KEYWORD,
    SUPPORT,
];

fn flatten(groups: &[&[&[Pattern]]]) -> Box<[Pattern]> {
    groups
        .iter()
        .flat_map(|list| list.iter())
        .flat_map(|group| group.iter().copied())
        .collect()
}

pub(super) fn definition(
    name: Scopes<S>,
    content: Scopes<S>,
    end: Option<Pattern>,
    groups: &[&[&[Pattern]]],
) -> RuleDefinition {
    RuleDefinition {
        name,
        content,
        content_delimiter: None,
        end,
        end_last: false,
        end_literal: b"",
        end_scopes: S::NO_SCOPES,
        order: flatten(groups),
        after: [0; 256],
        index: Vec::new(),
        arena: Vec::new(),
        skip_blanks: true,
    }
}

/// A rule that ends at the literal `lit`, whose scopes are `scopes`.
pub(super) fn lit(
    name: Scopes<S>,
    content: Scopes<S>,
    lit: &'static [u8],
    scopes: Scopes<S>,
    groups: &[&[&[Pattern]]],
) -> RuleDefinition {
    RuleDefinition {
        end_literal: lit,
        end_scopes: scopes,
        ..definition(name, content, Some(Pattern::EndLiteral), groups)
    }
}

pub(super) fn heredoc(prefix: &'static str, groups: &[&[&[Pattern]]]) -> RuleDefinition {
    RuleDefinition {
        content_delimiter: Some(prefix),
        ..definition(
            S::NO_SCOPES,
            S::NO_SCOPES,
            Some(Pattern::EndHeredoc),
            groups,
        )
    }
}
