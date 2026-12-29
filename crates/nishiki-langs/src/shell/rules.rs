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
            Self::HerestringWord => Match(scopes![S::MetaHerestring]),
            Self::RedirectOperator => Match(scopes![S::KeywordOperatorRedirect]),
            Self::AliasBegin => Begin(Rule::Alias),
            Self::ArgumentBegin => Begin(Rule::Argument),
            Self::ArithmeticDoubleBegin => Begin(Rule::ArithmeticDouble),
            Self::ArithmeticSingleBegin => Begin(Rule::ArithmeticSingle),
            Self::ArrayValueBegin => Begin(Rule::ArrayValue),
            Self::CaseBegin => Begin(Rule::Case),
            Self::CasePatternBegin => Begin(Rule::CasePattern),
            Self::CaseBodyBegin => Begin(Rule::CaseBody),
            Self::CaseGroupBegin => Begin(Rule::CaseGroup),
            Self::CaseClassBegin => Begin(Rule::CaseClass),
            Self::CommandStatementBegin => Begin(Rule::CommandStatement),
            Self::CommandNameBegin => Begin(Rule::CommandName),
            Self::CommandQuotedBegin => BeginChosen,
            Self::ContinuationDoubleBegin => Begin(Rule::ContinuationDouble),
            Self::ContinuationSingleBegin => Begin(Rule::ContinuationSingle),
            Self::ForInBegin => Begin(Rule::ForIn),
            Self::ForBegin => Begin(Rule::For),
            Self::FunctionBegin => Begin(Rule::Function),
            Self::FunctionBraceBegin => Begin(Rule::FunctionBrace),
            Self::FunctionParenBegin => Begin(Rule::FunctionParen),
            Self::HeredocQuotedIndentBegin => Begin(Rule::HeredocQuotedIndent),
            Self::HeredocQuotedBegin => Begin(Rule::HeredocQuoted),
            Self::HeredocIndentBegin => Begin(Rule::HeredocIndent),
            Self::HeredocBegin => Begin(Rule::Heredoc),
            Self::HerestringSingleBegin => Begin(Rule::HerestringSingle),
            Self::HerestringDoubleBegin => Begin(Rule::HerestringDouble),
            Self::BacktickBegin => Begin(Rule::Backtick),
            Self::BacktickCommentBegin => Begin(Rule::BacktickComment),
            Self::BacktickCommentLineBegin => Begin(Rule::BacktickCommentLine),
            Self::LogicalDoubleBegin => Begin(Rule::LogicalDouble),
            Self::LogicalSingleBegin => Begin(Rule::LogicalSingle),
            Self::LoopForBegin => Begin(Rule::LoopFor),
            Self::LoopWhileBegin => Begin(Rule::LoopWhile),
            Self::LoopSelectBegin => Begin(Rule::LoopSelect),
            Self::LoopIfBegin => Begin(Rule::LoopIf),
            Self::GroupBegin => Begin(Rule::Group),
            Self::ModifiedBegin => Begin(Rule::Modified),
            Self::NormalAssignBegin => Begin(Rule::NormalAssign),
            Self::EnvCommandBegin => Begin(Rule::EnvCommand),
            Self::NormalStatementBegin => Begin(Rule::NormalStatement),
            Self::OptionBegin => Begin(Rule::Option),
            Self::ParenBegin => Begin(Rule::Paren),
            Self::ExtglobBegin => Begin(Rule::Extglob),
            Self::ProcessSubstitutionBegin => Begin(Rule::ProcessSubstitution),
            Self::StringSingleBegin => Begin(Rule::StringSingle),
            Self::StringDoubleBegin => Begin(Rule::StringDouble),
            Self::StringAnsiBegin => Begin(Rule::StringAnsi),
            Self::SubshellBegin => Begin(Rule::Subshell),
            Self::VariablePositionalBegin => Begin(Rule::VariablePositional),
            Self::VariableBraceBegin => Begin(Rule::VariableBrace),
            Self::WhileBegin => Begin(Rule::While),
            Self::EndStatement
            | Self::EndOption
            | Self::EndArgument
            | Self::EndAlias
            | Self::EndArithmeticDouble
            | Self::EndCase
            | Self::EndCasePattern
            | Self::EndCaseBody
            | Self::EndCommandName
            | Self::EndCommandQuotedDouble
            | Self::EndCommandQuotedSingle
            | Self::EndFunction
            | Self::EndHeredoc
            | Self::EndDone
            | Self::EndFi
            | Self::EndBacktickComment
            | Self::EndBacktickCommentLine
            | Self::EndLiteral => End,
            Self::Comment
            | Self::PipeTime
            | Self::PipeOperator
            | Self::Separator
            | Self::LineContinuation
            | Self::VariableAt
            | Self::VariableDigit
            | Self::VariableSpecial
            | Self::VariableName
            | Self::RedirectNumber
            | Self::Tilde
            | Self::Glob
            | Self::FloatingKeyword
            | Self::Support
            | Self::Escape
            | Self::Boolean
            | Self::Numeric
            | Self::Unquoted
            | Self::DoubleQuoteEscape
            | Self::BacktickEscape
            | Self::CaseDefault
            | Self::CaseStar
            | Self::CasePlus
            | Self::CaseQuestion
            | Self::CaseAt
            | Self::CasePipe
            | Self::CaseParenOpen
            | Self::CaseChar
            | Self::AnsiEscape
            | Self::AnsiOctal
            | Self::AnsiHex
            | Self::AnsiControl
            | Self::MathOperator
            | Self::MathHex
            | Self::MathSemicolon
            | Self::MathOctal
            | Self::MathOther
            | Self::MathInteger
            | Self::MathName
            | Self::SpecialExpansion
            | Self::ArrayAccess
            | Self::ParameterDigits
            | Self::ParameterName
            | Self::ArgumentMatch
            | Self::WildcardStar
            | Self::BooleanArgument
            | Self::CommandKeyword
            | Self::CommandBuiltin
            | Self::CommandName
            | Self::ArrayNameEquals
            | Self::ArrayBracketEquals
            | Self::ModifiedOption
            | Self::ModifiedMatch
            | Self::LogicalOperator
            | Self::LogicalTest
            | Self::RegexCompare
            | Self::FunctionBlank
            | Self::RedirectFix => Match(S::NO_SCOPES),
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

/// Where in the line a search tries its patterns.
#[derive(Clone, Copy, Debug)]
pub(crate) enum SearchPlace {
    /// The start of the line, which is also the first position of its search.
    LineStart,
    /// The first position of the search.
    First,
    /// A later position.
    Later,
}

impl RuleDefinition {
    /// The patterns that can match at a position with `byte` and `prev` at and
    /// before it, in order.
    pub(crate) fn candidates(&self, place: SearchPlace, prev: u8, byte: u8) -> &[Pattern] {
        // Bit 0 is the first position of a search, and bit 1 the start of the
        // line.
        let variant = match place {
            SearchPlace::Later => 0,
            SearchPlace::First => 1,
            SearchPlace::LineStart => 3,
        };
        let slot = usize::from(self.after.get(usize::from(prev)).copied().unwrap_or(0));
        let &(start, len) = self
            .index
            .get((variant * self.slots() + slot) * 256 + usize::from(byte))
            .unwrap_or(&(0, 0));
        self.arena.get(start..start + len).unwrap_or_default()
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
            assert!(
                definition.order.len() <= super::tables::MASK_BITS,
                "{rule:?}: {} patterns exceed bitmask width",
                definition.order.len()
            );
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
