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
            Pattern::CommandNameBegin
                | Pattern::ContinuationDoubleBegin
                | Pattern::ContinuationSingleBegin
                | Pattern::FunctionBlank
        )
    }

    /// Whether the pattern can match at the start of the line, with no starting
    /// byte in its [`Start`]: it is `^`.
    pub(super) fn at_line_start(self) -> bool {
        matches!(
            self,
            Pattern::EndHeredoc | Pattern::MathOperator | Pattern::NormalStatementBegin
        )
    }

    #[expect(clippy::too_many_lines, reason = "one arm per pattern, a table")]
    pub(super) fn start(self) -> Start {
        use Start::{After, Any, Bytes, Class, Never};
        match self {
            Pattern::Comment => Bytes(b" \t#"),
            Pattern::PipeTime | Pattern::Boolean | Pattern::BooleanArgument => Bytes(b"tf"),
            Pattern::PipeOperator => Bytes(b"!|"),
            Pattern::Separator => Bytes(b";&|"),
            Pattern::LineContinuation
            | Pattern::Escape
            | Pattern::DoubleQuoteEscape
            | Pattern::BacktickEscape
            | Pattern::AnsiEscape
            | Pattern::AnsiOctal
            | Pattern::AnsiHex
            | Pattern::AnsiControl => Bytes(b"\\"),
            Pattern::VariableAt
            | Pattern::VariableDigit
            | Pattern::VariableSpecial
            | Pattern::VariableName
            | Pattern::StringAnsiBegin
            | Pattern::SubshellBegin
            | Pattern::VariablePositionalBegin
            | Pattern::VariableBraceBegin => Bytes(b"$"),
            Pattern::HerestringWord
            | Pattern::HeredocQuotedIndentBegin
            | Pattern::HeredocQuotedBegin
            | Pattern::HeredocIndentBegin
            | Pattern::HeredocBegin
            | Pattern::HerestringSingleBegin
            | Pattern::HerestringDoubleBegin => Bytes(b"<"),
            Pattern::RedirectOperator => Class(redirect_start),
            Pattern::RedirectNumber
            | Pattern::ParameterDigits
            | Pattern::MathOther
            | Pattern::MathInteger => Class(digit),
            Pattern::Tilde => Bytes(b"~"),
            Pattern::Glob => Bytes(b"*?"),
            Pattern::FloatingKeyword => Bytes(b"tedif"),
            Pattern::Support => Bytes(b".:"),
            Pattern::Numeric => Class(number_start),
            Pattern::Unquoted => Class(is_unquoted),
            Pattern::CaseDefault => Bytes(b" \t*"),
            Pattern::CaseStar | Pattern::WildcardStar => Bytes(b"*"),
            Pattern::CasePlus => Bytes(b"+"),
            Pattern::CaseQuestion => Bytes(b"?"),
            Pattern::CaseAt => Bytes(b"@"),
            Pattern::CasePipe => Bytes(b"|"),
            Pattern::CaseParenOpen
            | Pattern::CaseGroupBegin
            | Pattern::ArithmeticDoubleBegin
            | Pattern::ArithmeticSingleBegin
            | Pattern::FunctionParenBegin
            | Pattern::ParenBegin => Bytes(b"("),
            Pattern::CaseChar => Class(case_char),
            Pattern::MathOperator => Class(math_operator),
            Pattern::MathHex | Pattern::MathOctal => Bytes(b"0"),
            Pattern::MathSemicolon => Bytes(b";"),
            Pattern::MathName => Class(math_name),
            Pattern::SpecialExpansion => Bytes(b"!:*@#%/"),
            Pattern::ArrayAccess
            | Pattern::ArrayBracketEquals
            | Pattern::CaseClassBegin
            | Pattern::LogicalDoubleBegin
            | Pattern::LogicalSingleBegin => Bytes(b"["),
            Pattern::ParameterName | Pattern::ArrayNameEquals | Pattern::ModifiedMatch => {
                Class(is_name)
            }
            Pattern::ArgumentMatch => Class(blank_or_unquoted),
            Pattern::CommandKeyword => Bytes(b"crb"),
            Pattern::CommandBuiltin => Class(builtin_start),
            Pattern::CommandName => Class(is_command_name),
            Pattern::ModifiedOption | Pattern::LogicalTest => Bytes(b"-"),
            Pattern::LogicalOperator => Bytes(b"=!<>&|"),
            Pattern::RegexCompare => Bytes(b"="),
            Pattern::RedirectFix => Bytes(b">"),
            Pattern::AliasBegin => Bytes(b" \ta"),
            Pattern::ArgumentBegin | Pattern::OptionBegin => Bytes(b" \t"),
            Pattern::ArrayValueBegin | Pattern::NormalAssignBegin => Class(name_or_blank),
            Pattern::ModifiedBegin => Bytes(b"rdtel"),
            Pattern::CaseBegin => Bytes(b"c"),
            Pattern::CasePatternBegin | Pattern::EndBacktickComment => Any,
            Pattern::CaseBodyBegin => After(b")"),
            Pattern::CommandStatementBegin => Class(command_statement_start),
            Pattern::CommandNameBegin
            | Pattern::ContinuationDoubleBegin
            | Pattern::ContinuationSingleBegin
            | Pattern::FunctionBlank
            | Pattern::EndHeredoc
            | Pattern::EndLiteral => Never,
            Pattern::CommandQuotedBegin => Bytes(br#"$"'"#),
            Pattern::ForInBegin | Pattern::ForBegin | Pattern::LoopForBegin | Pattern::EndFi => {
                Bytes(b"f")
            }
            Pattern::FunctionBegin => Class(function_start),
            Pattern::FunctionBraceBegin | Pattern::GroupBegin => Bytes(b"{"),
            Pattern::BacktickBegin | Pattern::EndBacktickCommentLine => Bytes(b"`"),
            Pattern::BacktickCommentBegin | Pattern::BacktickCommentLineBegin => Bytes(b"#"),
            Pattern::LoopWhileBegin | Pattern::WhileBegin => Bytes(b"wu"),
            Pattern::LoopSelectBegin => Bytes(b"s"),
            Pattern::LoopIfBegin => Bytes(b"i"),
            Pattern::EnvCommandBegin => After(b" \t"),
            Pattern::NormalStatementBegin => After(b"!&(;`{| "),
            Pattern::ExtglobBegin => Bytes(b"!*+?@"),
            Pattern::ProcessSubstitutionBegin => Bytes(b"<>"),
            Pattern::StringSingleBegin => Bytes(b"'"),
            Pattern::StringDoubleBegin => Bytes(br#"$""#),
            Pattern::EndStatement | Pattern::EndOption => Bytes(b"&);`{|}] \t#\n"),
            Pattern::EndArgument => Bytes(b" \t&;|)`\n"),
            Pattern::EndAlias => Bytes(b" \t;&|\n"),
            Pattern::EndArithmeticDouble => Bytes(b")"),
            Pattern::EndCase => Bytes(b"e"),
            Pattern::EndCasePattern => Bytes(b"e)"),
            Pattern::EndCaseBody => Bytes(b";e"),
            Pattern::EndCommandName => Bytes(b" \t&;|)`<\n"),
            Pattern::EndCommandQuotedDouble => After(br#"""#),
            Pattern::EndCommandQuotedSingle => After(b"'"),
            Pattern::EndFunction => After(b")}"),
            Pattern::EndDone => Bytes(b"d"),
        }
    }
}
