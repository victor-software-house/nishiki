//! The matchers for Nushell's grammar rules.
//!
//! Each matcher decides whether a [`Pattern`] matches at byte offset `p` and
//! returns the match end offset while recording capture groups via
//! [`Lexer::capture`].

mod builtins;
mod declarations;
mod expressions;
mod literals;

use super::{engine::Lexer, grammar::Pattern};
use crate::rules::Chars;

/// Whether `b` is an ASCII word byte or `-`.
pub(super) fn is_ascii_word_dash(b: u8) -> bool {
    b == b'-' || b == b'_' || b.is_ascii_alphanumeric()
}

impl Lexer<'_> {
    /// Whether `pattern` matches at `p`, and where its match ends.
    #[expect(clippy::too_many_lines, reason = "one arm per pattern of the grammar")]
    pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        match pattern {
            // Simple delimiters and single-token literals.
            Pattern::TypesAt0End | Pattern::TypesAt1End => self.lit(p, b">"),
            Pattern::FunctionEnd => self.prev_is(p, b'}').then_some(p),
            Pattern::FunctionParameters | Pattern::Table => self.lit(p, b"["),
            Pattern::FunctionParametersEnd
            | Pattern::BinaryEnd
            | Pattern::TableEnd
            | Pattern::FunctionMultipleInoutEnd => self.lit(p, b"]"),
            Pattern::FunctionParameterAt2 => {
                (self.at(p) == b'@' && matches!(self.at(p + 1), b'"' | b'\'')).then_some(p + 1)
            }
            Pattern::FunctionParameterAt2End => {
                (p > 0 && matches!(self.at(p - 1), b'"' | b'\'')).then_some(p)
            }
            Pattern::StringSingleQuote
            | Pattern::StringSingleQuoteEnd
            | Pattern::StringInterpolatedSingleEnd => self.lit(p, b"'"),
            Pattern::StringBacktick | Pattern::StringBacktickEnd => self.lit(p, b"`"),
            Pattern::StringDoubleQuote
            | Pattern::StringDoubleQuoteEnd
            | Pattern::StringInterpolatedDoubleEnd => self.lit(p, br#"""#),
            Pattern::StringInterpolatedDouble => self.lit(p, br#"$""#),
            Pattern::StringInterpolatedSingle => self.lit(p, b"$'"),
            Pattern::ParenExpression => self.lit(p, b"("),
            Pattern::ParenExpressionEnd => self.lit(p, b")"),
            Pattern::BracedExpression | Pattern::FunctionBody => self.lit(p, b"{"),
            Pattern::BracedExpressionEnd
            | Pattern::ModuleEnd
            | Pattern::ForLoopEnd
            | Pattern::FunctionBodyEnd => self.lit(p, b"}"),
            Pattern::BracedExpressionAt0End | Pattern::ExpressionAt3 => self.lit(p, b"|"),
            Pattern::ExternEnd => self.prev_is(p, b']').then_some(p),
            Pattern::TableAt2 => self.lit(p, b","),
            Pattern::FunctionInoutAt1 => self.lit(p, b"->"),
            Pattern::Ranges => self
                .lit(p, b"..")
                .map(|end| end + usize::from(self.at(end) == b'<')),

            // Literals, strings, numbers, dates, binary, comments.
            Pattern::StringDoubleQuoteAt0 => {
                let end = self.word_end(p);
                (end > p).then_some(end)
            }
            Pattern::StringEscape => self.string_escape(p),
            Pattern::StringInterpolatedDoubleAt0 => {
                (self.at(p) == b'\\' && matches!(self.at(p + 1), b'(' | b')')).then_some(p + 2)
            }
            Pattern::StringRaw => self.string_raw(p),
            Pattern::StringRawEnd => self.string_raw_end(p),
            Pattern::StringBare => self.string_bare(p),
            Pattern::Comment => self.comment(p),
            Pattern::Binary => self.binary_begin(p),
            Pattern::BinaryAt0 => (self.at(p).is_ascii_hexdigit()
                && self.at(p + 1).is_ascii_hexdigit())
            .then_some(p + 2),
            Pattern::Datetime => self.datetime(p),
            Pattern::Numbers => self.number(p),
            Pattern::NumbersHexa => self.number_radix(p, b'x', |b| b.is_ascii_hexdigit()),
            Pattern::NumbersOctal => self.number_radix(p, b'o', |b| matches!(b, b'0'..=b'7')),
            Pattern::NumbersBinary => self.number_radix(p, b'b', |b| matches!(b, b'0' | b'1')),

            // Declarations, types, functions, modules, loops, pre-commands.
            Pattern::TypesAt0 => self.type_container(p, b"list"),
            Pattern::TypesAt1 => self.type_container(p, b"record"),
            Pattern::TypesAt1At0 => self.record_type_field(p),
            Pattern::TypesAt2 => self.type_name(p),
            Pattern::DefineVariable => self.define_variable(p),
            Pattern::DefineAlias => self.define_alias(p),
            Pattern::Function => self.function_begin(p),
            Pattern::FunctionParameterAt0 => self.function_parameter_name(p),
            Pattern::FunctionParameterAt1 => self.function_parameter_type_begin(p),
            Pattern::FunctionParameterAt1End => self.function_parameter_type_end(p),
            Pattern::FunctionParameterAt3 => (self.at(p) == b'=').then(|| self.space_end(p + 1)),
            Pattern::FunctionParameterAt3End => self.function_parameter_default_end(p),
            Pattern::FunctionMultipleInout => self.function_multiple_inout(p),
            Pattern::FunctionMultipleInoutAt1 => self.function_multiple_inout_comma(p),
            Pattern::FunctionMultipleInoutAt2 => self.function_multiple_inout_arrow(p),
            Pattern::Extern => self.extern_begin(p),
            Pattern::Module => self.module_begin(p),
            Pattern::UseModuleAt0 => self.use_module_simple(p),
            Pattern::UseModuleAt1 => self.use_module_list_begin(p),
            Pattern::UseModuleAt1End | Pattern::UseModuleAt3End => self.use_module_list_end(p),
            Pattern::UseModuleAt1At0 | Pattern::UseModuleAt3At0 => self.use_module_list_entry(p),
            Pattern::Nested4At0 => self.use_path_namespace(p),
            Pattern::UseModuleAt2 => self.use_module_path(p),
            Pattern::UseModuleAt3 => self.use_module_path_list_begin(p),
            Pattern::UseModuleAt4 => self.use_module_bare(p),
            Pattern::ForLoop => self.for_loop(p),
            Pattern::PreCommand => self.pre_command(p),
            Pattern::PreCommandEnd => (self.space_at(p) > 0).then_some(p),

            // Expressions, operators, variables, records, commands.
            Pattern::OperatorsWord => self.operator_word(p),
            Pattern::OperatorsSymbols => self.operator_symbol(p),
            Pattern::ControlKeywords => self.control_keyword(p),
            Pattern::ConstantKeywords => self.word_in(p, &[b"true".as_slice(), b"false", b"null"]),
            Pattern::InternalVariables => self.internal_variable(p),
            Pattern::Nested2At1 => (self.at(p) == b'$' && p + 1 < self.lim()).then(|| self.lim()),
            Pattern::Variables => self.variables(p),
            Pattern::VariableFields => self.variable_fields(p),
            Pattern::Spread => self.spread(p),
            Pattern::Parameters => self.command_parameter(p),
            Pattern::BracedExpressionAt0 => self.closure_params_begin(p),
            Pattern::BracedExpressionAt1 => self.record_key_bare(p),
            Pattern::BracedExpressionAt2 => self.record_key_interp_double(p),
            Pattern::BracedExpressionAt3 => self.record_key_double(p),
            Pattern::BracedExpressionAt4 => self.record_key_interp_single(p),
            Pattern::BracedExpressionAt5 => self.record_key_single(p),
            Pattern::BracedExpressionAt1End
            | Pattern::BracedExpressionAt2End
            | Pattern::BracedExpressionAt3End
            | Pattern::BracedExpressionAt4End
            | Pattern::BracedExpressionAt5End => self.record_entry_end(p),
            Pattern::Command => self.command_begin(p),
            Pattern::CommandEnd => {
                (self.at_eol(p) || matches!(self.at(p), b')' | b';' | b'|' | b'}')).then_some(p)
            }
            Pattern::Nested6At1 => self.ansi_or_char_command(p),
            Pattern::Nested6At2 => self.builtin_command(p),
            Pattern::Nested6At3 => self.quoted_external_command(p),
            Pattern::Nested6At4 => self.bare_external_command(p),
        }
    }

    /// Whether the character immediately before `i` is a `\s` character.
    pub(super) fn space_before(&self, i: usize) -> bool {
        if i == 0 {
            return false;
        }
        let start = self.char_start_before(i);
        self.space_at(start) > 0
    }

    /// The end of the run of `[-\w]` characters starting at `i`.
    pub(super) fn word_dash_end(&self, mut i: usize) -> usize {
        let start = i;
        while i < self.lim() {
            let b = self.at(i);
            if b < 0x80 {
                if is_ascii_word_dash(b) {
                    i += 1;
                    continue;
                }
                break;
            }
            let Some(width) = self.word_at(i) else {
                break;
            };
            i += width;
        }
        self.spend(i - start);
        i
    }

    /// The end of the run of `[- \w]` characters starting at `i`.
    pub(super) fn word_dash_space_end(&self, mut i: usize) -> usize {
        let start = i;
        while i < self.lim() {
            let b = self.at(i);
            if b < 0x80 {
                if b == b' ' || is_ascii_word_dash(b) {
                    i += 1;
                    continue;
                }
                break;
            }
            let Some(width) = self.word_at(i) else {
                break;
            };
            i += width;
        }
        self.spend(i - start);
        i
    }

    /// Matches a quoted `[- \w]+` delimited by `quote` (`"` or `'` or `` ` ``).
    pub(super) fn quoted_word_dash_space(&self, p: usize, quote: u8) -> Option<usize> {
        if self.at(p) != quote {
            return None;
        }
        let end = self.word_dash_space_end(p + 1);
        (end > p + 1 && self.at(end) == quote).then_some(end + 1)
    }

    /// Matches `[-\w]+|"[- \w]+"|'[- \w]+'` at `p`.
    pub(super) fn ident_or_quoted(&self, p: usize) -> Option<usize> {
        match self.at(p) {
            b'"' => self.quoted_word_dash_space(p, b'"'),
            b'\'' => self.quoted_word_dash_space(p, b'\''),
            _ => {
                let end = self.word_dash_end(p);
                (end > p).then_some(end)
            }
        }
    }
}
