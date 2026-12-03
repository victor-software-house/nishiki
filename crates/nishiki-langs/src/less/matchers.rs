//! The matchers: for each regular expression of the grammar, the function that
//! decides whether it matches at a position and where. A matcher records the
//! capture groups the grammar names with
//! [`Lexer::capture`](crate::rules::Lexer::capture); the engine names them.
//!
//! Each follows its expression as an Oniguruma-style backtracking matcher
//! would. Where a quantifier could give characters back, the doc comment shows
//! why it cannot matter, or the matcher tries the shorter matches.

mod atrules;
mod chars;
mod keywords;
mod lookup;
mod names;
mod parens;
mod selectors;
mod values;

use atrules::Tail;
pub(super) use chars::{Class, Escape};
pub(super) use lookup::Word;
use parens::{ahead_close_paren_patterns, close_paren_patterns, open_paren_patterns};
use values::Spaces;

use super::engine::Lexer;
use super::grammar::Pattern;
use super::words;
use crate::rules::Chars;

impl Lexer<'_> {
    /// Whether pattern `pattern` matches at `p`, and where its match ends.
    ///
    /// Each arm is a test of the bytes at `p` or a single call.
    /// A single call compiles to a tail jump.
    /// The function then saves no registers on entry.
    /// An arm that needs more work calls an out-of-line helper.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each expression of the grammar"
    )]
    #[inline]
    pub(super) fn less_matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        match pattern {
            Pattern::CommentBlockAt0 => self.lit(p, b"/*"),
            Pattern::CommentBlockAt0End => self.lit(p, b"*/"),
            Pattern::CommentLine => self.comment_line(p),
            Pattern::LessNamespaceAccessorsAt0 => self.when_ahead(p),
            Pattern::LessNamespaceAccessorsAt0End
            | Pattern::MediaQueryEnd
            | Pattern::KeyframeNameEnd => self.comma_or_block(p),
            Pattern::LessNamespaceAccessorsAt0At0 => self.when(p),
            Pattern::LessMixinGuardsAt0 => self.guard_operator(p),
            close_paren_patterns!() => self.lit(p, b")"),
            open_paren_patterns!() => self.lit(p, b"("),
            ahead_close_paren_patterns!() => (self.at(p) == b')').then_some(p),
            Pattern::LessVariableComparisonAt0 => self.variable_reference(p),
            Pattern::LessVariableComparisonAt0End => self.spaces_then(p, b")"),
            Pattern::LessVariableComparisonAt0At0 | Pattern::LessLogicalComparisonsAt0 => {
                self.comparison_operator(p)
            }
            Pattern::LessVariableComparisonAt0At1 => self.keyword_out_of_line(p, b"true"),
            Pattern::AttrFunction => self.func(p, &[b"attr"]),
            Pattern::QualifiedName => self.qualified_name(p),
            Pattern::LiteralStringAt0 => self.lit(p, b"'"),
            Pattern::LiteralStringAt0End => self.string_end(p, b'\''),
            Pattern::LessVariableInterpolation => self.interpolation(p),
            Pattern::StringContentAt1 => self.line_continuation(p),
            Pattern::StringContentAt2 => self.string_escape(p),
            Pattern::LiteralStringAt1 => self.lit(p, br#"""#),
            Pattern::LiteralStringAt1End => self.string_end(p, b'"'),
            Pattern::LessStringsAt0 => self.escaped_string(p),
            Pattern::LessStringsAt0End => self.string_end_any(p),
            Pattern::AttrFunctionAt0At2
            | Pattern::CounterFunctionsAt1At0At0
            | Pattern::SelectorsAt10At2
            | Pattern::AtNamespaceAt2 => self.name(p, Class::Alpha, Class::DashWord, Escape::Hex),
            Pattern::AttrFunctionAt0At2At0 | Pattern::LessTypeFunctionsAt1At0At2 => {
                self.unit_name(p)
            }
            Pattern::CommaDelimiter => self.separator(p, b','),
            Pattern::PropertyValueConstantsAt0 => self.alt(p, keywords::ALIGN_KEYWORDS),
            Pattern::PropertyValueConstantsAt1 => self.alt(p, keywords::BASELINE_KEYWORDS),
            Pattern::GlobalPropertyValues => self.alt(p, keywords::GLOBAL_KEYWORDS),
            Pattern::CubicBezierFunction => self.func_open(p, &[b"cubic-bezier"]),
            Pattern::LessBooleanFunction => self.func(p, &[b"boolean"]),
            Pattern::LessLogicalComparisonsAt2 => self.true_or_false(p),
            Pattern::LessLogicalComparisonsAt3
            | Pattern::LessVariableComparisonAt0At5
            | Pattern::RuleListBodyAt5At5At3 => self.lit(p, b","),
            Pattern::CalcFunction => self.func(p, &[b"calc"]),
            Pattern::VarFunction => self.func(p, &[b"var"]),
            Pattern::CustomPropertyName => self.custom_property(p),
            Pattern::LessVariablesAt0 => self.variable(p),
            Pattern::ColorFunctionsAt0 => self.func(p, &[b"rgba", b"rgb"]),
            Pattern::ValueSeparator => self.separator(p, b'/'),
            Pattern::PercentageType => self.percentage(p),
            Pattern::NumberType => self.number(p),
            Pattern::ColorFunctionsAt1 => self.func(p, keywords::COLOR_SPACE_FUNCTIONS),
            Pattern::ColorFunctionsAt2 => self.func(p, &[b"light-dark"]),
            Pattern::LessColorBlendFunctionsAt0 => self.func(p, keywords::COLOR_BLEND_FUNCTIONS),
            Pattern::LessColorChannelFunctionsAt0 => {
                self.func(p, keywords::COLOR_CHANNEL_FUNCTIONS)
            }
            Pattern::LessColorDefinitionFunctionsAt0 => self.func(p, &[b"argb"]),
            Pattern::LessColorDefinitionFunctionsAt1 => self.func(p, &[b"hsva", b"hsv"]),
            Pattern::IntegerType => self.integer(p),
            Pattern::LessColorOperationFunctionsAt0 => self.func(p, &[b"fade", b"shade", b"tint"]),
            Pattern::LessColorOperationFunctionsAt1 => self.func(p, &[b"spin"]),
            Pattern::LessColorOperationFunctionsAt2 => {
                self.func(p, keywords::COLOR_OPERATION_FUNCTIONS)
            }
            Pattern::LessColorOperationFunctionsAt3 => self.func(p, &[b"contrast"]),
            Pattern::LessColorOperationFunctionsAt4 => self.func(p, &[b"greyscale"]),
            Pattern::LessColorOperationFunctionsAt5 => self.func(p, &[b"mix"]),
            Pattern::LessIfFunction => self.func(p, &[b"if"]),
            Pattern::CounterFunctionsAt0 => self.func(p, &[b"counter"]),
            Pattern::CounterFunctionsAt0At0At3 => self.counter_name(p),
            Pattern::CounterFunctionsAt0At0At4 | Pattern::CounterFunctionsAt1At0At1 => {
                (self.at(p) == b',').then_some(p)
            }
            Pattern::CounterFunctionsAt0At0At4At1 | Pattern::CounterFunctionsAt1At0At1At5 => {
                self.table_word(p, words::COUNTER_STYLES)
            }
            Pattern::CounterFunctionsAt1 => self.func(p, &[b"counters"]),
            Pattern::CrossFadeFunctionAt0 => self.func(p, &[b"cross-fade"]),
            Pattern::LessListFunctionsAt0 => self.func(p, &[b"length"]),
            Pattern::FilterFunction => self.func(p, &[b"filter"]),
            Pattern::GradientFunctionsAt0 => {
                self.func(p, &[b"repeating-linear-gradient", b"linear-gradient"])
            }
            Pattern::AngleType => self.dimension(p, &[b"deg", b"grad", b"rad", b"turn"]),
            Pattern::LessListFunctionsAt1 => self.func(p, &[b"extract"]),
            Pattern::FitContentFunction => self.func(p, &[b"fit-content"]),
            Pattern::LengthTypeAt0 => self.length(p),
            Pattern::LengthTypeAt1 => self.zero(p),
            Pattern::FormatFunctionAt0 => self.func(p, &[b"format"]),
            Pattern::GradientFunctionsAt1 => {
                self.func(p, &[b"repeating-radial-gradient", b"radial-gradient"])
            }
            Pattern::LessListFunctionsAt2 => self.func(p, &[b"range"]),
            Pattern::GridRepeatFunction => self.func(p, &[b"repeat"]),
            Pattern::MinmaxFunction => self.func(p, &[b"minmax"]),
            Pattern::MinmaxFunctionAt0At4 => self.alt(p, &[b"max-content", b"min-content"]),
            Pattern::GridRepeatFunctionAt0At6 => self.alt(p, &[b"auto-fill", b"auto-fit"]),
            Pattern::GridRepeatFunctionAt0At7 => {
                self.alt(p, &[b"max-content", b"min-content", b"auto"])
            }
            Pattern::ImageFunction => self.func(p, &[b"image"]),
            Pattern::UrlFunction => self.func(p, &[b"url"]),
            Pattern::UnquotedString => self.unquoted_char(p, b""),
            Pattern::LessMathFunctionsAt0 => self.func(p, keywords::MATH_FUNCTIONS),
            Pattern::FrequencyType => self.dimension(p, &[b"Hz", b"kHz"]),
            Pattern::TimeType => self.dimension(p, &[b"s", b"ms"]),
            Pattern::LessMathFunctionsAt1 => self.pi(p),
            Pattern::LessMathFunctionsAt2 => self.func(p, &[b"pow", b"mod", b"min", b"max"]),
            Pattern::LessMiscFunctionsAt0 => self.func(p, &[b"color"]),
            Pattern::LessMiscFunctionsAt1 => {
                self.func(p, &[b"image-size", b"image-width", b"image-height"])
            }
            Pattern::LessMiscFunctionsAt2 => self.func(p, &[b"convert", b"unit"]),
            Pattern::LessMiscFunctionsAt2At0At4 => self.first_of(p, keywords::CONVERSION_UNITS),
            Pattern::LessMiscFunctionsAt3 => self.func(p, &[b"data-uri"]),
            Pattern::LessMiscFunctionsAt3At0At2 | Pattern::ArbitraryRepetition => {
                self.spaced_lit(p, b',')
            }
            Pattern::LessMiscFunctionsAt4 => self.default_word(p),
            Pattern::LessMiscFunctionsAt5 => self.func(p, &[b"get-unit"]),
            Pattern::LessMiscFunctionsAt6 => self.func(p, &[b"svg-gradient"]),
            Pattern::LessStringFunctionsAt0 => self.func(p, &[b"escape", b"e"]),
            Pattern::LessStringFunctionsAt1 => self.format_function(p),
            Pattern::LessStringFunctionsAt2 => self.func(p, &[b"replace"]),
            Pattern::LessTypeFunctionsAt0 => self.func(p, keywords::TYPE_FUNCTIONS),
            Pattern::LessTypeFunctionsAt1 => self.func(p, &[b"isunit"]),
            Pattern::LessTypeFunctionsAt2 => self.func(p, &[b"isdefined"]),
            Pattern::LocalFunction => self.func(p, &[b"local"]),
            Pattern::RegexpFunction => self.func(p, &[b"regexp"]),
            Pattern::ShapeFunctionsAt0 => self.func(p, &[b"rect"]),
            Pattern::ShapeFunctionsAt0At0At0 => self.keyword_out_of_line(p, b"auto"),
            Pattern::ShapeFunctionsAt1 => self.func(p, &[b"inset"]),
            Pattern::ShapeFunctionsAt1At0At0 => self.keyword_out_of_line(p, b"round"),
            Pattern::ShapeFunctionsAt2 => self.func(p, &[b"circle", b"ellipse"]),
            Pattern::ShapeFunctionsAt2At0At0 => self.keyword_out_of_line(p, b"at"),
            Pattern::ShapeFunctionsAt2At0At1 => self.alt(p, keywords::SHAPE_POSITIONS),
            Pattern::ShapeFunctionsAt3 => self.func(p, &[b"polygon"]),
            Pattern::ShapeFunctionsAt3At0At0 => self.alt(p, &[b"nonzero", b"evenodd"]),
            Pattern::StepsFunction => self.func_open(p, &[b"steps"]),
            Pattern::StepsFunctionAt0 => self.first_of(p, keywords::STEP_POSITIONS),
            Pattern::SymbolsFunction => self.func(p, &[b"symbols"]),
            Pattern::SymbolsFunctionAt0At0 => self.alt(p, keywords::SYMBOL_SYSTEMS),
            Pattern::TransformFunctionsAt0 => {
                self.func(p, &[b"matrix3d", b"matrix", b"scale3d", b"scale"])
            }
            Pattern::TransformFunctionsAt1 => self.func(p, &[b"translate3d", b"translate"]),
            Pattern::TransformFunctionsAt2 => self.func(p, &[b"translateX", b"translateY"]),
            Pattern::TransformFunctionsAt3 => self.func(p, keywords::ROTATE_SKEW_FUNCTIONS),
            Pattern::TransformFunctionsAt4 => self.func(p, &[b"skew"]),
            Pattern::TransformFunctionsAt5 => self.func(p, &[b"translateZ", b"perspective"]),
            Pattern::TransformFunctionsAt6 => self.func(p, &[b"rotate3d"]),
            Pattern::TransformFunctionsAt7 => self.func(p, &[b"scaleX", b"scaleY", b"scaleZ"]),
            Pattern::UnicodeRange => self.unicode_range(p),
            Pattern::ColorValuesAt4 => self.alt(p, keywords::BASIC_COLORS),
            Pattern::ColorValuesAt5 => self.table_word(p, words::EXTENDED_COLORS),
            Pattern::ColorValuesAt6 => self.current_color(p),
            Pattern::ColorValuesAt7 => self.hex_color(p),
            Pattern::RelativeColorAt0 => self.lit(p, b"from"),
            Pattern::RelativeColorAt1 => self.channel_letter(p),
            Pattern::PropertyValueConstantsAt5 => self.alt(p, &[b"replace", b"add", b"accumulate"]),
            Pattern::PropertyValueConstantsAt6 => self.alt(p, keywords::ANIMATION_DIRECTIONS),
            Pattern::PropertyValueConstantsAt7 => {
                self.alt(p, &[b"forwards", b"backwards", b"both"])
            }
            Pattern::PropertyValueConstantsAt8 => self.keyword_out_of_line(p, b"infinite"),
            Pattern::PropertyValueConstantsAt9 => self.alt(p, &[b"running", b"paused"]),
            Pattern::PropertyValueConstantsAt10 => {
                self.alt(p, &[b"entry-crossing", b"entry", b"exit-crossing", b"exit"])
            }
            Pattern::PropertyValueConstantsAt11 => self.alt(p, keywords::TIMING_FUNCTIONS),
            Pattern::PropertyValueConstantsAt12 => self.table_word(p, words::VALUE_KEYWORDS),
            Pattern::PropertyValueConstantsAt13 => self.generic_family(p),
            Pattern::LessMathAt0 => {
                matches!(self.at(p), b'-' | b'*' | b'+' | b'/').then_some(p + 1)
            }
            Pattern::Important => self.important(p),
            Pattern::LessMiscFunctionsAt6At0At5 | Pattern::GradientFunctionsAt0At0At7 => {
                self.keyword_out_of_line(p, b"to")
            }
            Pattern::LessMiscFunctionsAt6At0At6 => {
                self.alt(p, &[b"top", b"right", b"bottom", b"left", b"center"])
            }
            Pattern::LessMiscFunctionsAt6At0At7 | Pattern::GradientFunctionsAt1At0At6 => {
                self.alt(p, &[b"at", b"circle", b"ellipse"])
            }
            Pattern::GradientFunctionsAt1At0At7 => self.alt(p, keywords::RADIAL_POSITIONS),
            Pattern::GradientFunctionsAt0At0At8 => {
                self.alt(p, &[b"top", b"right", b"bottom", b"left"])
            }
            Pattern::FilterFunctionsAt1 => self.func(p, &[b"blur"]),
            Pattern::FilterFunctionsAt2 => self.func(p, keywords::FILTER_FUNCTIONS),
            Pattern::FilterFunctionsAt3 => self.func(p, &[b"drop-shadow"]),
            Pattern::FilterFunctionsAt4 => self.func(p, &[b"hue-rotate"]),
            Pattern::LessColorOperationFunctionsAt2At0At3 => {
                self.keyword_out_of_line(p, b"relative")
            }
            Pattern::SelectorsAt0 => self.custom_element(p),
            Pattern::SelectorsAt1 => self.table_word(p, words::TAG_NAMES),
            Pattern::SelectorsAt2 => self.group_lit(p, b"."),
            Pattern::SelectorsAt2End | Pattern::SelectorsAt3End | Pattern::SelectorsAt4End => {
                self.name_ends(p)
            }
            Pattern::SelectorsAt3 => self.group_lit(p, b"#"),
            Pattern::SelectorsAt4 => self.group_lit(p, b"&"),
            Pattern::PseudoSelectorsAt0 => self.pseudo_func(p, &[b"dir"]),
            Pattern::PseudoSelectorsAt0At0At0 => self.first_of(p, &[b"ltr", b"rtl"]),
            Pattern::PseudoSelectorsAt1 => self.pseudo_func(p, &[b"lang"]),
            Pattern::PseudoSelectorsAt2 => self.pseudo_func(p, &[b"not"]),
            Pattern::PseudoSelectorsAt3 => self.pseudo_func(p, keywords::NTH_PSEUDOS),
            Pattern::PseudoSelectorsAt3At0At0 => self.alt(p, &[b"even", b"odd"]),
            Pattern::PseudoSelectorsAt3At0At1 => self.an_plus_b(p),
            Pattern::PseudoSelectorsAt4 => self.pseudo_func(p, keywords::SELECTOR_PSEUDOS),
            Pattern::PseudoSelectorsAt5 => self.pseudo_class(p),
            Pattern::PseudoSelectorsAt6 => {
                self.pseudo_element_func(p, &[b"highlight", b"part", b"state"])
            }
            Pattern::PseudoSelectorsAt6At0At0
            | Pattern::RuleListBodyAt5At12At0At3
            | Pattern::AtContainerAt0At0At3 => self.dashes_or_name(p),
            Pattern::PseudoSelectorsAt7 => self.pseudo_element_func(p, &[b"slotted"]),
            Pattern::PseudoSelectorsAt8 => self.pseudo_element(p),
            Pattern::PseudoSelectorsAt9 => self.vendor_pseudo(p),
            Pattern::LessExtend => self.pseudo_func(p, &[b"extend"]),
            Pattern::LessExtendAt0At0 => self.keyword_out_of_line(p, b"all"),
            Pattern::SelectorsAt7 => self.combinator(p),
            Pattern::SelectorsAt8 => self.combinator_run(p),
            Pattern::SelectorsAt9 => self.lit(p, b"/deep/"),
            Pattern::SelectorsAt10 => self.lit(p, b"["),
            Pattern::SelectorsAt10End | Pattern::SelectorsAt10At3At4 => self.lit(p, b"]"),
            Pattern::SelectorsAt10At3 => self.attribute_operator(p),
            Pattern::SelectorsAt10At3End => self.attribute_value_end(p),
            Pattern::SelectorsAt10At3At1 => self.unquoted_char(p, b"[]"),
            Pattern::SelectorsAt10At3At3 => self.attribute_flag(p),
            Pattern::SelectorsAt12 => self.lit(p, b"*"),
            Pattern::LessMixinGuardsAt0At0At1 => self.default_call(p),
            Pattern::LessNamespaceAccessorsAt1 => self.group_lit(p, b"("),
            Pattern::LessNamespaceAccessorsAt1End => self.group_lit(p, b")"),
            Pattern::LessVariableAssignmentAt0 => self.variable_name(p),
            Pattern::LessVariableAssignmentAt0End => self.assignment_end(p),
            Pattern::LessVariableAssignmentAt0At0
            | Pattern::RuleListBodyAt5At5At0
            | Pattern::RuleListBodyAt5At9At0
            | Pattern::RuleListBodyAt5At10At0
            | Pattern::RuleListBodyAt5At11At0 => self.merge_colon_blanks(p),
            Pattern::PropertyListAt0 | Pattern::AtContainerAt0End => {
                (self.at(p) == b'{').then_some(p)
            }
            Pattern::PropertyListAt0End => self.lit(p, b"}"),
            Pattern::RuleListAt0 => self.lit(p, b"{"),
            Pattern::RuleListAt0End => self.rule_list_end(p),
            Pattern::RuleListAt0At0
            | Pattern::RuleListBodyAt5At1End
            | Pattern::RuleListBodyAt5At3End
            | Pattern::RuleListBodyAt5At5End
            | Pattern::RuleListBodyAt5At6End
            | Pattern::RuleListBodyAt5At7End
            | Pattern::RuleListBodyAt5At8End
            | Pattern::RuleListBodyAt5At9End
            | Pattern::RuleListBodyAt5At10End
            | Pattern::RuleListBodyAt5At11End
            | Pattern::RuleListBodyAt5At12End
            | Pattern::RuleListBodyAt6End => self.semicolon_or_close(p, Spaces::Before),
            Pattern::AtCharset => self.at_rule_word(p, b"charset"),
            Pattern::AtCharsetEnd => self.semicolon_or_eol_ahead(p),
            Pattern::AtContainer => self.at_rule_ahead(p, b"container", Tail::Any),
            Pattern::AtContainerEnd
            | Pattern::AtCounterStyleEnd
            | Pattern::AtFontFaceEnd
            | Pattern::AtMediaEnd
            | Pattern::AtKeyframesEnd => self.spaced_lit(p, b'}'),
            Pattern::AtContainerAt0 => self.at_keyword(p, b"container"),
            Pattern::AtContainerAt0At0 | Pattern::MediaQueryList | Pattern::AtKeyframesAt1 => {
                self.spaces_before_other(p)
            }
            Pattern::AtContainerAt0At0End | Pattern::MediaQueryListEnd => {
                self.spaces_then(p, b";{")
            }
            Pattern::AtContainerAt0At0At0 => self.alt(p, &[b"not", b"and", b"or"]),
            Pattern::AtContainerAt0At0At1At0 => self.alt_capture(p, keywords::CONTAINER_FEATURES),
            Pattern::AtContainerAt0At0At1At1 => self.comparison(p),
            Pattern::AtContainerAt0At0At1At2 => self.lit(p, b":"),
            Pattern::AtContainerAt0At0At1At3 => self.first_of(p, &[b"portrait", b"landscape"]),
            Pattern::AtContainerAt0At0At1At5 => self.lit(p, b"/"),
            Pattern::StyleFunction => self.func(p, &[b"style"]),
            Pattern::AtCounterStyle => self.at_counter_style(p),
            Pattern::AtCustomMedia => self.at_rule_ahead(p, b"custom-media", Tail::Boundary),
            Pattern::AtCustomMediaEnd | Pattern::AtImportAt2End => self.spaces_then(p, b";"),
            Pattern::AtCustomMediaAt0 => self.through_semicolon(p),
            Pattern::AtCustomMediaAt1 => self.spaced_at_keyword(p, b"custom-media"),
            Pattern::MediaQuery => self.media_query(p),
            Pattern::MediaQueryAt2 => self.media_feature_open(p),
            Pattern::MediaQueryAt2At0 => self.media_feature_name(p),
            Pattern::MediaQueryAt2At0End => self.feature_name_end(p),
            Pattern::MediaQueryAt2At1 => self.feature_keyword(p),
            Pattern::MediaQueryAt2At2 => self.ratio(p),
            Pattern::AtFontFace => self.at_font_face(p),
            Pattern::AtMedia => self.at_rule_ahead(p, b"media", Tail::Boundary),
            Pattern::AtMediaAt0 => self.spaced_at_keyword(p, b"media"),
            Pattern::AtMediaAt0End | Pattern::AtSupportsAt0End | Pattern::AtKeyframesAt1End => {
                self.spaces_then(p, b"{")
            }
            Pattern::AtMediaAt1
            | Pattern::AtKeyframesAt0
            | Pattern::AtSupportsAt1
            | Pattern::AtContainerAt1
            | Pattern::LessNamespaceAccessorsAt0At3 => self.spaced_lit(p, b'{'),
            Pattern::AtMediaAt1End
            | Pattern::AtKeyframesAt0End
            | Pattern::AtSupportsAt1End
            | Pattern::AtContainerAt1End
            | Pattern::LessNamespaceAccessorsAt0At3End => (self.at(p) == b'}').then_some(p),
            Pattern::AtImport => self.at_rule_word(p, b"import"),
            Pattern::AtImportEnd | Pattern::AtNamespaceEnd => self.lit(p, b";"),
            Pattern::AtImportAt2 => self.after_import_url(p),
            Pattern::AtImportAt3At0 => self.first_of(p, keywords::IMPORT_OPTIONS),
            Pattern::AtKeyframes => self.at_keyframes(p),
            Pattern::AtKeyframesAt0At0 => self.keyframe_selector(p),
            Pattern::LessNamespaceAccessorsAt2 => self.semicolon_or_close(p, Spaces::None),
            Pattern::AtNamespace => self.at_namespace(p),
            Pattern::AtPage => self.at_page(p),
            Pattern::AtSupports => self.at_rule_ahead(p, b"supports", Tail::Boundary),
            Pattern::AtSupportsEnd => self.group_lit(p, b"}"),
            Pattern::AtSupportsAt0 => self.spaced_at_keyword(p, b"supports"),
            Pattern::AtSupportsOperators => self.alt(p, &[b"and", b"or", b"not"]),
            Pattern::RuleListBodyAt4 => self.interpolated_property_ahead(p),
            Pattern::RuleListBodyAt4End
            | Pattern::RuleListBodyAt4At1End
            | Pattern::RuleListBodyAt5At1At0End
            | Pattern::RuleListBodyAt5At3At0End
            | Pattern::RuleListBodyAt5At6At0End
            | Pattern::RuleListBodyAt5At7At0End
            | Pattern::RuleListBodyAt5At8At0End
            | Pattern::RuleListBodyAt5At12At0End => self.semicolon_or_close_ahead(p),
            Pattern::RuleListBodyAt4At0 => self.not_colon_or_space(p),
            Pattern::RuleListBodyAt4At0End => self.merge_colon_ahead(p),
            Pattern::RuleListBodyAt4At1
            | Pattern::RuleListBodyAt5At1At0
            | Pattern::RuleListBodyAt5At3At0
            | Pattern::RuleListBodyAt5At6At0
            | Pattern::RuleListBodyAt5At7At0
            | Pattern::RuleListBodyAt5At8At0
            | Pattern::RuleListBodyAt5At12At0 => self.merge_colon(p),
            Pattern::RuleListBodyAt5 => matches!(self.at(p), b'-' | b'a'..=b'z').then_some(p),
            Pattern::RuleListBodyAt5End => {
                (self.at_eol(p) || !matches!(self.at(p), b'-' | b'a'..=b'z')).then_some(p)
            }
            Pattern::RuleListBodyAt5At1 => self.vendor_property(p),
            Pattern::RuleListBodyAt5At1At0At1 => self.dash_word_run(p),
            Pattern::RuleListBodyAt5At3 => self.border_radius(p),
            Pattern::RuleListBodyAt5At4 => self.var_property(p),
            Pattern::RuleListBodyAt5At5 => self.font_property(p),
            Pattern::RuleListBodyAt5At5At2 => self.family_name(p),
            Pattern::RuleListBodyAt5At6 => self.keyword_out_of_line(p, b"animation-timeline"),
            Pattern::ScrollFunction => self.func_open(p, &[b"scroll"]),
            Pattern::ScrollFunctionAt0 => self.first_of(p, &[b"root", b"nearest", b"self"]),
            Pattern::ScrollFunctionAt1 => self.first_of(p, &[b"block", b"inline", b"x", b"y"]),
            Pattern::ViewFunction => self.func(p, &[b"view"]),
            Pattern::ViewFunctionAt0At0 => {
                self.first_of(p, &[b"block", b"inline", b"x", b"y", b"auto"])
            }
            Pattern::RuleListBodyAt5At7 => self.animation_property(p),
            Pattern::RuleListBodyAt5At7At0At6 => self.animation_name(p),
            Pattern::RuleListBodyAt5At8 => self.alt_capture(p, keywords::TRANSITION_PROPERTIES),
            Pattern::RuleListBodyAt5At9 => self.alt(p, &[b"backdrop-filter", b"filter"]),
            Pattern::RuleListBodyAt5At9At1 => {
                self.alt(p, &[b"inherit", b"initial", b"unset", b"none"])
            }
            Pattern::RuleListBodyAt5At10 => self.keyword_out_of_line(p, b"will-change"),
            Pattern::RuleListBodyAt5At10At1 => self.first_of(p, keywords::WILL_CHANGE_KEYWORDS),
            Pattern::RuleListBodyAt5At10At2 | Pattern::RuleListBodyAt5At11At1 => {
                self.name(p, Class::DashWordWide, Class::AlphaWide, Escape::Hex)
            }
            Pattern::RuleListBodyAt5At11 => {
                self.alt(p, &[b"counter-increment", b"counter-reset", b"counter-set"])
            }
            Pattern::RuleListBodyAt5At11At3 => {
                self.first_of(p, &[b"unset", b"initial", b"inherit", b"auto"])
            }
            Pattern::RuleListBodyAt5At12 => self.container_property(p),
            Pattern::RuleListBodyAt5At12At0At0 => self.keyword_out_of_line(p, b"default"),
            Pattern::RuleListBodyAt5At13 => self.table_word(p, words::PROPERTY_NAMES),
            Pattern::RuleListBodyAt5At14 => self.size_property(p),
            Pattern::SelectorAt0 => self.selector_ahead(p),
            Pattern::SelectorAt0End => self.selector_end(p),
            Pattern::RuleListBodyAt6 => self.merge_colon_word(p),
            Pattern::KeyframeName => self.keyframe_name(p),
        }
    }
}
