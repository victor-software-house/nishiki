//! The matchers, one for each regular expression of the grammar.
//! Each is the code that decides whether its expression matches at a
//! position, where it ends, and the capture groups the grammar names.
//!
//! Each follows its expression as Oniguruma's backtracking would.
//! A word followed by `\b` in an alternation of words is the whole run of word
//! characters there, so a list test takes that run.
//! `\w`, `\s` and `\d` take non-ASCII characters, as in Oniguruma, through
//! [`Chars`] and [`crate::classes`].

use crate::objective_c::matchers::declarations::CloseParen;
use crate::objective_c::matchers::directives::Header;
use crate::objective_c::matchers::keywords::Dash;
use crate::objective_c::matchers::operators::LineEnd;
use crate::objective_c::matchers::strings::Literal;
use crate::objective_c::preproc::MarkGroups;
use crate::word_set::WordSet;
mod declarations;
mod directives;
mod keywords;
mod operators;
mod strings;

use keywords::{
    CONTROL, MODIFIERS, OBJC_TYPES, PRIMITIVES, PROPERTY_ATTRIBUTES, PTHREAD_TYPES, QUALIFIERS,
    SYSTEM_TYPES,
};

use super::c_lang::Last;
use super::engine::ObjcMemory;
use super::grammar::Rx;
use super::preproc::{ELSE_ELIF_ENDIF, ELSE_ENDIF, IF_WORDS, Truth};
use super::words;
use crate::rules::{Chars, Grammar, Lexer};

#[cfg_attr(
    nishiki_unstable,
    expect(private_bounds, reason = "the bound and the methods are crate-private")
)]
impl<G: Grammar> Lexer<'_, G>
where
    G::Extra: ObjcMemory,
{
    /// Whether `rx` matches at `p`, and where its match ends.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per expression: the table of what each matches"
    )]
    pub(crate) fn matcher(&mut self, rx: Rx, p: usize) -> Option<usize> {
        match rx {
            Rx::AnonymousPattern1 => self.interface_begin(p),
            Rx::AnonymousPattern1End => self.interface_end(p),
            Rx::PreprocessorRuleEnabledInterface => self.interface_if_directive(p, Truth::One),
            Rx::PreprocessorRuleEnabledInterfaceEnd => self.interface_endif(p),
            Rx::PreprocessorRuleEnabledInterfaceAt0 => {
                self.hash_word_inner(p, &[b"else"])?;
                Some(self.lim())
            }
            Rx::PreprocessorRuleEnabledInterfaceAt0End => {
                self.directive_one(p, b"endif").map(|_| p)
            }
            Rx::Disabled => self.directive(p, IF_WORDS).map(|_| self.lim()),
            Rx::DisabledEnd => self.directive_one(p, b"endif").map(|_| self.lim()),
            Rx::PragmaMark => self.pragma_mark(p, MarkGroups::Flat),
            Rx::PreprocessorRuleEnabledInterfaceAt1 => Some(p),
            Rx::PreprocessorRuleEnabledInterfaceAt1End => self.directive(p, ELSE_ENDIF).map(|_| p),
            Rx::PreprocessorRuleDisabledInterface => self.interface_if_directive(p, Truth::Zero),
            Rx::PreprocessorRuleDisabledInterfaceAt0 => self.hash_word_inner(p, &[b"else"]),
            Rx::PreprocessorRuleOtherInterface => self.interface_other_if(p),
            Rx::PreprocessorRuleOtherInterfaceEnd => {
                let end = self.hash_word_inner(p, &[b"endif"])?;
                Some(self.to_comment(end))
            }
            Rx::PropertiesAt0 => self.property_open(p),
            Rx::PropertiesAt0End | Rx::MethodAt0End => self.close_paren_word(
                p,
                if rx == Rx::MethodAt0End { CloseParen::BeforeWord } else { CloseParen::Alone },
            ),
            Rx::PropertiesAt0At0 => {
                self.word_in_set(p, const { &WordSet::new(PROPERTY_ATTRIBUTES) })
            }
            Rx::PropertiesAt1 => self.property_bare(p),
            Rx::ProtocolList => self.one_char(p, b'<'),
            Rx::ProtocolListEnd => self.one_char(p, b'>'),
            Rx::ProtocolListAt0 => self.listed_word(p, words::PROTOCOL),
            Rx::Method => (p == 0 && matches!(self.at(0), b'-' | b'+') && self.lim() > 0)
                .then(|| self.space_end(1)),
            Rx::MethodEnd => match self.at(p) {
                b'#' | b'{' if p < self.lim() => Some(p),
                b';' if p < self.lim() => Some(p + 1),
                _ => None,
            },
            Rx::MethodAt0 => self.one_char(p, b'('),
            Rx::ProtocolTypeQualifier => self.word_in_set(p, const { &WordSet::new(QUALIFIERS) }),
            Rx::AnonymousPattern2 => self.implementation_begin(p),
            Rx::PropertyDirective => self.at_sign_word(p, &[b"dynamic", b"synthesize"]),
            Rx::MethodSuper => {
                (p == 0 && matches!(self.at(0), b'-' | b'+') && self.lim() > 0).then_some(0)
            }
            Rx::MethodSuperEnd => {
                (self.prev_is(p, b'}') || (self.at(p) == b'#' && p < self.lim())).then_some(p)
            }
            Rx::AnonymousPattern3 => self.lit(p, br#"@""#),
            Rx::AnonymousPattern3End => self.lit(p, br#"""#),
            Rx::StringEscapedCharAt0 => self.escape(p, Literal::String),
            Rx::StringEscapedCharAt1 => {
                (self.at(p) == b'\\' && p + 1 < self.lim()).then(|| self.char_end(p + 1))
            }
            Rx::AnonymousPattern3At1 => self.format_at(p),
            Rx::StringPlaceholderAt0 => self.placeholder(p),
            Rx::StringPlaceholderAt1 => self.invalid_placeholder(p),
            Rx::AnonymousPattern4 => self.id_protocol_begin(p),
            Rx::AnonymousPattern4End => self.prev_is(p, b'>').then_some(p),
            Rx::AnonymousPattern5 => {
                self.word_in(p, &[b"NS_DURING", b"NS_HANDLER", b"NS_ENDHANDLER"])
            }
            Rx::AppleFoundationFunctionalMacros => self.availability_macro(p),
            Rx::AppleFoundationFunctionalMacrosEnd => self.lit(p, b")"),
            Rx::CPreprocessorRuleEnabledAt0 => self.hash_word_if(p, b"if", Truth::One),
            Rx::CPreprocessorRuleEnabledAt0End => {
                self.hash_word(p, &[b"endif"]).map(|(_, end)| end)
            }
            Rx::CPreprocessorRuleEnabledAt0At0 => self.enabled_cond_start(p),
            Rx::CPreprocessorRuleEnabledAt0At0End => self.enabled_cond_end(p),
            Rx::CPreprocessorRuleConditionalLineAt0 => self.defined_test(p),
            Rx::CPreprocessorRuleConditionalLineAt1 => self.keyword(p, b"defined"),
            Rx::CCommentsAt0 => self.banner_block(p),
            Rx::CCommentsAt1 => self.lit(p, b"/*"),
            Rx::CCommentsAt1End => self.lit(p, b"*/"),
            Rx::CCommentsAt2 => self.banner_line(p),
            Rx::CCommentsAt3 => self.line_comment_begin(p),
            Rx::CCommentsAt3End => (!self.at_g(p)).then_some(p),
            Rx::CCommentsAt3At0 => self.lit(p, b"//"),
            Rx::CCommentsAt3At0End => (p == self.lim() && self.at(p) == b'\n').then_some(p),
            Rx::CLineContinuationCharacterAt0 => self.line_continuation(p),
            Rx::CStringsAt1 => self.lit(p, b"'"),
            Rx::CNumbers => self.number_begin(p),
            Rx::CNumbersEnd => (!self.number_char(p)).then_some(p),
            Rx::CNumbersAt0 => self.number_pattern(p, Self::hex_float),
            Rx::CNumbersAt0Capture2At0 => self.digit_sep(p).then_some(p + 1),
            Rx::CNumbersAt1 => self.number_pattern(p, Self::dec_float),
            Rx::CNumbersAt2 => self.number_pattern(p, Self::binary),
            Rx::CNumbersAt3 => self.number_pattern(p, Self::octal),
            Rx::CNumbersAt4 => self.number_pattern(p, Self::hex_int),
            Rx::CNumbersAt5 => self.number_pattern(p, Self::dec_int),
            Rx::CNumbersAt6 => self.invalid_number(p),
            Rx::CPreprocessorRuleConditionalLineAt5 => self.lit(p, b"?"),
            Rx::CPreprocessorRuleConditionalLineAt5End => self.lit(p, b":"),
            Rx::COperatorsAt0 => self.sizeof_op(p),
            Rx::COperatorsAt1 => self.lit(p, b"--"),
            Rx::COperatorsAt2 => self.lit(p, b"++"),
            Rx::COperatorsAt3 => self.compound_arith_assign(p),
            Rx::COperatorsAt4 => self.compound_bit_assign(p),
            Rx::COperatorsAt5 => self.lit(p, b"<<").or_else(|| self.lit(p, b">>")),
            Rx::COperatorsAt6 => self.comparison_op(p),
            Rx::COperatorsAt7 => self
                .lit(p, b"&&")
                .or_else(|| self.lit(p, b"!"))
                .or_else(|| self.lit(p, b"||")),
            Rx::COperatorsAt8 => {
                (matches!(self.at(p), b'&' | b'^' | b'|' | b'~') && p < self.lim()).then_some(p + 1)
            }
            Rx::COperatorsAt9 => self.lit(p, b"="),
            Rx::COperatorsAt10 => (matches!(self.at(p), b'-' | b'%' | b'*' | b'+' | b'/')
                && p < self.lim())
            .then_some(p + 1),
            Rx::COperatorsAt11 => self.one_char(p, b'?'),
            Rx::COperatorsAt11End => self.one_char(p, b':'),
            Rx::CStorageTypesAt0 => self.free_word_in(p, PRIMITIVES),
            Rx::CStorageTypesAt1 => self.storage_word(p),
            Rx::CStorageTypesAt2 => self.storage_keyword(p),
            Rx::CMethodAccess => {
                let end = self.access_chain(p, Last::Method)?;
                self.capture(6, end, end + 1);
                Some(end + 1)
            }
            Rx::SpecialVariablesAt0 => self.keyword(p, b"_cmd"),
            Rx::SpecialVariablesAt1 => self.word_in(p, &[b"self", b"super"]),
            Rx::CMethodAccessCapture1At1 => (p < self.lim()).then(|| self.lim()),
            Rx::CMemberAccess => self.access_chain(p, Last::Member),
            Rx::CMemberAccessCapture4At2 => self.access_head(p),
            Rx::CFunctionCallInnardsAt5 => self.call_innards(p),
            Rx::CFunctionCallInnardsAt6 => self.lit(p, b"("),
            Rx::CPreprocessorRuleEnabledBlockAt0At2 => {
                self.hash_word(p, &[b"else"]).map(|(_, end)| end)
            }
            Rx::CPreprocessorRuleEnabledBlockAt0At2End => {
                self.directive_one(p, b"endif").map(|_| p)
            }
            Rx::CDisabledEnd => self.directive_one(p, b"endif").map(|(_, _, end)| end),
            Rx::CPragmaMark => self.pragma_mark(p, MarkGroups::Nested),
            Rx::CPreprocessorRuleEnabledBlockAt0At3 => {
                self.hash_word(p, &[b"elif"]).map(|(_, end)| end)
            }
            Rx::CPreprocessorRuleEnabledBlockAt0At3End | Rx::CPreprocessorRuleDisabledElifEnd => {
                self.directive(p, ELSE_ELIF_ENDIF).map(|_| p)
            }
            Rx::CPreprocessorRuleEnabledBlockAt0At4 => {
                (p == self.lim() && self.at(p) == b'\n').then_some(p + 1)
            }
            Rx::CPreprocessorRuleDisabledBlockAt0 => self.hash_word_if(p, b"if", Truth::Zero),
            Rx::CPreprocessorRuleEnabledElifBlock => self.hash_word_if(p, b"elif", Truth::One),
            Rx::CPreprocessorRuleEnabledElifBlockAt0End
            | Rx::CPreprocessorRuleConditionalLineAt10End => self.elif_or_cond_end(
                p,
                if rx == Rx::CPreprocessorRuleConditionalLineAt10End {
                    Header::Parenthesized
                } else {
                    Header::Line
                },
            ),
            Rx::CPreprocessorRuleEnabledElifBlockAt2At0 => self.elif_branch(p, b"else"),
            Rx::CPreprocessorRuleEnabledElifBlockAt2At1 => self.elif_branch(p, b"elif"),
            Rx::CPreprocessorRuleDisabledElif => self.hash_word_if(p, b"elif", Truth::Zero),
            Rx::CPreprocessorRuleConditionalBlockAt0 => {
                self.hash_word(p, IF_WORDS).map(|(_, end)| end)
            }
            Rx::CPreprocessorRuleConditionalBlockAt1 => self.cond_block_branch(p),
            Rx::CCFunctionCall => self.call_target(p, words::FUNCTION_EXCLUDED).map(|_| p),
            Rx::CCFunctionCallEnd => {
                (self.prev_is(p, b')') && self.word_at(p).is_none()).then_some(p)
            }
            Rx::CBlockInnardsAt6 => self.operator_word_call(p),
            Rx::CBlockInnardsAt7 => self.lit(p, b"{"),
            Rx::CBlockInnardsAt7End | Rx::CPreprocessorRuleDefineLineContentsAt1End => self
                .block_close(
                    p,
                    if rx == Rx::CPreprocessorRuleDefineLineContentsAt1End {
                        LineEnd::Closes
                    } else {
                        LineEnd::Ignored
                    },
                ),
            Rx::CParensBlockAt1 => (!self.prev_is(p, b':')
                && self.at(p) == b':'
                && p < self.lim()
                && self.at(p + 1) != b':')
                .then_some(p + 1),
            Rx::CPreprocessorRuleConditionalLineAt7 => {
                self.word_in(p, &[b"NULL", b"true", b"false", b"TRUE", b"FALSE"])
            }
            Rx::CPreprocessorRuleConditionalLineAt8 => self.dollar_name(p, Dash::Refused),
            Rx::CSwitchStatement => self.switch_begin(p),
            Rx::CSwitchStatementEnd => (self.prev_is(p, b'}')
                || (matches!(self.at(p), b']' | b';' | b'=' | b'>' | b'[') && p < self.lim()))
            .then_some(p),
            Rx::CSwitchStatementAt0 => self.switch_space(p),
            Rx::CSwitchStatementAt0End => self.switch_body_open(p),
            Rx::CSwitchStatementAt1 => self.prev_is(p, b'{').then_some(p),
            Rx::CSwitchStatementAt1End => self.one_char(p, b'}'),
            Rx::CDefaultStatement => self.switch_label(p, b"default"),
            Rx::CCaseStatement => self.switch_label(p, b"case"),
            Rx::CSwitchStatementAt2 => self.prev_is(p, b'}').then(|| self.space_end(p)),
            Rx::CSwitchStatementAt2End => {
                let q = self.space_end(p);
                (self.at(q) == b';' && q < self.lim()).then_some(q)
            }
            Rx::CLangAt5 => self.word_in_set(p, const { &WordSet::new(CONTROL) }),
            Rx::CLangAt7 => self.lit(p, b"typedef"),
            Rx::CLangAt8 => self.keyword(p, b"in"),
            Rx::CLangAt9 => self.word_in_set(p, const { &WordSet::new(MODIFIERS) }),
            Rx::CLangAt10 => self.prefixed_name(p, b'k'),
            Rx::CLangAt11 => self.prefixed_name(p, b'g'),
            Rx::CLangAt12 => self.prefixed_name(p, b's'),
            Rx::CLangAt18 => self.define(p),
            Rx::CLangAt18End => {
                (self.starts(p, b"//") || self.starts(p, b"/*") || self.line_feed_here(p))
                    .then_some(p)
            }
            Rx::CVarargEllipses => {
                (!self.prev_is(p, b'.') && self.starts(p, b"...") && self.at(p + 3) != b'.')
                    .then_some(p + 3)
            }
            Rx::CPreprocessorRuleDefineLineContentsAt4 => {
                self.call_target(p, words::DEFINE_EXCLUDED).map(|_| p)
            }
            Rx::CPreprocessorRuleDefineLineContentsAt4End => {
                ((self.prev_is(p, b')') && self.word_at(p).is_none()) || self.blank_to_line_feed(p))
                    .then_some(p)
            }
            Rx::CPreprocessorRuleDefineLineFunctionsAt6End => self.define_paren_end(p),
            Rx::CPreprocessorRuleDefineLineContentsAt5End => self
                .lit(p, br#"""#)
                .or_else(|| self.blank_to_line_feed(p).then_some(p)),
            Rx::CPreprocessorRuleDefineLineContentsAt6End => self
                .lit(p, b"'")
                .or_else(|| self.blank_to_line_feed(p).then_some(p)),
            Rx::CLangAt19 => self.directive_with_word(p, &[b"error", b"warning"]),
            Rx::CLangAt19End => self.line_feed_here(p).then_some(p),
            Rx::CLangAt19At2 => self.error_warning_body(p),
            Rx::CLangAt19At2End => self.blank_to_line_feed(p).then_some(p),
            Rx::CLangAt20 => self.directive_with_word(p, &[b"include", b"include_next", b"import"]),
            Rx::CLangAt20At2 => self.lit(p, b"<"),
            Rx::CLangAt20At2End => self.lit(p, b">"),
            Rx::CLangAt22 => self.hash_word(p, &[b"line"]).map(|(_, end)| end),
            Rx::CLangAt23 => self.hash_word(p, &[b"undef"]).map(|(_, end)| end),
            Rx::CLangAt24 => self.hash_word(p, &[b"pragma"]).map(|(_, end)| end),
            Rx::CLangAt24At1 => self.dollar_name(p, Dash::Allowed),
            Rx::CLangAt25 => self.word_in_set(p, const { &WordSet::new(SYSTEM_TYPES) }),
            Rx::CLangAt26 => self.word_in_set(p, const { &WordSet::new(PTHREAD_TYPES) }),
            Rx::CLangAt27 => self.stdint_word(p),
            Rx::CLangAt28 => self.word_in(
                p,
                &[
                    b"noErr",
                    b"kNilOptions",
                    b"kInvalidID",
                    b"kVariableLengthArray",
                ],
            ),
            Rx::CLangAt29 => self.listed_word(p, words::MAC_TYPE),
            Rx::CLangAt30 => self.underscore_t(p),
            Rx::CLangAt33 => self.call_ahead(p),
            Rx::CLangAt33End => self.prev_is(p, b')').then_some(p),
            Rx::CProbablyAParameter => self.parameter(p),
            Rx::CLangAt35 => self.bracket_begin(p),
            Rx::CLangAt35End => self.lit(p, b"]"),
            Rx::CLangAt36 => self.empty_brackets(p),
            Rx::CLangAt37 => self.lit(p, b";"),
            Rx::CLangAt38 => self.lit(p, b","),
            Rx::AnonymousPattern7 => {
                self.at_sign_word(p, &[b"try", b"catch", b"finally", b"throw"])
            }
            Rx::AnonymousPattern8 => self.at_sign_word(p, &[b"synchronized"]),
            Rx::AnonymousPattern9 => self.at_sign_word(p, &[b"required", b"optional"]),
            Rx::AnonymousPattern10 => self.at_sign_word(p, &[b"defs", b"encode"]),
            Rx::AnonymousPattern11 => self.keyword(p, b"id"),
            Rx::AnonymousPattern12 => self.word_in_set(p, const { &WordSet::new(OBJC_TYPES) }),
            Rx::AnonymousPattern13 => self.at_sign_word(p, &[b"class", b"protocol"]),
            Rx::AnonymousPattern14 => self.selector_open(p),
            Rx::AnonymousPattern14At0 => self.selector_name(p),
            Rx::AnonymousPattern15 => self.at_sign_word(
                p,
                &[
                    b"synchronized",
                    b"public",
                    b"package",
                    b"private",
                    b"protected",
                ],
            ),
            Rx::AnonymousPattern16 => self.word_in(p, &[b"YES", b"NO", b"Nil", b"nil"]),
            Rx::AnonymousPattern17 => self.keyword(p, b"NSApp"),
            Rx::AnonymousPattern18 => self.spaced_word(p, words::LEOPARD_FUNCTION),
            Rx::AnonymousPattern19 => self.spaced_word(p, words::FUNCTION),
            Rx::AnonymousPattern20 => self.listed_word(p, words::LEOPARD_CLASS),
            Rx::AnonymousPattern21 => self.listed_word(p, words::CLASS),
            Rx::AnonymousPattern22 => self.listed_word(p, words::LEOPARD_TYPE),
            Rx::AnonymousPattern23 => self.listed_word(p, words::QUARTZ_CLASS),
            Rx::AnonymousPattern24 => self.listed_word(p, words::QUARTZ_TYPE),
            Rx::AnonymousPattern25 => self.listed_word(p, words::TYPE),
            Rx::AnonymousPattern26 => self.listed_word(p, words::CONSTANT),
            Rx::AnonymousPattern27 => self.listed_word(p, words::LEOPARD_NOTIFICATION),
            Rx::AnonymousPattern28 => self.listed_word(p, words::NOTIFICATION),
            Rx::AnonymousPattern29 => self.listed_word(p, words::LEOPARD_CONSTANT),
            Rx::AnonymousPattern30 => self.listed_word(p, words::COCOA_CONSTANT),
            Rx::BracketedContent => self.lit(p, b"["),
            Rx::BracketedContentAt0 => self.predicate_with_format(p),
            Rx::BracketedContentAt0End => (self.at(p) == b']' && p < self.lim()).then_some(p),
            Rx::BracketedContentAt0At0 => self.predicate_arguments(p),
            Rx::BracketedContentAt0At1 => self.predicate_keyword_colon(p),
            Rx::BracketedContentAt0At2At0 => self.word_in(p, &[b"AND", b"OR", b"NOT", b"IN"]),
            Rx::BracketedContentAt0At2At1 => self.word_in(p, &[b"ALL", b"ANY", b"SOME", b"NONE"]),
            Rx::BracketedContentAt0At2At2 => self.word_in(
                p,
                &[
                    b"NULL", b"NIL", b"SELF", b"TRUE", b"YES", b"FALSE", b"NO", b"FIRST", b"LAST",
                    b"SIZE",
                ],
            ),
            Rx::BracketedContentAt0At2At3 => self.word_in(
                p,
                &[
                    b"MATCHES",
                    b"CONTAINS",
                    b"BEGINSWITH",
                    b"ENDSWITH",
                    b"BETWEEN",
                ],
            ),
            Rx::BracketedContentAt0At2At4 => self.word_in(p, &[b"CASEINSENSITIVE", b"CI"]),
            Rx::BracketedContentAt0At2At5 => self.word_in(
                p,
                &[
                    b"ANYKEY",
                    b"SUBQUERY",
                    b"CAST",
                    b"TRUEPREDICATE",
                    b"FALSEPREDICATE",
                ],
            ),
            Rx::BracketedContentAt0At2At6 => self.escape(p, Literal::Predicate),
            Rx::CFunctionsAt0 => self.spaced_word(p, words::C99_FUNCTION),
            Rx::CFunctionsAt1 => self.objc_call(p),
            Rx::BracketedContentAt1 => self.message_selector(p),
            Rx::MethodAt1 => self.method_param_label(p),
            Rx::MethodAt2 => self.method_param_open(p),
            Rx::MethodAt2End => self.method_param_close(p),
            Rx::CommentAt1At0At0 => self.comment_line_continuation(p),
        }
    }
}
