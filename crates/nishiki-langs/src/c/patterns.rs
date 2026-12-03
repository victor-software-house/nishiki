//! The patterns of the grammar, by name: what each one does when it matches,
//! and what decides where it matches.

use super::access::List;
use super::engine::{C, Lexer};
use super::lists::Pattern;
use super::preproc::{Look, Meta};
use super::scope::S;
use super::state::Rule;
use super::{comments, wordset};
use crate::rules::Act;
use crate::scope::scopes;

impl Pattern {
    /// What the pattern does when it matches: the scopes it names its text
    /// with, the rule it opens, or the end of the innermost rule.
    /// The matchers record only where a match lies and the scopes of its
    /// parts.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per pattern: the table of what each pattern does"
    )]
    pub(super) fn act(self) -> Act<C> {
        match self {
            Self::End => Act::End,
            Self::DocLine => Act::Begin(Rule::DocLine),
            Self::DocBlockBegin => Act::Begin(Rule::DocBlock),
            Self::BlockComment => Act::Begin(Rule::BlockComment),
            Self::LineLeading => Act::Begin(Rule::LineLeading),
            Self::LineSlash => Act::Begin(Rule::LineSlash),
            Self::LineComment => Act::Begin(Rule::LineComment),
            Self::DoubleQuote => Act::Begin(Rule::DoubleQuote),
            Self::SingleQuote => Act::Begin(Rule::SingleQuote),
            Self::Ternary => Act::Begin(Rule::Ternary),
            Self::AsmBegin => Act::Begin(Rule::Asm),
            Self::BracketBegin => Act::Begin(Rule::Bracket),
            Self::BlockBegin => Act::Begin(Rule::Block),
            Self::BlockInnerBegin => Act::Begin(Rule::BlockInner),
            Self::ParensBegin => Act::Begin(Rule::Parens),
            Self::ParensBlockBegin => Act::Begin(Rule::ParensBlock),
            Self::FunctionDefinitionBegin => Act::Begin(Rule::FunctionDefinition),
            Self::FunctionParametersBegin => Act::Begin(Rule::FunctionParameters),
            Self::FunctionParensBegin => Act::Begin(Rule::FunctionParens),
            Self::CallBegin => Act::Begin(Rule::CallArguments),
            Self::CallParensBegin => Act::Begin(Rule::CallParens),
            Self::CFunctionCall => Act::Begin(Rule::FunctionCall),
            Self::MethodAccess => Act::Begin(Rule::Method),
            Self::InitializationBegin => Act::Begin(Rule::Initialization),
            Self::DefineBegin => Act::Begin(Rule::Define),
            Self::DiagnosticBegin => Act::Begin(Rule::Diagnostic),
            Self::IncludeBegin => Act::Begin(Rule::Include),
            Self::LineDirectiveBegin => Act::Begin(Rule::LineDirective),
            Self::UndefBegin => Act::Begin(Rule::Undef),
            Self::PragmaDirectiveBegin => Act::Begin(Rule::PragmaDirective),
            Self::DefineBlockBegin => Act::Begin(Rule::DefineBlock),
            Self::DefineBlockInnerBegin => Act::Begin(Rule::DefineBlockInner),
            Self::DefineFunctionBegin => Act::Begin(Rule::DefineFunction),
            Self::DefineCallBegin => Act::Begin(Rule::DefineCall),
            Self::DefineParensBegin => Act::Begin(Rule::DefineParens),
            Self::DefineDoubleQuoteBegin => Act::Begin(Rule::DefineDoubleQuote),
            Self::DefineSingleQuoteBegin => Act::Begin(Rule::DefineSingleQuote),
            Self::DiagnosticDoubleQuoteBegin => Act::Begin(Rule::DiagnosticDoubleQuote),
            Self::DiagnosticSingleQuoteBegin => Act::Begin(Rule::DiagnosticSingleQuote),
            Self::DiagnosticTextBegin => Act::Begin(Rule::DiagnosticText),
            Self::IncludeDoubleQuoteBegin => Act::Begin(Rule::IncludeDoubleQuote),
            Self::IncludeAngleBegin => Act::Begin(Rule::IncludeAngle),
            Self::ConditionalIfBegin => Act::Begin(Rule::ConditionalIf),
            Self::ConditionalIfBlockBegin => Act::Begin(Rule::ConditionalIfBlock),
            Self::EnabledIfBegin => Act::Begin(Rule::EnabledIf),
            Self::EnabledIfBlockBegin => Act::Begin(Rule::EnabledIfBlock),
            Self::DisabledIfBegin => Act::Begin(Rule::DisabledIf),
            Self::DisabledIfBlockBegin => Act::Begin(Rule::DisabledIfBlock),
            Self::HeadContinuationBegin => Act::Begin(Rule::HeadContinuation),
            Self::HeadPlainBegin => Act::Begin(Rule::HeadPlain),
            Self::ConditionalElifBegin => Act::Begin(Rule::ConditionalElif),
            Self::LiveElifBegin => Act::Begin(Rule::LiveElif),
            Self::LiveElifBlockBegin => Act::Begin(Rule::LiveElifBlock),
            Self::LiveElseBegin => Act::Begin(Rule::LiveElse),
            Self::LiveElseBlockBegin => Act::Begin(Rule::LiveElseBlock),
            Self::DisabledElifBegin => Act::Begin(Rule::DisabledElif),
            Self::DisabledElifOtherBegin => Act::Begin(Rule::DisabledElifOther),
            Self::DisabledElifOtherBlockBegin => Act::Begin(Rule::DisabledElifOtherBlock),
            Self::ElseBranchBegin => Act::Begin(Rule::ElseBranch),
            Self::ElseBranchBlockBegin => Act::Begin(Rule::ElseBranchBlock),
            Self::ElifBranchBegin => Act::Begin(Rule::ElifBranch),
            Self::ElifBranchBlockBegin => Act::Begin(Rule::ElifBranchBlock),
            Self::EnabledBodyBegin => Act::Begin(Rule::EnabledBody),
            Self::EnabledBodyBlockBegin => Act::Begin(Rule::EnabledBodyBlock),
            Self::DisabledBodyBegin => Act::Begin(Rule::DisabledBody),
            Self::DisabledBodyBlockBegin => Act::Begin(Rule::DisabledBodyBlock),
            Self::DisabledElifBodyBegin => Act::Begin(Rule::DisabledElifBody),
            Self::ElifTailBegin => Act::Begin(Rule::ElifTail),
            Self::ElifTailBlockBegin => Act::Begin(Rule::ElifTailBlock),
            Self::ElifElseBegin => Act::Begin(Rule::ElifElse),
            Self::ElifElseBlockBegin => Act::Begin(Rule::ElifElseBlock),
            Self::ElifElifBegin => Act::Begin(Rule::ElifElif),
            Self::NestBegin => Act::Begin(Rule::Nest),
            Self::ConditionalTernaryBegin => Act::Begin(Rule::ConditionalTernary),
            Self::ConditionalParensBegin => Act::Begin(Rule::ConditionalParens),
            Self::SwitchBegin => Act::Begin(Rule::Switch),
            Self::SwitchHeadBegin => Act::Begin(Rule::SwitchHead),
            Self::SwitchBodyBegin => Act::Begin(Rule::SwitchBody),
            Self::SwitchTailBegin => Act::Begin(Rule::SwitchTail),
            Self::SwitchParensBegin => Act::Begin(Rule::SwitchParens),
            Self::CaseBegin => Act::Begin(Rule::Case),
            Self::DefaultBegin => Act::Begin(Rule::Default),
            Self::AsmParensBegin => Act::Begin(Rule::AsmParens),
            Self::AsmStringBegin => Act::Begin(Rule::AsmString),
            Self::AsmInnerBegin => Act::Begin(Rule::AsmInner),
            Self::DocBlockOne => Act::Match(scopes![S::CommentBlockDoc]),
            Self::BannerBlock => Act::Match(scopes![S::CommentBlockBanner]),
            Self::BannerLine => Act::Match(scopes![S::CommentLineBanner]),
            Self::DoxygenBare
            | Self::DoxygenWordA
            | Self::DoxygenWordB
            | Self::DoxygenWordC
            | Self::DoxygenWordD => Act::Match(scopes![S::StorageDoxygen]),
            Self::Gtkdoc => Act::Match(scopes![S::StorageGtkdoc]),
            Self::InlineEnd => Act::Match(scopes![S::CommentBlock, S::PunctCommentEnd]),
            Self::InlineStar => Act::Match(scopes![S::CommentBlock]),
            Self::EscChar | Self::EscBackslash => Act::Match(scopes![S::EscapeChar]),
            Self::EscInvalid => Act::Match(scopes![S::InvalidEscape]),
            Self::Placeholder => Act::Match(scopes![S::Placeholder]),
            Self::NumberSeparator => Act::Match(scopes![S::PunctSeparatorNumeric]),
            Self::Sizeof => Act::Match(scopes![S::OpSizeof]),
            Self::Decrement => Act::Match(scopes![S::OpDecrement]),
            Self::Increment => Act::Match(scopes![S::OpIncrement]),
            Self::CompoundAssign => Act::Match(scopes![S::OpAssignCompound]),
            Self::BitwiseAssign => Act::Match(scopes![S::OpAssignBitwise]),
            Self::Shift => Act::Match(scopes![S::OpShift]),
            Self::Compare => Act::Match(scopes![S::OpCompare]),
            Self::Logical => Act::Match(scopes![S::OpLogical]),
            Self::BitOperator | Self::Arith => Act::Match(scopes![S::Operator]),
            Self::Assign => Act::Match(scopes![S::OpAssign]),
            Self::KeywordControl => Act::Match(scopes![S::KeywordControl]),
            Self::Primitive => Act::Match(scopes![S::StoragePrimitive]),
            Self::BuiltIn => Act::Match(scopes![S::StorageBuiltin]),
            Self::Typedef => Act::Match(scopes![S::KeywordTypedef]),
            Self::Modifier => Act::Match(scopes![S::StorageModifier]),
            Self::MacK => Act::Match(scopes![S::ConstantMacClassic]),
            Self::MacG => Act::Match(scopes![S::VariableMacGlobal]),
            Self::MacS => Act::Match(scopes![S::VariableMacStatic]),
            Self::ConstLang | Self::ConditionalConstant => Act::Match(scopes![S::ConstantLanguage]),
            Self::SysTypes => Act::Match(scopes![S::SupportSysTypes]),
            Self::Pthread => Act::Match(scopes![S::SupportPthread]),
            Self::Stdint => Act::Match(scopes![S::SupportStdint]),
            Self::MacConst => Act::Match(scopes![S::SupportMacConstant]),
            Self::MacType => Act::Match(scopes![S::SupportMacType]),
            Self::PosixReserved => Act::Match(scopes![S::SupportPosix]),
            Self::Semi => Act::Match(scopes![S::PunctTerminator]),
            Self::Comma => Act::Match(scopes![S::PunctDelimiter]),
            Self::BracketEmpty => Act::Match(scopes![S::StorageArray]),
            Self::Vararg => Act::Match(scopes![S::PunctVararg]),
            Self::RangeColon => Act::Match(scopes![S::PunctRangeBased]),
            Self::DefineParameterComma => Act::Match(scopes![S::PunctParameters]),
            Self::DefineParameterEllipsis => Act::Match(scopes![S::Ellipses, S::PunctVarargParam]),
            Self::PragmaMark => Act::Match(scopes![S::MetaSection]),
            Self::DefineLeftParen => Act::Match(scopes![S::PunctParensBegin]),
            Self::DefineRightParen => Act::Match(scopes![S::PunctParensEnd]),
            Self::UndefName | Self::ConditionalNamed => Act::Match(scopes![S::EntityFunctionPre]),
            Self::PragmaName => Act::Match(scopes![S::EntityAttrPragma]),
            Self::ConditionalDefinedKeyword => Act::Match(scopes![S::DirectiveConditional]),
            Self::ConditionalDefinedInvalid => Act::Match(scopes![S::InvalidMacroName]),
            Self::AsmColon => Act::Match(scopes![S::PunctColonAsm]),
            Self::InvalidNumber => Act::Match(scopes![S::InvalidNumeric]),
            Self::DoxygenItalic
            | Self::DoxygenBold
            | Self::DoxygenRaw
            | Self::DoxygenParameter
            | Self::InlineComment
            | Self::PlaceholderBad
            | Self::LineContinuation
            | Self::Number
            | Self::EnumStructUnion
            | Self::Predefined
            | Self::PredefinedProbably
            | Self::Probably
            | Self::MemberAccess
            | Self::PlainAccess
            | Self::DefineParameterName
            | Self::Stray
            | Self::AsmLineEnd
            | Self::AsmLabel
            | Self::ParameterDirections
            | Self::HexFloat
            | Self::DecFloat
            | Self::Binary
            | Self::Octal
            | Self::HexInt
            | Self::DecInt => Act::Match(S::NO_SCOPES),
        }
    }
}

impl Lexer<'_> {
    /// Whether `pattern` matches at `p`.
    /// The match's start and end are in `x`, and its parts are in the spans.
    ///
    /// It is `#[inline]` because `find`, in another module, calls it for every
    /// candidate pattern.
    /// At the default sixteen codegen units, the two land in different units.
    /// A generic method that is not `#[inline]` cannot be inlined across them
    /// (`bench/AGENTS.md` rule 13).
    #[inline]
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per pattern: the table of what each pattern matches"
    )]
    pub(super) fn match_pattern(&mut self, pattern: Pattern, p: usize) -> bool {
        match pattern {
            Pattern::DocLine => self.doc_line(p),
            Pattern::DocBlockOne => self.doc_block_one(p),
            Pattern::DocBlockBegin => self.doc_block_begin(p),
            Pattern::BannerBlock => self.banner_block(p),
            Pattern::BlockComment => self.block_comment(p),
            Pattern::BannerLine => self.banner_line(p),
            Pattern::LineLeading => self.line_leading(p),
            Pattern::LineSlash => self.line_slash(p),
            Pattern::LineComment => self.line_comment(p),
            Pattern::DoxygenBare => self.doxygen_plain(p, comments::DOXYGEN_BARE),
            Pattern::DoxygenItalic => {
                self.doxygen_argument(p, &["a", "em", "e"], scopes![S::MarkupItalic])
            }
            Pattern::DoxygenBold => self.doxygen_argument(p, &["b"], scopes![S::MarkupBold]),
            Pattern::DoxygenRaw => self.doxygen_argument(p, &["c", "p"], scopes![S::MarkupRaw]),
            Pattern::DoxygenWordA => self.doxygen_plain(p, comments::DOXYGEN_A),
            Pattern::DoxygenWordB => self.doxygen_plain(p, comments::DOXYGEN_B),
            Pattern::DoxygenParameter => self.doxygen_parameter(p),
            Pattern::DoxygenWordC => self.doxygen_plain(p, comments::DOXYGEN_C),
            Pattern::DoxygenWordD => self.doxygen_plain(p, comments::DOXYGEN_D),
            Pattern::Gtkdoc => self.gtkdoc(p),
            Pattern::InlineComment => self.inline_comment(p),
            Pattern::InlineEnd => self.inline_end(p),
            Pattern::InlineStar => self.byte_rule(p, b'*'),
            Pattern::DoubleQuote
            | Pattern::DefineDoubleQuoteBegin
            | Pattern::DiagnosticDoubleQuoteBegin
            | Pattern::IncludeDoubleQuoteBegin => self.quote(p, b'"'),
            Pattern::SingleQuote
            | Pattern::DefineSingleQuoteBegin
            | Pattern::DiagnosticSingleQuoteBegin => self.quote(p, b'\''),
            Pattern::EscChar => self.esc_char(p),
            Pattern::EscBackslash => self.esc_backslash(p),
            Pattern::EscInvalid => self.esc_invalid(p),
            Pattern::Placeholder => self.placeholder(p),
            Pattern::PlaceholderBad => self.placeholder_bad(p),
            Pattern::LineContinuation => self.line_cont(p),
            Pattern::Number => self.number_match(p),
            Pattern::NumberSeparator => self.digit_separator(p) && self.plain(p, p + 1),
            Pattern::Sizeof => self.sizeof(p),
            Pattern::Decrement => self.operator_decrement(p),
            Pattern::Increment => self.operator_increment(p),
            Pattern::CompoundAssign => self.operator_compound(p),
            Pattern::BitwiseAssign => self.operator_bitwise_assignment(p),
            Pattern::Shift => self.operator_shift(p),
            Pattern::Compare => self.operator_comparison(p),
            Pattern::Logical => self.operator_logical(p),
            Pattern::BitOperator => self.operator_bitwise(p),
            Pattern::Assign => self.operator_assignment(p),
            Pattern::Arith => self.operator_arithmetic(p),
            Pattern::Ternary | Pattern::ConditionalTernaryBegin => self.ternary_begin(p),
            Pattern::KeywordControl => self.word_rule(p, wordset::CONTROL),
            Pattern::Primitive => self.word_rule(p, wordset::PRIMITIVE),
            Pattern::BuiltIn => self.word_rule(p, wordset::BUILTIN),
            Pattern::EnumStructUnion => self.enum_struct_union(p),
            Pattern::AsmBegin => self.asm_begin(p),
            Pattern::Typedef => self.typedef(p),
            Pattern::Modifier => self.word_rule(p, wordset::MODIFIER),
            Pattern::MacK => self.mac_classic(p, b'k'),
            Pattern::MacG => self.mac_classic(p, b'g'),
            Pattern::MacS => self.mac_classic(p, b's'),
            Pattern::ConstLang | Pattern::ConditionalConstant => {
                self.word_rule(p, wordset::CONSTANT)
            }
            Pattern::SysTypes => self.word_rule(p, wordset::SYS_TYPES),
            Pattern::Pthread => self.word_rule(p, wordset::PTHREAD),
            Pattern::Stdint => self.word_rule(p, wordset::STDINT),
            Pattern::MacConst => self.word_rule(p, wordset::MAC_CONSTANT),
            Pattern::MacType => self.word_rule(p, wordset::MAC_TYPE),
            Pattern::PosixReserved => self.posix_reserved(p),
            Pattern::Predefined => self.predefined(p),
            Pattern::PredefinedProbably => self.predefined_probably(p),
            Pattern::Semi => self.byte_rule(p, b';'),
            Pattern::Comma | Pattern::DefineParameterComma => self.byte_rule(p, b','),
            Pattern::BracketBegin => self.bracket_begin(p),
            Pattern::BracketEmpty => self.bracket_empty(p),
            Pattern::Vararg => self.vararg(p),
            Pattern::BlockBegin
            | Pattern::BlockInnerBegin
            | Pattern::DefineBlockBegin
            | Pattern::DefineBlockInnerBegin => self.brace(p),
            Pattern::ParensBegin
            | Pattern::ParensBlockBegin
            | Pattern::FunctionParensBegin
            | Pattern::CallParensBegin
            | Pattern::DefineParensBegin
            | Pattern::ConditionalParensBegin => self.paren(p),
            Pattern::RangeColon => self.range_colon(p),
            Pattern::FunctionDefinitionBegin => self.function_definition(p),
            Pattern::FunctionParametersBegin => self.call_like(p, List::Parameters),
            Pattern::Probably => self.probably(p),
            Pattern::CallBegin | Pattern::DefineCallBegin => self.call_like(p, List::Arguments),
            Pattern::CFunctionCall => self.function_call(p),
            Pattern::MethodAccess => self.method_access(p),
            Pattern::MemberAccess => self.member_access(p),
            Pattern::PlainAccess => self.plain_access(p),
            Pattern::InitializationBegin => self.initialization_begin(p),
            Pattern::DefineBegin => self.define_begin(p),
            Pattern::DefineParameterName => self.define_parameter(p),
            Pattern::DefineParameterEllipsis => self.starts(p, b"...") && self.plain(p, p + 3),
            Pattern::DiagnosticBegin => self.named_directive(
                p,
                &["error", "warning"],
                "keyword.control.directive.diagnostic.",
            ),
            Pattern::IncludeBegin => self.named_directive(
                p,
                &["include_next", "include", "import"],
                "keyword.control.directive.",
            ),
            Pattern::PragmaMark => self.pragma_mark(p),
            Pattern::LineDirectiveBegin => {
                self.line_directive(p, "line", scopes![S::DirectiveLine])
            }
            Pattern::UndefBegin => self.line_directive(p, "undef", scopes![S::DirectiveUndef]),
            Pattern::PragmaDirectiveBegin => {
                self.line_directive(p, "pragma", scopes![S::DirectivePragma])
            }
            Pattern::DefineLeftParen => self.byte_rule(p, b'('),
            Pattern::DefineRightParen => self.byte_rule(p, b')'),
            Pattern::DefineFunctionBegin => self.define_function(p),
            Pattern::DiagnosticTextBegin => self.any_but_quote(p),
            Pattern::IncludeAngleBegin => self.angle_begin(p),
            Pattern::UndefName | Pattern::ConditionalNamed => self.macro_name(p, b'$'),
            Pattern::PragmaName => self.macro_name(p, b'-'),
            Pattern::ConditionalIfBegin | Pattern::ConditionalIfBlockBegin => {
                self.conditional_if(p)
            }
            Pattern::EnabledIfBegin | Pattern::EnabledIfBlockBegin => {
                self.conditional_if_look(p, Look::Enabled)
            }
            Pattern::DisabledIfBegin | Pattern::DisabledIfBlockBegin => {
                self.conditional_if_look(p, Look::Disabled)
            }
            Pattern::Stray => self.stray(p),
            Pattern::HeadContinuationBegin | Pattern::HeadPlainBegin => self.head_begin(p),
            Pattern::ConditionalElifBegin => {
                self.conditional_begin(p, &["elif"], Look::No, Meta::Omitted)
            }
            Pattern::LiveElifBegin | Pattern::LiveElifBlockBegin => {
                self.conditional_begin(p, &["elif"], Look::Enabled, Meta::Whole)
            }
            Pattern::DisabledElifBegin => {
                self.conditional_begin(p, &["elif"], Look::Disabled, Meta::Whole)
            }
            Pattern::DisabledElifOtherBegin
            | Pattern::DisabledElifOtherBlockBegin
            | Pattern::ElifBranchBegin
            | Pattern::ElifBranchBlockBegin
            | Pattern::ElifElifBegin => self.conditional_begin(p, &["elif"], Look::No, Meta::Whole),
            Pattern::LiveElseBegin
            | Pattern::LiveElseBlockBegin
            | Pattern::ElseBranchBegin
            | Pattern::ElseBranchBlockBegin
            | Pattern::ElifElseBegin
            | Pattern::ElifElseBlockBegin => {
                self.conditional_begin(p, &["else"], Look::No, Meta::Whole)
            }
            Pattern::EnabledBodyBegin
            | Pattern::EnabledBodyBlockBegin
            | Pattern::DisabledBodyBegin
            | Pattern::DisabledBodyBlockBegin
            | Pattern::DisabledElifBodyBegin
            | Pattern::ElifTailBegin
            | Pattern::ElifTailBlockBegin => self.newline_begin(p),
            Pattern::NestBegin => self.nest_begin(p),
            Pattern::ConditionalDefinedKeyword => self.conditional_defined(p),
            Pattern::ConditionalDefinedInvalid => self.conditional_defined_invalid(p),
            Pattern::SwitchBegin => self.switch_begin(p),
            Pattern::SwitchHeadBegin => self.switch_head(p),
            Pattern::SwitchBodyBegin => self.switch_body(p),
            Pattern::SwitchTailBegin => self.switch_tail(p),
            Pattern::SwitchParensBegin => self.switch_parens(p),
            Pattern::CaseBegin => self.label_begin(p, "case", scopes![S::KeywordCase]),
            Pattern::DefaultBegin => self.label_begin(p, "default", scopes![S::KeywordDefault]),
            Pattern::AsmLineEnd => self.asm_line_end(p),
            Pattern::AsmParensBegin => self.asm_parens(p),
            Pattern::AsmStringBegin => self.asm_string(p),
            Pattern::AsmInnerBegin => self.asm_inner(p),
            Pattern::AsmLabel => self.asm_label(p),
            Pattern::AsmColon => self.byte_rule(p, b':'),
            Pattern::ParameterDirections => self.parameter_direction(p),
            Pattern::End => self.try_end(self.top_rule(), p),
            Pattern::HexFloat => self.number_pattern(p, Self::hex_float),
            Pattern::DecFloat => self.number_pattern(p, Self::dec_float),
            Pattern::Binary => self.number_pattern(p, Self::binary),
            Pattern::Octal => self.number_pattern(p, Self::octal),
            Pattern::HexInt => self.number_pattern(p, Self::hex_int),
            Pattern::DecInt => self.number_pattern(p, Self::dec_int),
            Pattern::InvalidNumber => self.invalid_number(p),
        }
    }
}
