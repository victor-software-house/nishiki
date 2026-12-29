//! Rule definitions for statements, commands, loops, `case` and functions.

use super::{
    Pattern, RuleDefinition,
    groups::{
        ARG_B, ARGUMENT_MATCH, ARITHMETIC_DOUBLE, CASE_CONTEXT, COMMENT, HEREDOC, INITIAL_CONTEXT,
        LINE_CONTINUATION, MATH, MATH_OPERATORS, NORMAL_CONTEXT, NUMERIC, OPTION_BEGIN,
        OPTION_CONTEXT, STRING, TYPICAL_STATEMENTS, UNQUOTED, VARIABLE, definition, lit,
    },
    quoting,
};
use crate::{
    scope::scopes,
    shell::{scope::S, state::Rule},
};

#[expect(clippy::too_many_lines, reason = "one arm per rule, a table")]
pub(super) fn build(rule: Rule) -> RuleDefinition {
    const NORMAL: &[&[Pattern]] = NORMAL_CONTEXT;
    const INITIAL: &[&[Pattern]] = INITIAL_CONTEXT;
    const TYPICAL: &[&[Pattern]] = TYPICAL_STATEMENTS;
    const OPTION: &[&[Pattern]] = OPTION_CONTEXT;
    match rule {
        Rule::Root | Rule::RetokenisedInitial => {
            definition(S::NO_SCOPES, S::NO_SCOPES, None, &[INITIAL])
        }
        Rule::Alias => definition(
            scopes![S::MetaExpressionAssignmentAlias],
            S::NO_SCOPES,
            Some(Pattern::EndAlias),
            &[NORMAL],
        ),
        Rule::Argument => definition(
            scopes![S::MetaArgument],
            S::NO_SCOPES,
            Some(Pattern::EndArgument),
            &[&[ARGUMENT_MATCH], NORMAL, &[LINE_CONTINUATION]],
        ),
        Rule::ArithmeticDouble => definition(
            scopes![S::MetaArithmetic],
            S::NO_SCOPES,
            Some(Pattern::EndArithmeticDouble),
            &[&[VARIABLE, MATH, STRING]],
        ),
        Rule::ArithmeticSingle => lit(
            scopes![S::MetaArithmetic],
            S::NO_SCOPES,
            b")",
            scopes![S::PunctuationSectionArithmeticSingle],
            &[&[VARIABLE, MATH, STRING]],
        ),
        Rule::ArrayValue => lit(
            S::NO_SCOPES,
            S::NO_SCOPES,
            b")",
            scopes![S::PunctuationDefinitionArray],
            &[
                &[
                    COMMENT,
                    &[Pattern::ArrayNameEquals, Pattern::ArrayBracketEquals],
                ],
                NORMAL,
                &[UNQUOTED],
            ],
        ),
        Rule::Case => definition(
            scopes![S::MetaCase],
            S::NO_SCOPES,
            Some(Pattern::EndCase),
            &[&[
                COMMENT,
                &[
                    Pattern::CaseDefault,
                    Pattern::CasePatternBegin,
                    Pattern::CaseBodyBegin,
                ],
            ]],
        ),
        Rule::CasePattern => definition(
            scopes![S::MetaCaseEntryPattern],
            S::NO_SCOPES,
            Some(Pattern::EndCasePattern),
            &[&[CASE_CONTEXT, STRING, &[Pattern::CaseChar]]],
        ),
        Rule::CaseBody => definition(
            scopes![S::MetaCaseEntryBody],
            S::NO_SCOPES,
            Some(Pattern::EndCaseBody),
            &[TYPICAL, INITIAL],
        ),
        Rule::CaseGroup => lit(
            scopes![S::MetaParen],
            S::NO_SCOPES,
            b")",
            scopes![
                S::PunctuationDefinitionGroup,
                S::PunctuationDefinitionRegexGroup,
            ],
            &[&[CASE_CONTEXT, STRING, &[Pattern::CaseChar]]],
        ),
        Rule::CaseClass => lit(
            scopes![S::StringRegexpCharacterClass],
            S::NO_SCOPES,
            b"]",
            scopes![S::PunctuationDefinitionCharacterClass],
            &[&[&[Pattern::Escape]]],
        ),
        Rule::CommandStatement => definition(
            scopes![S::MetaStatementCommand],
            S::NO_SCOPES,
            Some(Pattern::EndStatement),
            &[&[
                &[Pattern::CommandNameBegin],
                LINE_CONTINUATION,
                OPTION_BEGIN,
                ARG_B,
                STRING,
                HEREDOC,
            ]],
        ),
        Rule::CommandName => definition(
            scopes![S::MetaStatementCommandName],
            S::NO_SCOPES,
            Some(Pattern::EndCommandName),
            &[&[
                &[Pattern::CommandKeyword, Pattern::CommandBuiltin],
                VARIABLE,
                &[Pattern::CommandName, Pattern::CommandQuotedBegin],
                LINE_CONTINUATION,
                UNQUOTED,
            ]],
        ),
        Rule::CommandQuotedDouble => definition(
            S::NO_SCOPES,
            S::NO_SCOPES,
            Some(Pattern::EndCommandQuotedDouble),
            &[&[&[
                Pattern::ContinuationSingleBegin,
                Pattern::ContinuationDoubleBegin,
            ]]],
        ),
        Rule::CommandQuotedSingle => definition(
            S::NO_SCOPES,
            S::NO_SCOPES,
            Some(Pattern::EndCommandQuotedSingle),
            &[&[&[
                Pattern::ContinuationSingleBegin,
                Pattern::ContinuationDoubleBegin,
            ]]],
        ),
        Rule::ContinuationDouble => quoting::continuation_double(),
        Rule::ContinuationSingle => quoting::continuation_single(),
        Rule::ForIn => definition(
            scopes![S::MetaForIn],
            S::NO_SCOPES,
            Some(Pattern::EndStatement),
            &[&[STRING, UNQUOTED], NORMAL],
        ),
        Rule::For => definition(
            scopes![S::MetaFor],
            S::NO_SCOPES,
            Some(Pattern::EndStatement),
            &[&[ARITHMETIC_DOUBLE], NORMAL],
        ),
        Rule::Function => RuleDefinition {
            end_last: true,
            ..definition(
                scopes![S::MetaFunction],
                S::NO_SCOPES,
                Some(Pattern::EndFunction),
                &[
                    &[&[
                        Pattern::FunctionBlank,
                        Pattern::FunctionBraceBegin,
                        Pattern::FunctionParenBegin,
                    ]],
                    INITIAL,
                ],
            )
        },
        Rule::FunctionBrace => lit(
            scopes![S::MetaFunctionBody],
            S::NO_SCOPES,
            b"}",
            scopes![
                S::PunctuationDefinitionGroup,
                S::PunctuationSectionFunctionDefinition,
            ],
            &[INITIAL],
        ),
        Rule::FunctionParen => lit(
            scopes![S::MetaFunctionBody],
            S::NO_SCOPES,
            b")",
            scopes![
                S::PunctuationDefinitionGroup,
                S::PunctuationSectionFunctionDefinition,
            ],
            &[INITIAL],
        ),
        Rule::HeredocQuotedIndent => quoting::heredoc_quoted_indent(),
        Rule::HeredocQuoted => quoting::heredoc_quoted(),
        Rule::HeredocIndent => quoting::heredoc_indent(),
        Rule::Heredoc => quoting::heredoc_plain(),
        Rule::HerestringSingle => quoting::herestring_single(),
        Rule::HerestringDouble => quoting::herestring_double(),
        Rule::Backtick => quoting::backtick(),
        Rule::BacktickComment => quoting::backtick_comment(),
        Rule::BacktickCommentLine => quoting::backtick_comment_line(),
        Rule::LogicalDouble => quoting::logical_double(),
        Rule::LogicalSingle => quoting::logical_single(),
        Rule::LoopFor => definition(
            scopes![S::MetaScopeForInLoop],
            S::NO_SCOPES,
            Some(Pattern::EndDone),
            &[INITIAL],
        ),
        Rule::LoopWhile => definition(
            scopes![S::MetaScopeWhileLoop],
            S::NO_SCOPES,
            Some(Pattern::EndDone),
            &[INITIAL],
        ),
        Rule::LoopSelect => definition(
            scopes![S::MetaScopeSelectBlock],
            S::NO_SCOPES,
            Some(Pattern::EndDone),
            &[INITIAL],
        ),
        Rule::LoopIf => definition(
            scopes![S::MetaScopeIfBlock],
            S::NO_SCOPES,
            Some(Pattern::EndFi),
            &[INITIAL],
        ),
        Rule::Group => lit(
            scopes![S::MetaScopeGroup],
            S::NO_SCOPES,
            b"}",
            scopes![S::PunctuationDefinitionGroup],
            &[INITIAL],
        ),
        Rule::Modified => definition(
            scopes![S::MetaStatement, S::MetaExpressionAssignmentModified],
            S::NO_SCOPES,
            Some(Pattern::EndStatement),
            &[
                &[&[
                    Pattern::ModifiedOption,
                    Pattern::ArrayValueBegin,
                    Pattern::ModifiedMatch,
                ]],
                NORMAL,
            ],
        ),
        Rule::NormalAssign => definition(
            scopes![S::MetaExpressionAssignment],
            S::NO_SCOPES,
            Some(Pattern::EndStatement),
            &[
                &[
                    COMMENT,
                    STRING,
                    &[Pattern::NormalAssignBegin, Pattern::EnvCommandBegin],
                    UNQUOTED,
                ],
                NORMAL,
            ],
        ),
        Rule::EnvCommand => definition(
            scopes![S::MetaStatementCommandEnv],
            S::NO_SCOPES,
            Some(Pattern::EndStatement),
            &[&[
                &[Pattern::CommandNameBegin],
                LINE_CONTINUATION,
                OPTION_BEGIN,
                ARG_B,
                STRING,
            ]],
        ),
        Rule::NormalStatement => definition(
            scopes![S::MetaStatement],
            S::NO_SCOPES,
            Some(Pattern::EndStatement),
            &[TYPICAL],
        ),
        Rule::Option => definition(
            S::NO_SCOPES,
            scopes![S::StringUnquotedArgumentBare, S::ConstantOtherOptionBare],
            Some(Pattern::EndOption),
            &[OPTION],
        ),
        Rule::Paren => quoting::paren(),
        Rule::Extglob => quoting::extglob(),
        Rule::ProcessSubstitution => quoting::process_substitution(),
        Rule::StringSingle => quoting::string_single(),
        Rule::StringDouble => quoting::string_double(),
        Rule::StringAnsi => quoting::string_ansi(),
        Rule::Subshell => quoting::subshell(),
        Rule::VariablePositional => quoting::variable_positional(),
        Rule::VariableBrace => quoting::variable_brace(),
        Rule::While => definition(
            scopes![S::MetaWhile],
            S::NO_SCOPES,
            Some(Pattern::EndStatement),
            &[
                &[LINE_CONTINUATION, MATH_OPERATORS, OPTION_BEGIN, UNQUOTED],
                NORMAL,
                &[STRING],
            ],
        ),
        Rule::RetokenisedArgument => definition(
            S::NO_SCOPES,
            S::NO_SCOPES,
            None,
            &[&[
                &[Pattern::WildcardStar],
                VARIABLE,
                NUMERIC,
                &[Pattern::BooleanArgument],
            ]],
        ),
        Rule::RetokenisedOptions => definition(
            S::NO_SCOPES,
            S::NO_SCOPES,
            None,
            &[&[&[Pattern::ModifiedOption]]],
        ),
        Rule::RetokenisedString => definition(S::NO_SCOPES, S::NO_SCOPES, None, &[&[STRING]]),
        Rule::RetokenisedArrayAccess => definition(
            S::NO_SCOPES,
            S::NO_SCOPES,
            None,
            &[&[&[Pattern::SpecialExpansion], STRING, VARIABLE]],
        ),
        Rule::RetokenisedHeredocRest => definition(
            S::NO_SCOPES,
            S::NO_SCOPES,
            None,
            &[&[&[Pattern::RedirectFix]], TYPICAL],
        ),
    }
}
