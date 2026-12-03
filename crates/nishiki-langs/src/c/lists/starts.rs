//! First-byte predicates and position flags for C pattern dispatch tables.

use super::Pattern;

/// The bucket index for the byte at `p`.
/// Bucket 256 is the end of the text.
pub(in crate::c) const EOT: usize = 256;

fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t'..=b'\r') || b >= 0x80
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

/// Whether a match of `p` can start at the byte `b`.
/// The answer is conservative.
/// A pattern may start at more bytes than it should, never at fewer.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per pattern, the table of first bytes"
)]
pub(super) fn starts(p: Pattern, b: u8) -> bool {
    let call = is_ident(b)
        || matches!(
            b,
            b':' | b'-' | b'!' | b'&' | b'*' | b'+' | b'<' | b'=' | b'>' | b'(' | b'['
        );
    match p {
        Pattern::DocLine
        | Pattern::DocBlockBegin
        | Pattern::BlockComment
        | Pattern::LineComment => is_ws(b) || b == b'/',
        Pattern::DocBlockOne
        | Pattern::BannerBlock
        | Pattern::BannerLine
        | Pattern::InlineComment
        | Pattern::LineSlash => b == b'/',
        Pattern::LineLeading => matches!(b, b' ' | b'\t' | b'/'),
        Pattern::DoxygenBare
        | Pattern::DoxygenItalic
        | Pattern::DoxygenBold
        | Pattern::DoxygenRaw
        | Pattern::DoxygenWordA
        | Pattern::DoxygenWordB
        | Pattern::DoxygenParameter
        | Pattern::DoxygenWordC
        | Pattern::DoxygenWordD => matches!(b, b'@' | b'\\'),
        Pattern::Gtkdoc => b == b'@' || b.is_ascii_uppercase(),
        Pattern::InlineEnd | Pattern::InlineStar => b == b'*',
        Pattern::DoubleQuote
        | Pattern::DefineDoubleQuoteBegin
        | Pattern::DiagnosticDoubleQuoteBegin
        | Pattern::IncludeDoubleQuoteBegin => b == b'"',
        Pattern::SingleQuote
        | Pattern::DefineSingleQuoteBegin
        | Pattern::DiagnosticSingleQuoteBegin
        | Pattern::NumberSeparator => b == b'\'',
        Pattern::EscChar
        | Pattern::EscBackslash
        | Pattern::EscInvalid
        | Pattern::LineContinuation => b == b'\\',
        Pattern::Placeholder | Pattern::PlaceholderBad => b == b'%',
        Pattern::Number => b == b'.' || b.is_ascii_digit() || b >= 0x80,
        Pattern::Typedef => b == b't',
        Pattern::Sizeof
        | Pattern::Primitive
        | Pattern::BuiltIn
        | Pattern::EnumStructUnion
        | Pattern::AsmBegin
        | Pattern::Modifier
        | Pattern::ConstLang
        | Pattern::SysTypes
        | Pattern::Pthread
        | Pattern::Stdint
        | Pattern::MacConst
        | Pattern::MacType
        | Pattern::PosixReserved
        | Pattern::Predefined
        | Pattern::KeywordControl
        | Pattern::ConditionalConstant
        | Pattern::FunctionDefinitionBegin => is_ident(b),
        Pattern::Decrement => b == b'-',
        Pattern::Increment => b == b'+',
        Pattern::CompoundAssign | Pattern::Arith => matches!(b, b'-' | b'%' | b'*' | b'+' | b'/'),
        Pattern::BitwiseAssign => matches!(b, b'&' | b'^' | b'<' | b'>' | b'|'),
        Pattern::Shift => matches!(b, b'<' | b'>'),
        Pattern::Compare => matches!(b, b'!' | b'<' | b'>' | b'='),
        Pattern::Logical => matches!(b, b'&' | b'!' | b'|'),
        Pattern::BitOperator => matches!(b, b'&' | b'^' | b'|' | b'~'),
        Pattern::Assign => b == b'=',
        Pattern::Ternary | Pattern::ConditionalTernaryBegin => b == b'?',
        Pattern::MacK => b == b'k',
        Pattern::MacG => b == b'g',
        Pattern::MacS => b == b's',
        Pattern::PredefinedProbably => b == b'_',
        Pattern::Semi => b == b';',
        Pattern::Comma | Pattern::DefineParameterComma => b == b',',
        Pattern::BracketBegin => is_ident(b) || b == b'[' || b >= 0x80,
        Pattern::BracketEmpty | Pattern::AsmLabel => b == b'[',
        Pattern::Vararg | Pattern::DefineParameterEllipsis => b == b'.',
        Pattern::BlockBegin
        | Pattern::BlockInnerBegin
        | Pattern::DefineBlockBegin
        | Pattern::DefineBlockInnerBegin => b == b'{',
        Pattern::ParensBegin
        | Pattern::ParensBlockBegin
        | Pattern::FunctionParensBegin
        | Pattern::CallParensBegin
        | Pattern::DefineLeftParen
        | Pattern::ConditionalParensBegin
        | Pattern::DefineParensBegin
        | Pattern::AsmInnerBegin => b == b'(',
        Pattern::DefineRightParen => b == b')',
        Pattern::RangeColon | Pattern::AsmColon => b == b':',
        Pattern::FunctionParametersBegin
        | Pattern::CallBegin
        | Pattern::CFunctionCall
        | Pattern::DefineFunctionBegin
        | Pattern::DefineCallBegin => call,
        Pattern::MethodAccess | Pattern::MemberAccess | Pattern::PlainAccess => {
            is_ident(b) || is_ws(b) || matches!(b, b'.' | b'-')
        }
        Pattern::InitializationBegin => is_ws(b),
        Pattern::Probably | Pattern::DefineParameterName => is_ws(b) || is_ident(b) || b >= 0x80,
        Pattern::DefineBegin => is_ws(b) || matches!(b, b'/' | b'#'),
        Pattern::DiagnosticBegin
        | Pattern::IncludeBegin
        | Pattern::PragmaMark
        | Pattern::LineDirectiveBegin
        | Pattern::UndefBegin
        | Pattern::PragmaDirectiveBegin
        | Pattern::ConditionalIfBegin
        | Pattern::ConditionalIfBlockBegin
        | Pattern::EnabledIfBegin
        | Pattern::EnabledIfBlockBegin
        | Pattern::DisabledIfBegin
        | Pattern::DisabledIfBlockBegin
        | Pattern::Stray
        | Pattern::ConditionalElifBegin
        | Pattern::LiveElifBegin
        | Pattern::LiveElifBlockBegin
        | Pattern::LiveElseBegin
        | Pattern::LiveElseBlockBegin
        | Pattern::DisabledElifBegin
        | Pattern::DisabledElifOtherBegin
        | Pattern::DisabledElifOtherBlockBegin
        | Pattern::ElseBranchBegin
        | Pattern::ElseBranchBlockBegin
        | Pattern::ElifBranchBegin
        | Pattern::ElifBranchBlockBegin
        | Pattern::ElifElseBegin
        | Pattern::ElifElseBlockBegin
        | Pattern::ElifElifBegin
        | Pattern::NestBegin => is_ws(b) || b == b'#',
        Pattern::EnabledBodyBegin
        | Pattern::EnabledBodyBlockBegin
        | Pattern::DisabledBodyBegin
        | Pattern::DisabledBodyBlockBegin
        | Pattern::DisabledElifBodyBegin
        | Pattern::ElifTailBegin
        | Pattern::ElifTailBlockBegin => b == b'\n',
        Pattern::UndefName | Pattern::PragmaName | Pattern::ConditionalNamed => {
            is_ident(b) || b == b'$' || b >= 0x80
        }
        Pattern::ConditionalDefinedKeyword | Pattern::ConditionalDefinedInvalid => b == b'd',
        Pattern::IncludeAngleBegin => b == b'<',
        Pattern::DiagnosticTextBegin => b != b'"' && b != b'\'',
        Pattern::SwitchBegin => is_ws(b) || matches!(b, b'/' | b's'),
        Pattern::CaseBegin | Pattern::DefaultBegin => is_ws(b) || matches!(b, b'/' | b'c' | b'd'),
        Pattern::SwitchParensBegin | Pattern::AsmParensBegin => {
            is_ws(b) || matches!(b, b'/' | b'(')
        }
        Pattern::AsmStringBegin => matches!(b, b'R' | b'"'),
        Pattern::ParameterDirections => matches!(b, b'i' | b'o'),
        Pattern::HeadContinuationBegin
        | Pattern::HeadPlainBegin
        | Pattern::SwitchHeadBegin
        | Pattern::SwitchBodyBegin
        | Pattern::SwitchTailBegin
        | Pattern::AsmLineEnd
        | Pattern::End => true,
        Pattern::HexFloat | Pattern::Binary | Pattern::Octal | Pattern::HexInt => b == b'0',
        Pattern::DecFloat => b == b'.' || b.is_ascii_digit(),
        Pattern::DecInt => b.is_ascii_digit(),
        Pattern::InvalidNumber => {
            b.is_ascii_alphanumeric() || matches!(b, b'\'' | b'.' | b'_' | b'-' | b'+')
        }
    }
}

/// Whether `p` can match only at the start of the line, where `^` does.
fn start_only(p: Pattern) -> bool {
    matches!(
        p,
        Pattern::DocLine
            | Pattern::BannerBlock
            | Pattern::BannerLine
            | Pattern::AsmLineEnd
            | Pattern::DiagnosticBegin
            | Pattern::IncludeBegin
            | Pattern::PragmaMark
            | Pattern::LineDirectiveBegin
            | Pattern::UndefBegin
            | Pattern::PragmaDirectiveBegin
            | Pattern::ConditionalIfBegin
            | Pattern::ConditionalIfBlockBegin
            | Pattern::EnabledIfBegin
            | Pattern::EnabledIfBlockBegin
            | Pattern::DisabledIfBegin
            | Pattern::DisabledIfBlockBegin
            | Pattern::Stray
            | Pattern::ConditionalElifBegin
            | Pattern::LiveElifBegin
            | Pattern::LiveElifBlockBegin
            | Pattern::LiveElseBegin
            | Pattern::LiveElseBlockBegin
            | Pattern::DisabledElifBegin
            | Pattern::DisabledElifOtherBegin
            | Pattern::DisabledElifOtherBlockBegin
            | Pattern::ElseBranchBegin
            | Pattern::ElseBranchBlockBegin
            | Pattern::ElifBranchBegin
            | Pattern::ElifBranchBlockBegin
            | Pattern::ElifElseBegin
            | Pattern::ElifElseBlockBegin
            | Pattern::ElifElifBegin
            | Pattern::NestBegin
    )
}

/// Whether `p` can match only where no word character comes before it.
/// Each of these patterns first looks at the character before.
fn word_start(p: Pattern) -> bool {
    matches!(
        p,
        Pattern::KeywordControl
            | Pattern::Primitive
            | Pattern::BuiltIn
            | Pattern::EnumStructUnion
            | Pattern::AsmBegin
            | Pattern::Modifier
            | Pattern::MacK
            | Pattern::MacG
            | Pattern::MacS
            | Pattern::ConstLang
            | Pattern::ConditionalConstant
            | Pattern::SysTypes
            | Pattern::Pthread
            | Pattern::Stdint
            | Pattern::MacConst
            | Pattern::MacType
            | Pattern::PosixReserved
            | Pattern::Predefined
            | Pattern::PredefinedProbably
            | Pattern::Number
            | Pattern::FunctionDefinitionBegin
            | Pattern::ConditionalDefinedKeyword
            | Pattern::ConditionalDefinedInvalid
            | Pattern::Sizeof
    )
}

/// Whether `p` reads only white space and comments from its position.
/// Inside a run of white space, such a pattern fails wherever it failed at
/// the first position of the run that the search tried.
fn run_start_only(p: Pattern) -> bool {
    matches!(
        p,
        Pattern::DocBlockBegin
            | Pattern::BlockComment
            | Pattern::LineComment
            | Pattern::LineLeading
            | Pattern::DefineBegin
            | Pattern::InitializationBegin
            | Pattern::SwitchBegin
            | Pattern::SwitchParensBegin
            | Pattern::AsmParensBegin
            | Pattern::CaseBegin
            | Pattern::DefaultBegin
    )
}

/// Whether a pattern of [`run_start_only`] may match in a run of white space
/// that `b` follows.
///
/// `b` must start what the pattern reads after the run:
/// - `/`, a comment;
/// - `#`, a `#define`;
/// - `(`, the parentheses of a `switch` or an `asm`;
/// - `s`, `c` and `d`, the words `switch`, `case` and `default`;
/// - `a`, `b`, `c`, `n`, `o`, `t` and `x`, the operator words of an
///   initialization. They are `and`, `bitor`, `compl`, `not`, `or`, `typeid`,
///   `xor`, `alignof` and the rest.
///
/// A pattern added to [`run_start_only`] adds its bytes here.
pub(in crate::c) fn blank_run_live(b: u8) -> bool {
    matches!(
        b,
        b'/' | b'#' | b'(' | b'a' | b'b' | b'c' | b'd' | b'n' | b'o' | b's' | b't' | b'x'
    )
}

/// Whether `p` reads only the chain that follows the word it starts in.
/// Take a word that starts with a letter, where the search tried such a
/// pattern at the word's start.
/// Inside that word, the pattern fails wherever it failed at the start.
fn word_tail_only(p: Pattern) -> bool {
    matches!(
        p,
        Pattern::MethodAccess
            | Pattern::MemberAccess
            | Pattern::PlainAccess
            | Pattern::BracketBegin
    )
}

/// Whether `p` starts only at a name that a `(` follows.
/// The one exception is a list of words it excludes.
/// Those words may match inside a word.
fn call_only(p: Pattern) -> bool {
    matches!(
        p,
        Pattern::FunctionParametersBegin
            | Pattern::CallBegin
            | Pattern::CFunctionCall
            | Pattern::DefineFunctionBegin
            | Pattern::DefineCallBegin
    )
}

/// Whether `p` starts only at a name and then an operator that names an
/// object: after one of `])`, or at a letter.
fn object_only(p: Pattern) -> bool {
    matches!(
        p,
        Pattern::MethodAccess | Pattern::MemberAccess | Pattern::PlainAccess
    )
}

/// The places a position can be, as bits. Each excludes the patterns that
/// cannot match there.
pub(in crate::c) mod place {
    /// The start of the line.
    pub(in crate::c) const START: usize = 1;
    /// After a word character.
    pub(in crate::c) const AFTER_WORD: usize = 2;
    /// Inside a run of white space that the search has tried.
    pub(in crate::c) const BLANK_DEAD: usize = 4;
    /// Inside an ASCII word that the search has tried at its start.
    pub(in crate::c) const IN_WORD: usize = 8;
    /// Like `IN_WORD`, and no `(` follows the word.
    pub(in crate::c) const NO_CALL: usize = 16;
    /// Neither a letter nor after `]` or `)`.
    pub(in crate::c) const NO_OBJECT: usize = 32;
    /// How many sets of these bits there are.
    pub(in crate::c) const COUNT: usize = 64;
}

/// Whether the pattern `p` can match at a position whose `place` flags are
/// `flags`.
pub(super) fn allowed(flags: usize, p: Pattern) -> bool {
    if flags & place::START == 0 && start_only(p) {
        return false;
    }
    if flags & place::AFTER_WORD != 0 && word_start(p) {
        return false;
    }
    if flags & place::BLANK_DEAD != 0 && run_start_only(p) {
        return false;
    }
    if flags & place::IN_WORD != 0 && word_tail_only(p) {
        return false;
    }
    if flags & place::NO_CALL != 0 && call_only(p) {
        return false;
    }
    flags & place::NO_OBJECT == 0 || !object_only(p)
}
