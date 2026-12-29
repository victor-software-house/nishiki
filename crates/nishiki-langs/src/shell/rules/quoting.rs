//! Rule definitions for strings, here-documents, expansions and grouping.

use super::{
    Pattern, RuleDefinition,
    groups::{
        DQ_ESCAPE, INITIAL_CONTEXT, INTERPOLATION, LOGICAL_CONTEXT, PAREN, STRING, VARIABLE,
        definition, heredoc, lit,
    },
};
use crate::{scope::scopes, shell::scope::S};

pub(super) fn continuation_double() -> RuleDefinition {
    lit(
        S::NO_SCOPES,
        scopes![
            S::MetaStatementCommandNameContinuation,
            S::StringQuotedDoubleBare,
            S::EntityNameFunctionCallBare,
            S::EntityNameCommandBare,
        ],
        br#"""#,
        scopes![
            S::StringQuotedDouble,
            S::PunctuationDefinitionStringEnd,
            S::EntityNameFunctionCall,
            S::EntityNameCommand,
        ],
        &[&[DQ_ESCAPE, VARIABLE, INTERPOLATION]],
    )
}

pub(super) fn continuation_single() -> RuleDefinition {
    lit(
        S::NO_SCOPES,
        scopes![
            S::MetaStatementCommandNameContinuation,
            S::StringQuotedSingleBare,
            S::EntityNameFunctionCallBare,
            S::EntityNameCommandBare,
        ],
        b"'",
        scopes![
            S::StringQuotedSingle,
            S::PunctuationDefinitionStringEnd,
            S::EntityNameFunctionCall,
            S::EntityNameCommand,
        ],
        &[],
    )
}

pub(super) fn heredoc_quoted_indent() -> RuleDefinition {
    heredoc("string.quoted.heredoc.indent.", &[])
}

pub(super) fn heredoc_quoted() -> RuleDefinition {
    heredoc("string.quoted.heredoc.no-indent.", &[])
}

pub(super) fn heredoc_indent() -> RuleDefinition {
    heredoc(
        "string.unquoted.heredoc.indent.",
        &[&[DQ_ESCAPE, VARIABLE, INTERPOLATION]],
    )
}

pub(super) fn heredoc_plain() -> RuleDefinition {
    heredoc(
        "string.unquoted.heredoc.no-indent.",
        &[&[DQ_ESCAPE, VARIABLE, INTERPOLATION]],
    )
}

pub(super) fn herestring_single() -> RuleDefinition {
    lit(
        scopes![S::MetaHerestring],
        scopes![S::StringQuotedSingle],
        b"'",
        scopes![S::StringQuotedSingle, S::PunctuationDefinitionStringEnd],
        &[],
    )
}

pub(super) fn herestring_double() -> RuleDefinition {
    lit(
        scopes![S::MetaHerestring],
        scopes![S::StringQuotedDouble],
        br#"""#,
        scopes![S::StringQuotedDouble, S::PunctuationDefinitionStringEnd],
        &[&[DQ_ESCAPE, VARIABLE, INTERPOLATION]],
    )
}

pub(super) fn backtick() -> RuleDefinition {
    lit(
        scopes![S::StringInterpolatedBacktick],
        S::NO_SCOPES,
        b"`",
        scopes![S::PunctuationDefinitionEvaluationBackticks],
        &[
            &[&[Pattern::BacktickEscape, Pattern::BacktickCommentBegin]],
            INITIAL_CONTEXT,
        ],
    )
}

pub(super) fn backtick_comment() -> RuleDefinition {
    definition(
        S::NO_SCOPES,
        S::NO_SCOPES,
        Some(Pattern::EndBacktickComment),
        &[&[&[Pattern::BacktickCommentLineBegin]]],
    )
}

pub(super) fn backtick_comment_line() -> RuleDefinition {
    definition(
        scopes![S::CommentLineNumberSign],
        S::NO_SCOPES,
        Some(Pattern::EndBacktickCommentLine),
        &[],
    )
}

pub(super) fn logical_double() -> RuleDefinition {
    lit(
        scopes![S::MetaScopeLogicalExpression],
        S::NO_SCOPES,
        b"]]",
        scopes![S::PunctuationDefinitionLogicalExpression],
        &[LOGICAL_CONTEXT],
    )
}

pub(super) fn logical_single() -> RuleDefinition {
    lit(
        scopes![S::MetaScopeLogicalExpression],
        S::NO_SCOPES,
        b"]",
        scopes![S::PunctuationDefinitionLogicalExpression],
        &[LOGICAL_CONTEXT],
    )
}

pub(super) fn paren() -> RuleDefinition {
    lit(
        scopes![S::MetaParenGroup],
        S::NO_SCOPES,
        b")",
        scopes![S::PunctuationSectionParen],
        &[INITIAL_CONTEXT],
    )
}

pub(super) fn extglob() -> RuleDefinition {
    lit(
        scopes![S::MetaStructureExtglob],
        S::NO_SCOPES,
        b")",
        scopes![S::PunctuationDefinitionExtglob],
        &[INITIAL_CONTEXT],
    )
}

pub(super) fn process_substitution() -> RuleDefinition {
    lit(
        scopes![S::StringInterpolatedProcessSubstitution],
        S::NO_SCOPES,
        b")",
        scopes![S::PunctuationDefinitionStringEnd],
        &[INITIAL_CONTEXT],
    )
}

pub(super) fn string_single() -> RuleDefinition {
    lit(
        scopes![S::StringQuotedSingle],
        S::NO_SCOPES,
        b"'",
        scopes![S::PunctuationDefinitionStringEnd],
        &[],
    )
}

pub(super) fn string_double() -> RuleDefinition {
    lit(
        scopes![S::StringQuotedDouble],
        S::NO_SCOPES,
        br#"""#,
        scopes![S::PunctuationDefinitionStringEnd],
        &[&[DQ_ESCAPE, VARIABLE, INTERPOLATION]],
    )
}

pub(super) fn string_ansi() -> RuleDefinition {
    lit(
        scopes![S::StringQuotedSingleDollar],
        S::NO_SCOPES,
        b"'",
        scopes![S::PunctuationDefinitionStringEnd],
        &[&[&[
            Pattern::AnsiEscape,
            Pattern::AnsiOctal,
            Pattern::AnsiHex,
            Pattern::AnsiControl,
        ]]],
    )
}

pub(super) fn subshell() -> RuleDefinition {
    lit(
        scopes![S::MetaScopeSubshell],
        S::NO_SCOPES,
        b")",
        scopes![S::PunctuationDefinitionSubshellSingle],
        &[&[PAREN], INITIAL_CONTEXT],
    )
}

pub(super) fn variable_positional() -> RuleDefinition {
    lit(
        S::NO_SCOPES,
        scopes![S::MetaParameterExpansion],
        b"}",
        scopes![
            S::PunctuationSectionBracketCurlyVariableEnd,
            S::PunctuationDefinitionVariable,
            S::VariableParameterPositional,
        ],
        &[&[
            &[
                Pattern::SpecialExpansion,
                Pattern::ArrayAccess,
                Pattern::ParameterDigits,
                Pattern::ParameterName,
            ],
            VARIABLE,
            STRING,
        ]],
    )
}

pub(super) fn variable_brace() -> RuleDefinition {
    lit(
        S::NO_SCOPES,
        scopes![S::MetaParameterExpansion],
        b"}",
        scopes![
            S::PunctuationSectionBracketCurlyVariableEnd,
            S::PunctuationDefinitionVariable,
        ],
        &[&[
            &[
                Pattern::SpecialExpansion,
                Pattern::ArrayAccess,
                Pattern::ParameterName,
            ],
            VARIABLE,
            STRING,
        ]],
    )
}
