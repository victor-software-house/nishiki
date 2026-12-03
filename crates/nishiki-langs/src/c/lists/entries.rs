//! Grouped pattern entries and the per-rule dispatch lists for C contexts.

use super::super::state::Rule;
use super::Pattern;

/// One entry of a pattern list: a pattern, or a group of entries a rule
/// includes.
#[derive(Clone, Copy, Debug)]
pub(super) enum Entry {
    Pattern(Pattern),
    Group(&'static [Entry]),
}

const COMMENTS: &[Entry] = &[
    Entry::Pattern(Pattern::DocLine),
    Entry::Pattern(Pattern::DocBlockOne),
    Entry::Pattern(Pattern::DocBlockBegin),
    Entry::Pattern(Pattern::BannerBlock),
    Entry::Pattern(Pattern::BlockComment),
    Entry::Pattern(Pattern::BannerLine),
    Entry::Pattern(Pattern::LineLeading),
    Entry::Pattern(Pattern::LineComment),
];

const STORAGE_TYPES: &[Entry] = &[
    Entry::Pattern(Pattern::Primitive),
    Entry::Pattern(Pattern::BuiltIn),
    Entry::Pattern(Pattern::EnumStructUnion),
    Entry::Pattern(Pattern::AsmBegin),
];

const OPERATORS: &[Entry] = &[
    Entry::Pattern(Pattern::Sizeof),
    Entry::Pattern(Pattern::Decrement),
    Entry::Pattern(Pattern::Increment),
    Entry::Pattern(Pattern::CompoundAssign),
    Entry::Pattern(Pattern::BitwiseAssign),
    Entry::Pattern(Pattern::Shift),
    Entry::Pattern(Pattern::Compare),
    Entry::Pattern(Pattern::Logical),
    Entry::Pattern(Pattern::BitOperator),
    Entry::Pattern(Pattern::Assign),
    Entry::Pattern(Pattern::Arith),
    Entry::Pattern(Pattern::Ternary),
];

const STRINGS: &[Entry] = &[
    Entry::Pattern(Pattern::DoubleQuote),
    Entry::Pattern(Pattern::SingleQuote),
];

const DOXYGEN: &[Entry] = &[
    Entry::Pattern(Pattern::DoxygenBare),
    Entry::Pattern(Pattern::DoxygenItalic),
    Entry::Pattern(Pattern::DoxygenBold),
    Entry::Pattern(Pattern::DoxygenRaw),
    Entry::Pattern(Pattern::DoxygenWordA),
    Entry::Pattern(Pattern::DoxygenWordB),
    Entry::Pattern(Pattern::DoxygenParameter),
    Entry::Pattern(Pattern::DoxygenWordC),
    Entry::Pattern(Pattern::DoxygenWordD),
    Entry::Pattern(Pattern::Gtkdoc),
];

const INLINE: &[Entry] = &[Entry::Pattern(Pattern::InlineComment)];
const INLINE_CLOSE: &[Entry] = &[
    Entry::Pattern(Pattern::InlineEnd),
    Entry::Pattern(Pattern::InlineStar),
];
const ACCESS: &[Entry] = &[
    Entry::Pattern(Pattern::MemberAccess),
    Entry::Pattern(Pattern::PlainAccess),
];
const DEFINE_PARAMETERS: &[Entry] = &[
    Entry::Pattern(Pattern::DefineParameterName),
    Entry::Pattern(Pattern::DefineParameterComma),
    Entry::Pattern(Pattern::DefineParameterEllipsis),
];
const PARAMETER_DIRECTIONS: &[Entry] = &[Entry::Pattern(Pattern::ParameterDirections)];
const NUMBER_SEPARATOR: &[Entry] = &[Entry::Pattern(Pattern::NumberSeparator)];
/// The patterns a number-like run is lexed again with.
/// Each of the first six must take the whole run from its start.
/// The last marks what none takes.
const NUMBER: &[Entry] = &[
    Entry::Pattern(Pattern::HexFloat),
    Entry::Pattern(Pattern::DecFloat),
    Entry::Pattern(Pattern::Binary),
    Entry::Pattern(Pattern::Octal),
    Entry::Pattern(Pattern::HexInt),
    Entry::Pattern(Pattern::DecInt),
    Entry::Pattern(Pattern::InvalidNumber),
];

const DISABLED_ENTRIES: &[Entry] = &[
    Entry::Pattern(Pattern::NestBegin),
    Entry::Pattern(Pattern::PragmaMark),
];

/// The top-level patterns.
/// `$self` includes them.
const SELF: &[Entry] = &[
    Entry::Pattern(Pattern::EnabledIfBegin),
    Entry::Pattern(Pattern::DisabledIfBegin),
    Entry::Pattern(Pattern::ConditionalIfBegin),
    Entry::Pattern(Pattern::Stray),
    Entry::Pattern(Pattern::Predefined),
    Entry::Pattern(Pattern::PredefinedProbably),
    Entry::Group(COMMENTS),
    Entry::Pattern(Pattern::SwitchBegin),
    Entry::Pattern(Pattern::KeywordControl),
    Entry::Group(STORAGE_TYPES),
    Entry::Pattern(Pattern::Typedef),
    Entry::Pattern(Pattern::Modifier),
    Entry::Pattern(Pattern::MacK),
    Entry::Pattern(Pattern::MacG),
    Entry::Pattern(Pattern::MacS),
    Entry::Pattern(Pattern::ConstLang),
    Entry::Group(OPERATORS),
    Entry::Pattern(Pattern::Number),
    Entry::Group(STRINGS),
    Entry::Pattern(Pattern::DefineBegin),
    Entry::Pattern(Pattern::DiagnosticBegin),
    Entry::Pattern(Pattern::IncludeBegin),
    Entry::Pattern(Pattern::PragmaMark),
    Entry::Pattern(Pattern::LineDirectiveBegin),
    Entry::Pattern(Pattern::UndefBegin),
    Entry::Pattern(Pattern::PragmaDirectiveBegin),
    Entry::Pattern(Pattern::SysTypes),
    Entry::Pattern(Pattern::Pthread),
    Entry::Pattern(Pattern::Stdint),
    Entry::Pattern(Pattern::MacConst),
    Entry::Pattern(Pattern::MacType),
    Entry::Pattern(Pattern::PosixReserved),
    Entry::Pattern(Pattern::BlockBegin),
    Entry::Pattern(Pattern::ParensBegin),
    Entry::Pattern(Pattern::FunctionDefinitionBegin),
    Entry::Pattern(Pattern::LineContinuation),
    Entry::Pattern(Pattern::BracketBegin),
    Entry::Pattern(Pattern::BracketEmpty),
    Entry::Pattern(Pattern::Semi),
    Entry::Pattern(Pattern::Comma),
];

const BLOCK_INNARDS: &[Entry] = &[
    Entry::Pattern(Pattern::EnabledIfBlockBegin),
    Entry::Pattern(Pattern::DisabledIfBlockBegin),
    Entry::Pattern(Pattern::ConditionalIfBlockBegin),
    Entry::Pattern(Pattern::Stray),
    Entry::Pattern(Pattern::MethodAccess),
    Entry::Pattern(Pattern::MemberAccess),
    Entry::Pattern(Pattern::CFunctionCall),
    Entry::Pattern(Pattern::InitializationBegin),
    Entry::Pattern(Pattern::BlockInnerBegin),
    Entry::Pattern(Pattern::ParensBlockBegin),
    Entry::Group(SELF),
];

const FUNCTION_INNARDS: &[Entry] = &[
    Entry::Group(COMMENTS),
    Entry::Group(STORAGE_TYPES),
    Entry::Group(OPERATORS),
    Entry::Pattern(Pattern::Vararg),
    Entry::Pattern(Pattern::FunctionParametersBegin),
    Entry::Pattern(Pattern::FunctionParensBegin),
    Entry::Group(SELF),
];

const CALL_INNARDS: &[Entry] = &[
    Entry::Group(COMMENTS),
    Entry::Group(STORAGE_TYPES),
    Entry::Pattern(Pattern::MethodAccess),
    Entry::Pattern(Pattern::MemberAccess),
    Entry::Group(OPERATORS),
    Entry::Pattern(Pattern::CallBegin),
    Entry::Pattern(Pattern::CallParensBegin),
    Entry::Group(BLOCK_INNARDS),
];

const CONDITIONAL_LINE: &[Entry] = &[
    Entry::Pattern(Pattern::ConditionalDefinedKeyword),
    Entry::Pattern(Pattern::ConditionalDefinedInvalid),
    Entry::Group(COMMENTS),
    Entry::Group(STRINGS),
    Entry::Pattern(Pattern::Number),
    Entry::Pattern(Pattern::ConditionalTernaryBegin),
    Entry::Group(OPERATORS),
    Entry::Pattern(Pattern::ConditionalConstant),
    Entry::Pattern(Pattern::ConditionalNamed),
    Entry::Pattern(Pattern::LineContinuation),
    Entry::Pattern(Pattern::ConditionalParensBegin),
];

const DEFINE_CONTENTS: &[Entry] = &[
    Entry::Pattern(Pattern::Vararg),
    Entry::Pattern(Pattern::DefineBlockBegin),
    Entry::Pattern(Pattern::DefineLeftParen),
    Entry::Pattern(Pattern::DefineRightParen),
    Entry::Pattern(Pattern::DefineFunctionBegin),
    Entry::Pattern(Pattern::DefineDoubleQuoteBegin),
    Entry::Pattern(Pattern::DefineSingleQuoteBegin),
    Entry::Pattern(Pattern::MethodAccess),
    Entry::Pattern(Pattern::MemberAccess),
    Entry::Group(SELF),
];

const DEFINE_BLOCKS: &[Entry] = &[
    Entry::Pattern(Pattern::DefineBlockInnerBegin),
    Entry::Group(DEFINE_CONTENTS),
];

const DEFINE_FUNCTIONS: &[Entry] = &[
    Entry::Group(COMMENTS),
    Entry::Group(STORAGE_TYPES),
    Entry::Pattern(Pattern::Vararg),
    Entry::Pattern(Pattern::MethodAccess),
    Entry::Pattern(Pattern::MemberAccess),
    Entry::Group(OPERATORS),
    Entry::Pattern(Pattern::DefineCallBegin),
    Entry::Pattern(Pattern::DefineParensBegin),
    Entry::Group(DEFINE_CONTENTS),
];

impl Rule {
    /// The patterns the context tries, in order.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per context: the table of pattern lists"
    )]
    pub(super) fn entries(self) -> &'static [&'static [Entry]] {
        match self {
            Rule::Top | Rule::Parens | Rule::LiveElse | Rule::EnabledBody | Rule::SwitchTail => {
                &[SELF]
            }
            Rule::Block | Rule::BlockInner | Rule::LiveElseBlock | Rule::EnabledBodyBlock => {
                &[BLOCK_INNARDS]
            }
            Rule::ParensBlock => &[BLOCK_INNARDS, &[Entry::Pattern(Pattern::RangeColon)]],
            Rule::FunctionDefinition | Rule::FunctionParens => &[FUNCTION_INNARDS],
            Rule::FunctionParameters => &[&[Entry::Pattern(Pattern::Probably)], FUNCTION_INNARDS],
            Rule::FunctionCall
            | Rule::CallArguments
            | Rule::CallParens
            | Rule::Method
            | Rule::Initialization
            | Rule::Bracket => &[CALL_INNARDS],
            Rule::Ternary | Rule::AsmInner => &[CALL_INNARDS, SELF],
            Rule::DocLine => &[&[Entry::Pattern(Pattern::LineContinuation)], DOXYGEN],
            Rule::DocBlock | Rule::Doxygen => &[DOXYGEN],
            Rule::BlockComment | Rule::IncludeDoubleQuote | Rule::IncludeAngle => &[],
            Rule::LineLeading => &[&[Entry::Pattern(Pattern::LineSlash)]],
            Rule::LineSlash
            | Rule::LineComment
            | Rule::DiagnosticDoubleQuote
            | Rule::DiagnosticSingleQuote => &[&[Entry::Pattern(Pattern::LineContinuation)]],
            Rule::DoubleQuote | Rule::DefineDoubleQuote => &[&[
                Entry::Pattern(Pattern::EscChar),
                Entry::Pattern(Pattern::EscInvalid),
                Entry::Pattern(Pattern::Placeholder),
                Entry::Pattern(Pattern::PlaceholderBad),
                Entry::Pattern(Pattern::LineContinuation),
            ]],
            Rule::SingleQuote | Rule::DefineSingleQuote => &[&[
                Entry::Pattern(Pattern::EscChar),
                Entry::Pattern(Pattern::EscInvalid),
                Entry::Pattern(Pattern::LineContinuation),
            ]],
            Rule::Define => &[DEFINE_CONTENTS],
            Rule::DefineBlock => &[DEFINE_BLOCKS],
            Rule::DefineBlockInner => &[DEFINE_BLOCKS, DEFINE_CONTENTS],
            Rule::DefineFunction | Rule::DefineCall | Rule::DefineParens => &[DEFINE_FUNCTIONS],
            Rule::Diagnostic => &[&[
                Entry::Pattern(Pattern::DiagnosticDoubleQuoteBegin),
                Entry::Pattern(Pattern::DiagnosticSingleQuoteBegin),
                Entry::Pattern(Pattern::DiagnosticTextBegin),
            ]],
            Rule::DiagnosticText => &[&[Entry::Pattern(Pattern::LineContinuation)], COMMENTS],
            Rule::Include => &[&[
                Entry::Pattern(Pattern::LineContinuation),
                Entry::Pattern(Pattern::IncludeDoubleQuoteBegin),
                Entry::Pattern(Pattern::IncludeAngleBegin),
            ]],
            Rule::LineDirective => &[
                STRINGS,
                &[
                    Entry::Pattern(Pattern::Number),
                    Entry::Pattern(Pattern::LineContinuation),
                ],
            ],
            Rule::Undef => &[&[
                Entry::Pattern(Pattern::UndefName),
                Entry::Pattern(Pattern::LineContinuation),
            ]],
            Rule::PragmaDirective => &[
                STRINGS,
                &[
                    Entry::Pattern(Pattern::PragmaName),
                    Entry::Pattern(Pattern::Number),
                    Entry::Pattern(Pattern::LineContinuation),
                ],
            ],
            Rule::ConditionalIf => &[
                &[
                    Entry::Pattern(Pattern::HeadContinuationBegin),
                    Entry::Pattern(Pattern::LiveElifBegin),
                    Entry::Pattern(Pattern::LiveElseBegin),
                    Entry::Pattern(Pattern::DisabledElifBegin),
                    Entry::Pattern(Pattern::ConditionalElifBegin),
                ],
                SELF,
            ],
            Rule::ConditionalIfBlock => &[
                &[
                    Entry::Pattern(Pattern::HeadContinuationBegin),
                    Entry::Pattern(Pattern::LiveElifBlockBegin),
                    Entry::Pattern(Pattern::LiveElseBlockBegin),
                    Entry::Pattern(Pattern::DisabledElifBegin),
                    Entry::Pattern(Pattern::ConditionalElifBegin),
                ],
                BLOCK_INNARDS,
            ],
            Rule::EnabledIf => &[
                &[Entry::Pattern(Pattern::HeadPlainBegin)],
                COMMENTS,
                &[
                    Entry::Pattern(Pattern::ElseBranchBegin),
                    Entry::Pattern(Pattern::ElifBranchBegin),
                    Entry::Pattern(Pattern::EnabledBodyBegin),
                ],
            ],
            Rule::EnabledIfBlock => &[
                &[Entry::Pattern(Pattern::HeadPlainBegin)],
                COMMENTS,
                &[
                    Entry::Pattern(Pattern::ElseBranchBlockBegin),
                    Entry::Pattern(Pattern::ElifBranchBlockBegin),
                    Entry::Pattern(Pattern::EnabledBodyBlockBegin),
                ],
            ],
            Rule::DisabledIf => &[
                &[Entry::Pattern(Pattern::HeadPlainBegin)],
                COMMENTS,
                &[
                    Entry::Pattern(Pattern::LiveElifBegin),
                    Entry::Pattern(Pattern::LiveElseBegin),
                    Entry::Pattern(Pattern::DisabledElifBegin),
                    Entry::Pattern(Pattern::DisabledElifOtherBegin),
                    Entry::Pattern(Pattern::DisabledBodyBegin),
                ],
            ],
            Rule::DisabledIfBlock => &[
                &[Entry::Pattern(Pattern::HeadPlainBegin)],
                COMMENTS,
                &[
                    Entry::Pattern(Pattern::LiveElifBlockBegin),
                    Entry::Pattern(Pattern::LiveElseBlockBegin),
                    Entry::Pattern(Pattern::DisabledElifBegin),
                    Entry::Pattern(Pattern::DisabledElifOtherBlockBegin),
                    Entry::Pattern(Pattern::DisabledBodyBlockBegin),
                ],
            ],
            Rule::HeadContinuation
            | Rule::HeadPlain
            | Rule::ConditionalElif
            | Rule::ConditionalTernary
            | Rule::ConditionalParens => &[CONDITIONAL_LINE],
            Rule::LiveElif => &[
                &[Entry::Pattern(Pattern::HeadContinuationBegin)],
                COMMENTS,
                &[Entry::Pattern(Pattern::ElifTailBegin)],
            ],
            Rule::LiveElifBlock => &[
                &[Entry::Pattern(Pattern::HeadContinuationBegin)],
                COMMENTS,
                &[Entry::Pattern(Pattern::ElifTailBlockBegin)],
            ],
            Rule::ElifTail => &[
                &[
                    Entry::Pattern(Pattern::ElifElseBegin),
                    Entry::Pattern(Pattern::ElifElifBegin),
                ],
                SELF,
            ],
            Rule::ElifTailBlock => &[
                &[
                    Entry::Pattern(Pattern::ElifElseBlockBegin),
                    Entry::Pattern(Pattern::ElifElifBegin),
                ],
                BLOCK_INNARDS,
            ],
            Rule::ElifElse
            | Rule::ElifElseBlock
            | Rule::ElifElif
            | Rule::DisabledElifBody
            | Rule::DisabledBody
            | Rule::DisabledBodyBlock
            | Rule::ElseBranch
            | Rule::ElseBranchBlock
            | Rule::ElifBranch
            | Rule::ElifBranchBlock
            | Rule::Nest => &[DISABLED_ENTRIES],
            Rule::DisabledElif => &[
                &[Entry::Pattern(Pattern::HeadContinuationBegin)],
                COMMENTS,
                &[Entry::Pattern(Pattern::DisabledElifBodyBegin)],
            ],
            Rule::DisabledElifOther => &[&[Entry::Pattern(Pattern::HeadContinuationBegin)], SELF],
            Rule::DisabledElifOtherBlock => &[
                &[Entry::Pattern(Pattern::HeadContinuationBegin)],
                BLOCK_INNARDS,
            ],
            Rule::Switch => &[&[
                Entry::Pattern(Pattern::SwitchHeadBegin),
                Entry::Pattern(Pattern::SwitchBodyBegin),
                Entry::Pattern(Pattern::SwitchTailBegin),
            ]],
            Rule::SwitchHead => &[&[Entry::Pattern(Pattern::SwitchParensBegin)], SELF],
            Rule::SwitchBody => &[
                &[
                    Entry::Pattern(Pattern::DefaultBegin),
                    Entry::Pattern(Pattern::CaseBegin),
                ],
                SELF,
                BLOCK_INNARDS,
            ],
            Rule::SwitchParens | Rule::Case | Rule::Default => {
                &[CALL_INNARDS, SELF, SELF, BLOCK_INNARDS]
            }
            Rule::Asm => &[
                &[Entry::Pattern(Pattern::AsmLineEnd)],
                COMMENTS,
                &[Entry::Pattern(Pattern::AsmParensBegin)],
            ],
            Rule::AsmParens => &[
                &[
                    Entry::Pattern(Pattern::AsmStringBegin),
                    Entry::Pattern(Pattern::AsmInnerBegin),
                    Entry::Pattern(Pattern::AsmLabel),
                    Entry::Pattern(Pattern::AsmColon),
                ],
                COMMENTS,
            ],
            Rule::AsmString => &[&[
                Entry::Pattern(Pattern::EscBackslash),
                Entry::Pattern(Pattern::EscChar),
                Entry::Pattern(Pattern::EscInvalid),
            ]],
            Rule::Inline => &[INLINE],
            Rule::InlineClose => &[INLINE_CLOSE],
            Rule::Access => &[ACCESS],
            Rule::DefineParameters => &[DEFINE_PARAMETERS],
            Rule::ParameterDirections => &[PARAMETER_DIRECTIONS],
            Rule::NumberSeparator => &[NUMBER_SEPARATOR],
            Rule::Number => &[NUMBER],
        }
    }
}
