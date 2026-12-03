//! Starting-byte classes and anchor predicates for shell patterns.

use super::super::matchers::{is_command_name, is_name, is_unquoted};
use super::Pattern;

/// Where a pattern can start to match, for skipping the positions where no
/// pattern of a rule can.
/// Each variant over-approximates: a position it excludes cannot match.
/// The engine always tries the first position of a search, the start of the
/// line and the end of the text.
/// Patterns that need `\\G`, `^` or `$` therefore say [`Start::Never`].
#[derive(Clone, Copy)]
pub(super) enum Start {
    /// The byte at the position is one of these.
    Bytes(&'static [u8]),
    /// The byte at the position is in this class.
    Class(fn(u8) -> bool),
    /// A zero-width match after one of these bytes.
    After(&'static [u8]),
    /// Anywhere: the rule skips no positions.
    Any,
    /// Only where [`Pattern::anchored`] or [`Pattern::at_line_start`] allow.
    Never,
}

fn digit(b: u8) -> bool {
    b.is_ascii_digit()
}

fn name_or_blank(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b' ' | b'\t')
}

fn redirect_start(b: u8) -> bool {
    b.is_ascii_digit() || matches!(b, b'&' | b'<' | b'>')
}

fn number_start(b: u8) -> bool {
    b.is_ascii_digit() || b == b'-'
}

fn blank_or_unquoted(b: u8) -> bool {
    matches!(b, b' ' | b'\t') || is_unquoted(b)
}

fn case_char(b: u8) -> bool {
    !matches!(
        b,
        b'\t' | b'\n' | b' ' | b')' | b'*' | b'?' | b'@' | b'[' | b'|'
    )
}

fn math_operator(b: u8) -> bool {
    matches!(
        b,
        b'+' | b'-'
            | b'!'
            | b'~'
            | b'*'
            | b'%'
            | b'/'
            | b'<'
            | b'>'
            | b'='
            | b','
            | b':'
            | b'?'
            | b'|'
            | b'&'
            | b'^'
    )
}

fn math_name(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn builtin_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || matches!(b, b'.' | b':')
}

fn command_statement_start(b: u8) -> bool {
    !matches!(
        b,
        b'\n' | b'!' | b'#' | b'&' | b'(' | b')' | b'<' | b'>' | b'[' | b'{' | b'|' | b';'
    )
}

fn function_start(b: u8) -> bool {
    !matches!(b, b'\n' | b'\r' | b'"' | b'\'' | b'(' | b')' | b'=')
}

impl Pattern {
    /// Whether the pattern can match at the first position of a search, with
    /// no starting byte in its [`Start`]: it is `\\G`.
    pub(super) fn anchored(self) -> bool {
        matches!(
            self,
            Self::CommandNameBegin
                | Self::ContinuationDoubleBegin
                | Self::ContinuationSingleBegin
                | Self::FunctionBlank
        )
    }

    /// Whether the pattern can match at the start of the line, with no starting
    /// byte in its [`Start`]: it is `^`.
    pub(super) fn at_line_start(self) -> bool {
        matches!(
            self,
            Self::EndHeredoc | Self::MathOperator | Self::NormalStatementBegin
        )
    }

    #[expect(clippy::too_many_lines, reason = "one arm per pattern, a table")]
    pub(super) fn start(self) -> Start {
        use Start::{After, Any, Bytes, Class, Never};
        match self {
            Self::Comment => Bytes(b" \t#"),
            Self::PipeTime | Self::Boolean | Self::BooleanArgument => Bytes(b"tf"),
            Self::PipeOperator => Bytes(b"!|"),
            Self::Separator => Bytes(b";&|"),
            Self::LineContinuation
            | Self::Escape
            | Self::DoubleQuoteEscape
            | Self::BacktickEscape
            | Self::AnsiEscape
            | Self::AnsiOctal
            | Self::AnsiHex
            | Self::AnsiControl => Bytes(b"\\"),
            Self::VariableAt
            | Self::VariableDigit
            | Self::VariableSpecial
            | Self::VariableName
            | Self::StringAnsiBegin
            | Self::SubshellBegin
            | Self::VariablePositionalBegin
            | Self::VariableBraceBegin => Bytes(b"$"),
            Self::HerestringWord
            | Self::HeredocQuotedIndentBegin
            | Self::HeredocQuotedBegin
            | Self::HeredocIndentBegin
            | Self::HeredocBegin
            | Self::HerestringSingleBegin
            | Self::HerestringDoubleBegin => Bytes(b"<"),
            Self::RedirectOperator => Class(redirect_start),
            Self::RedirectNumber | Self::ParameterDigits | Self::MathOther | Self::MathInteger => {
                Class(digit)
            }
            Self::Tilde => Bytes(b"~"),
            Self::Glob => Bytes(b"*?"),
            Self::FloatingKeyword => Bytes(b"tedif"),
            Self::Support => Bytes(b".:"),
            Self::Numeric => Class(number_start),
            Self::Unquoted => Class(is_unquoted),
            Self::CaseDefault => Bytes(b" \t*"),
            Self::CaseStar | Self::WildcardStar => Bytes(b"*"),
            Self::CasePlus => Bytes(b"+"),
            Self::CaseQuestion => Bytes(b"?"),
            Self::CaseAt => Bytes(b"@"),
            Self::CasePipe => Bytes(b"|"),
            Self::CaseParenOpen
            | Self::CaseGroupBegin
            | Self::ArithmeticDoubleBegin
            | Self::ArithmeticSingleBegin
            | Self::FunctionParenBegin
            | Self::ParenBegin => Bytes(b"("),
            Self::CaseChar => Class(case_char),
            Self::MathOperator => Class(math_operator),
            Self::MathHex | Self::MathOctal => Bytes(b"0"),
            Self::MathSemicolon => Bytes(b";"),
            Self::MathName => Class(math_name),
            Self::SpecialExpansion => Bytes(b"!:*@#%/"),
            Self::ArrayAccess
            | Self::ArrayBracketEquals
            | Self::CaseClassBegin
            | Self::LogicalDoubleBegin
            | Self::LogicalSingleBegin => Bytes(b"["),
            Self::ParameterName | Self::ArrayNameEquals | Self::ModifiedMatch => Class(is_name),
            Self::ArgumentMatch => Class(blank_or_unquoted),
            Self::CommandKeyword => Bytes(b"crb"),
            Self::CommandBuiltin => Class(builtin_start),
            Self::CommandName => Class(is_command_name),
            Self::ModifiedOption | Self::LogicalTest => Bytes(b"-"),
            Self::LogicalOperator => Bytes(b"=!<>&|"),
            Self::RegexCompare => Bytes(b"="),
            Self::RedirectFix => Bytes(b">"),
            Self::AliasBegin => Bytes(b" \ta"),
            Self::ArgumentBegin | Self::OptionBegin => Bytes(b" \t"),
            Self::ArrayValueBegin | Self::NormalAssignBegin => Class(name_or_blank),
            Self::ModifiedBegin => Bytes(b"rdtel"),
            Self::CaseBegin => Bytes(b"c"),
            Self::CasePatternBegin | Self::EndBacktickComment => Any,
            Self::CaseBodyBegin => After(b")"),
            Self::CommandStatementBegin => Class(command_statement_start),
            Self::CommandNameBegin
            | Self::ContinuationDoubleBegin
            | Self::ContinuationSingleBegin
            | Self::FunctionBlank
            | Self::EndHeredoc
            | Self::EndLiteral => Never,
            Self::CommandQuotedBegin => Bytes(br#"$"'"#),
            Self::ForInBegin | Self::ForBegin | Self::LoopForBegin | Self::EndFi => Bytes(b"f"),
            Self::FunctionBegin => Class(function_start),
            Self::FunctionBraceBegin | Self::GroupBegin => Bytes(b"{"),
            Self::BacktickBegin | Self::EndBacktickCommentLine => Bytes(b"`"),
            Self::BacktickCommentBegin | Self::BacktickCommentLineBegin => Bytes(b"#"),
            Self::LoopWhileBegin | Self::WhileBegin => Bytes(b"wu"),
            Self::LoopSelectBegin => Bytes(b"s"),
            Self::LoopIfBegin => Bytes(b"i"),
            Self::EnvCommandBegin => After(b" \t"),
            Self::NormalStatementBegin => After(b"!&(;`{| "),
            Self::ExtglobBegin => Bytes(b"!*+?@"),
            Self::ProcessSubstitutionBegin => Bytes(b"<>"),
            Self::StringSingleBegin => Bytes(b"'"),
            Self::StringDoubleBegin => Bytes(br#"$""#),
            Self::EndStatement | Self::EndOption => Bytes(b"&);`{|}] \t#\n"),
            Self::EndArgument => Bytes(b" \t&;|)`\n"),
            Self::EndAlias => Bytes(b" \t;&|\n"),
            Self::EndArithmeticDouble => Bytes(b")"),
            Self::EndCase => Bytes(b"e"),
            Self::EndCasePattern => Bytes(b"e)"),
            Self::EndCaseBody => Bytes(b";e"),
            Self::EndCommandName => Bytes(b" \t&;|)`<\n"),
            Self::EndCommandQuotedDouble => After(br#"""#),
            Self::EndCommandQuotedSingle => After(b"'"),
            Self::EndFunction => After(b")}"),
            Self::EndDone => Bytes(b"d"),
        }
    }
}
