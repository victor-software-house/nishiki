//! The grammar's rules as tables.
//! For each rule they hold the scopes it adds, how it ends and which patterns
//! it tries, in the grammar's order.
//!
//! A [`Pattern`] is one regular expression of the grammar, written as a matcher
//! in the sibling modules.
//! The pattern lists below flatten the grammar's `include`s.
//! The first pattern that matches at the earliest position therefore wins
//! exactly as in a `TextMate` engine.

mod definitions;
mod groups;
mod quoting;
mod starts;
mod tables;

pub(crate) use tables::rule_definition;

use super::scope::S;
use super::state::Rule;
use crate::scope::{Scopes, scopes};

/// One pattern of the grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(
    clippy::enum_variant_names,
    reason = "the end of a case item's pattern is EndCasePattern"
)]
pub(crate) enum Pattern {
    // Matches that name text and push nothing.
    Comment,
    PipeTime,
    PipeOperator,
    Separator,
    LineContinuation,
    VariableAt,
    VariableDigit,
    VariableSpecial,
    VariableName,
    HerestringWord,
    RedirectOperator,
    RedirectNumber,
    Tilde,
    Glob,
    FloatingKeyword,
    Support,
    Escape,
    Boolean,
    Numeric,
    Unquoted,
    DoubleQuoteEscape,
    BacktickEscape,
    CaseDefault,
    CaseStar,
    CasePlus,
    CaseQuestion,
    CaseAt,
    CasePipe,
    CaseParenOpen,
    CaseChar,
    AnsiEscape,
    AnsiOctal,
    AnsiHex,
    AnsiControl,
    MathOperator,
    MathHex,
    MathSemicolon,
    MathOctal,
    MathOther,
    MathInteger,
    MathName,
    SpecialExpansion,
    ArrayAccess,
    ParameterDigits,
    ParameterName,
    ArgumentMatch,
    WildcardStar,
    BooleanArgument,
    CommandKeyword,
    CommandBuiltin,
    CommandName,
    ArrayNameEquals,
    ArrayBracketEquals,
    ModifiedOption,
    ModifiedMatch,
    LogicalOperator,
    LogicalTest,
    RegexCompare,
    FunctionBlank,
    RedirectFix,
    // Begins of rules.
    AliasBegin,
    ArgumentBegin,
    ArithmeticDoubleBegin,
    ArithmeticSingleBegin,
    ArrayValueBegin,
    CaseBegin,
    CasePatternBegin,
    CaseBodyBegin,
    CaseGroupBegin,
    CaseClassBegin,
    CommandStatementBegin,
    CommandNameBegin,
    CommandQuotedBegin,
    ContinuationDoubleBegin,
    ContinuationSingleBegin,
    ForInBegin,
    ForBegin,
    FunctionBegin,
    FunctionBraceBegin,
    FunctionParenBegin,
    HeredocQuotedIndentBegin,
    HeredocQuotedBegin,
    HeredocIndentBegin,
    HeredocBegin,
    HerestringSingleBegin,
    HerestringDoubleBegin,
    BacktickBegin,
    BacktickCommentBegin,
    BacktickCommentLineBegin,
    LogicalDoubleBegin,
    LogicalSingleBegin,
    LoopForBegin,
    LoopWhileBegin,
    LoopSelectBegin,
    LoopIfBegin,
    GroupBegin,
    ModifiedBegin,
    NormalAssignBegin,
    EnvCommandBegin,
    NormalStatementBegin,
    OptionBegin,
    ParenBegin,
    ExtglobBegin,
    ProcessSubstitutionBegin,
    StringSingleBegin,
    StringDoubleBegin,
    StringAnsiBegin,
    SubshellBegin,
    VariablePositionalBegin,
    VariableBraceBegin,
    WhileBegin,
    // Ends of rules.
    EndStatement,
    EndOption,
    EndArgument,
    EndAlias,
    EndArithmeticDouble,
    EndCase,
    EndCasePattern,
    EndCaseBody,
    EndCommandName,
    EndCommandQuotedDouble,
    EndCommandQuotedSingle,
    EndFunction,
    EndHeredoc,
    EndDone,
    EndFi,
    EndBacktickComment,
    EndBacktickCommentLine,
    /// The rule's own literal, `RuleDefinition::end_literal`.
    EndLiteral,
}

/// What a pattern does when it matches.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Act {
    /// A match rule.
    /// `name` goes on all of its text.
    Match(Scopes<S>),
    /// A begin rule.
    /// It opens the rule.
    Begin(Rule),
    /// A begin rule the matcher chooses.
    BeginChosen,
    /// The end of the innermost rule.
    End,
}

impl Pattern {
    #[expect(clippy::too_many_lines, reason = "one arm per pattern, a table")]
    pub(crate) fn act(self) -> Act {
        use Act::{Begin, BeginChosen, End, Match};
        match self {
            Pattern::HerestringWord => Match(scopes![S::MetaHerestring]),
            Pattern::RedirectOperator => Match(scopes![S::KeywordOperatorRedirect]),
            Pattern::AliasBegin => Begin(Rule::Alias),
            Pattern::ArgumentBegin => Begin(Rule::Argument),
            Pattern::ArithmeticDoubleBegin => Begin(Rule::ArithmeticDouble),
            Pattern::ArithmeticSingleBegin => Begin(Rule::ArithmeticSingle),
            Pattern::ArrayValueBegin => Begin(Rule::ArrayValue),
            Pattern::CaseBegin => Begin(Rule::Case),
            Pattern::CasePatternBegin => Begin(Rule::CasePattern),
            Pattern::CaseBodyBegin => Begin(Rule::CaseBody),
            Pattern::CaseGroupBegin => Begin(Rule::CaseGroup),
            Pattern::CaseClassBegin => Begin(Rule::CaseClass),
            Pattern::CommandStatementBegin => Begin(Rule::CommandStatement),
            Pattern::CommandNameBegin => Begin(Rule::CommandName),
            Pattern::CommandQuotedBegin => BeginChosen,
            Pattern::ContinuationDoubleBegin => Begin(Rule::ContinuationDouble),
            Pattern::ContinuationSingleBegin => Begin(Rule::ContinuationSingle),
            Pattern::ForInBegin => Begin(Rule::ForIn),
            Pattern::ForBegin => Begin(Rule::For),
            Pattern::FunctionBegin => Begin(Rule::Function),
            Pattern::FunctionBraceBegin => Begin(Rule::FunctionBrace),
            Pattern::FunctionParenBegin => Begin(Rule::FunctionParen),
            Pattern::HeredocQuotedIndentBegin => Begin(Rule::HeredocQuotedIndent),
            Pattern::HeredocQuotedBegin => Begin(Rule::HeredocQuoted),
            Pattern::HeredocIndentBegin => Begin(Rule::HeredocIndent),
            Pattern::HeredocBegin => Begin(Rule::Heredoc),
            Pattern::HerestringSingleBegin => Begin(Rule::HerestringSingle),
            Pattern::HerestringDoubleBegin => Begin(Rule::HerestringDouble),
            Pattern::BacktickBegin => Begin(Rule::Backtick),
            Pattern::BacktickCommentBegin => Begin(Rule::BacktickComment),
            Pattern::BacktickCommentLineBegin => Begin(Rule::BacktickCommentLine),
            Pattern::LogicalDoubleBegin => Begin(Rule::LogicalDouble),
            Pattern::LogicalSingleBegin => Begin(Rule::LogicalSingle),
            Pattern::LoopForBegin => Begin(Rule::LoopFor),
            Pattern::LoopWhileBegin => Begin(Rule::LoopWhile),
            Pattern::LoopSelectBegin => Begin(Rule::LoopSelect),
            Pattern::LoopIfBegin => Begin(Rule::LoopIf),
            Pattern::GroupBegin => Begin(Rule::Group),
            Pattern::ModifiedBegin => Begin(Rule::Modified),
            Pattern::NormalAssignBegin => Begin(Rule::NormalAssign),
            Pattern::EnvCommandBegin => Begin(Rule::EnvCommand),
            Pattern::NormalStatementBegin => Begin(Rule::NormalStatement),
            Pattern::OptionBegin => Begin(Rule::Option),
            Pattern::ParenBegin => Begin(Rule::Paren),
            Pattern::ExtglobBegin => Begin(Rule::Extglob),
            Pattern::ProcessSubstitutionBegin => Begin(Rule::ProcessSubstitution),
            Pattern::StringSingleBegin => Begin(Rule::StringSingle),
            Pattern::StringDoubleBegin => Begin(Rule::StringDouble),
            Pattern::StringAnsiBegin => Begin(Rule::StringAnsi),
            Pattern::SubshellBegin => Begin(Rule::Subshell),
            Pattern::VariablePositionalBegin => Begin(Rule::VariablePositional),
            Pattern::VariableBraceBegin => Begin(Rule::VariableBrace),
            Pattern::WhileBegin => Begin(Rule::While),
            Pattern::EndStatement
            | Pattern::EndOption
            | Pattern::EndArgument
            | Pattern::EndAlias
            | Pattern::EndArithmeticDouble
            | Pattern::EndCase
            | Pattern::EndCasePattern
            | Pattern::EndCaseBody
            | Pattern::EndCommandName
            | Pattern::EndCommandQuotedDouble
            | Pattern::EndCommandQuotedSingle
            | Pattern::EndFunction
            | Pattern::EndHeredoc
            | Pattern::EndDone
            | Pattern::EndFi
            | Pattern::EndBacktickComment
            | Pattern::EndBacktickCommentLine
            | Pattern::EndLiteral => End,
            Pattern::Comment
            | Pattern::PipeTime
            | Pattern::PipeOperator
            | Pattern::Separator
            | Pattern::LineContinuation
            | Pattern::VariableAt
            | Pattern::VariableDigit
            | Pattern::VariableSpecial
            | Pattern::VariableName
            | Pattern::RedirectNumber
            | Pattern::Tilde
            | Pattern::Glob
            | Pattern::FloatingKeyword
            | Pattern::Support
            | Pattern::Escape
            | Pattern::Boolean
            | Pattern::Numeric
            | Pattern::Unquoted
            | Pattern::DoubleQuoteEscape
            | Pattern::BacktickEscape
            | Pattern::CaseDefault
            | Pattern::CaseStar
            | Pattern::CasePlus
            | Pattern::CaseQuestion
            | Pattern::CaseAt
            | Pattern::CasePipe
            | Pattern::CaseParenOpen
            | Pattern::CaseChar
            | Pattern::AnsiEscape
            | Pattern::AnsiOctal
            | Pattern::AnsiHex
            | Pattern::AnsiControl
            | Pattern::MathOperator
            | Pattern::MathHex
            | Pattern::MathSemicolon
            | Pattern::MathOctal
            | Pattern::MathOther
            | Pattern::MathInteger
            | Pattern::MathName
            | Pattern::SpecialExpansion
            | Pattern::ArrayAccess
            | Pattern::ParameterDigits
            | Pattern::ParameterName
            | Pattern::ArgumentMatch
            | Pattern::WildcardStar
            | Pattern::BooleanArgument
            | Pattern::CommandKeyword
            | Pattern::CommandBuiltin
            | Pattern::CommandName
            | Pattern::ArrayNameEquals
            | Pattern::ArrayBracketEquals
            | Pattern::ModifiedOption
            | Pattern::ModifiedMatch
            | Pattern::LogicalOperator
            | Pattern::LogicalTest
            | Pattern::RegexCompare
            | Pattern::FunctionBlank
            | Pattern::RedirectFix => Match(S::NO_SCOPES),
        }
    }
}

/// What a rule adds and tries: its definition of the shell's rule table.
#[derive(Debug)]
pub(crate) struct RuleDefinition {
    /// Scopes of everything in the rule, begin and end included.
    pub(crate) name: Scopes<S>,
    /// Scopes of what lies between begin and end.
    pub(crate) content: Scopes<S>,
    /// Prefix of a content scope that ends in the here-document delimiter.
    pub(crate) content_delimiter: Option<&'static str>,
    pub(crate) end: Option<Pattern>,
    /// Whether the end pattern comes after the other patterns.
    pub(crate) end_last: bool,
    /// For [`Pattern::EndLiteral`]: the text that ends the rule.
    pub(crate) end_literal: &'static [u8],
    /// For [`Pattern::EndLiteral`]: the scopes of that text.
    pub(crate) end_scopes: Scopes<S>,
    /// The end pattern and the patterns, in the order they are tried.
    /// A rule's builder leaves the patterns alone here.
    /// `with_tables` places the end among them.
    pub(crate) order: Box<[Pattern]>,
    /// For the byte before a position: which zero-width patterns can match
    /// there, as a slot of [`RuleDefinition::candidates`].
    after: [u8; 256],
    /// Where the candidates for a position are in `arena`, by `Self::slots`.
    index: Vec<(usize, usize)>,
    /// The candidate lists, each in the order the patterns are tried.
    arena: Vec<Pattern>,
    /// Whether the positions inside a run of blanks that no pattern matched
    /// at the start of can be skipped: no pattern matches anywhere.
    pub(crate) skip_blanks: bool,
}

impl RuleDefinition {
    /// The patterns that can match at a position with `byte` and `prev` at and
    /// before it, in order.
    /// `first` is whether it is the first position of a search, and `bol`
    /// whether it starts the line.
    pub(crate) fn candidates(&self, first: bool, bol: bool, prev: u8, byte: u8) -> &[Pattern] {
        let variant = usize::from(first) | (usize::from(bol) << 1);
        let slot = usize::from(self.after[usize::from(prev)]);
        let (start, len) = self.index[(variant * self.slots() + slot) * 256 + usize::from(byte)];
        &self.arena[start..start + len]
    }

    fn slots(&self) -> usize {
        self.index.len() / (4 * 256)
    }
}

#[cfg(test)]
mod tests {
    use super::rule_definition;
    use super::starts::Start;
    use crate::shell::state::Rule;

    #[test]
    fn every_rule_fits_its_tables() {
        for &rule in Rule::ALL {
            let definition = rule_definition(rule);
            let zero_width = definition
                .order
                .iter()
                .filter(|pattern| matches!(pattern.start(), Start::After(_)))
                .count();
            assert!(
                zero_width <= 8,
                "{rule:?}: {zero_width} zero-width patterns"
            );
            assert!(
                definition.slots() <= 256,
                "{rule:?}: {} sets",
                definition.slots()
            );
        }
    }
}
