//! The matchers of code outside strings: statements, names, operators,
//! numbers, brackets and comments.

mod declarations;
mod expressions;
mod numbers;
mod statements;

use super::chars;
use crate::python::engine::Lexer;
use crate::python::grammar::CodePattern;
use crate::rules::Chars;

/// Whether a keyword argument's `=` may be the first of `==`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Equals {
    /// Any `=`, as a lambda's default value takes it.
    Any,
    /// An `=` that `(?!=)` does not see a second `=` after.
    NotDouble,
}

/// Which rule's end [`Lexer::member_access_end`] looks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Member {
    /// `member-access`.
    Access,
    /// `member-access-class`.
    Class,
}

impl Lexer<'_> {
    #[expect(clippy::too_many_lines, reason = "one arm per pattern, a table")]
    pub(super) fn code_matcher(&mut self, pattern: CodePattern, p: usize) -> Option<usize> {
        match pattern {
            CodePattern::ImportAt0 => self.import_from(p),
            CodePattern::ImportAt0End => (self.at_eol(p) || self.starts(p, b"import")).then_some(p),
            CodePattern::ImportAt0At0 => self.dots(p),
            CodePattern::ImportAt1 => self.keyword_import(p),
            CodePattern::CommentsAt0 => self.typehint_begin(p),
            CodePattern::CommentsAt0End => (self.at_eol(p) || self.at(p) == b'#').then_some(p),
            CodePattern::CommentsAt0At0 => self.typehint_ignore(p),
            CodePattern::CommentsAt0At1 => {
                if self.prev_is(p, b'.') {
                    return None;
                }
                self.word_in(p, statements::TYPEHINT_NAMES)
            }
            CodePattern::CommentsAt0At2 => self.typehint_punctuation(p),
            CodePattern::CommentsAt0At3 => self.ident_end(p),
            CodePattern::CommentsBase => self.hash(p),
            CodePattern::ImportAt1End | CodePattern::CommentsBaseEnd => self.at_eol(p).then_some(p),
            CodePattern::Codetags => {
                let end = self.word_in(p, statements::CODETAGS)?;
                self.capture(1, p, end);
                Some(end)
            }
            CodePattern::Backticks => (self.at(p) == b'`').then_some(p + 1),
            CodePattern::BackticksEnd => self.backtick_end(p),
            CodePattern::IllegalAnno => self.lit(p, b"->"),
            CodePattern::LiteralAt0 => self.word_in(
                p,
                &[b"Ellipsis", b"False", b"None", b"NotImplemented", b"True"],
            ),
            CodePattern::NumberFloat => self.number_float(p),
            CodePattern::NumberDec => self.number_dec(p),
            CodePattern::NumberHex => self.number_radix(p, b"Xx", |b| b.is_ascii_hexdigit()),
            CodePattern::NumberOct => self.number_radix(p, b"Oo", |b| matches!(b, b'0'..=b'7')),
            CodePattern::NumberBin => self.number_radix(p, b"Bb", |b| matches!(b, b'0' | b'1')),
            CodePattern::NumberLong => self.number_long(p),
            CodePattern::NumberAt6 => self.number_name(p),
            CodePattern::LambdaAt0 => self.lambda_member(p),
            CodePattern::LambdaAt1 => self.lambda_bare(p),
            CodePattern::LambdaAt2 => self.lambda_begin(p),
            CodePattern::LambdaAt2End => self.lambda_end(p),
            CodePattern::LambdaNestedIncomplete => self.lambda_incomplete(p, b"),:"),
            CodePattern::LambdaAt2At4 => self.lambda_parameter(p),
            CodePattern::LambdaParameterWithDefault => self.name_equals(p, Equals::Any),
            CodePattern::LambdaParameterWithDefaultEnd => self.lambda_default_end(p),
            CodePattern::Generator => self.keyword_zero(p, b"for"),
            CodePattern::GeneratorEnd => self.keyword_zero(p, b"in"),
            CodePattern::IllegalNames => self.illegal_names(p),
            CodePattern::IllegalOperatorAt0 => (self.starts(p, b"&&")
                || self.starts(p, b"||")
                || self.starts(p, b"--")
                || self.starts(p, b"++"))
            .then_some(p + 2),
            CodePattern::IllegalOperatorAt1 => matches!(self.at(p), b'$' | b'?').then_some(p + 1),
            CodePattern::IllegalOperatorAt2 => {
                (self.at(p) == b'!' && self.boundary(p + 1)).then_some(p + 1)
            }
            CodePattern::Operator => self.operator(p),
            CodePattern::CurlyBraces => (self.at(p) == b'{' && p < self.lim()).then_some(p + 1),
            CodePattern::List => (self.at(p) == b'[' && p < self.lim()).then_some(p + 1),
            CodePattern::RoundBraces => (self.at(p) == b'(' && p < self.lim()).then_some(p + 1),
            CodePattern::CurlyBracesEnd => (self.at(p) == b'}').then_some(p + 1),
            CodePattern::ListEnd => (self.at(p) == b']').then_some(p + 1),
            CodePattern::RoundBracesEnd => (self.at(p) == b')').then_some(p + 1),
            CodePattern::CurlyBracesAt0
            | CodePattern::ItemIndexAt0
            | CodePattern::PunctuationAt0 => (self.at(p) == b':').then_some(p + 1),
            CodePattern::PunctuationAt1 | CodePattern::ClassInheritanceAt1 => {
                (self.at(p) == b',').then_some(p + 1)
            }
            CodePattern::ItemAccessAt0 => self.item_access_begin(p),
            CodePattern::ItemAccessAt0End => self.char_capture(p, b']'),
            CodePattern::SpecialVariables => self.special_variables(p),
            CodePattern::BuiltinFunctionsAt0 => self.builtin(p, chars::FUNCTION),
            CodePattern::BuiltinFunctionsAt1 => self.builtin(p, chars::LEGACY),
            CodePattern::BuiltinTypes => self.builtin(p, chars::TYPE),
            CodePattern::BuiltinExceptions => self.builtin(p, chars::EXCEPTION),
            CodePattern::MagicFunctionNames => self.magic(p, chars::MAGIC_FUNCTION),
            CodePattern::MagicVariableNames => self.magic(p, chars::MAGIC_VARIABLE),
            CodePattern::SpecialNames => self.special_names(p),
            CodePattern::ItemNameAt3
            | CodePattern::FunctionNameAt1
            | CodePattern::ExpressionAt2
            | CodePattern::FExpressionAt2
            | CodePattern::MemberAccessAttribute
            | CodePattern::ClassNameAt2
            | CodePattern::FunctionDefNameAt2
            | CodePattern::InheritanceIdentifier => self.bounded_ident(p),
            CodePattern::ItemIndex => self.char_capture(p, b'['),
            CodePattern::ItemIndexEnd => (self.at(p) == b']').then_some(p),
            CodePattern::OddFunctionCall => self.odd_call_begin(p),
            CodePattern::OddFunctionCallEnd
            | CodePattern::FunctionCallEnd
            | CodePattern::CallWrapperInheritanceEnd
            | CodePattern::ClassInheritanceEnd
            | CodePattern::ParametersEnd => self.char_capture(p, b')'),
            CodePattern::FunctionCall | CodePattern::CallWrapperInheritance => self.call_begin(p),
            CodePattern::FunctionArgumentsEnd => self.arguments_end(p),
            CodePattern::FunctionArgumentsAt0 => self.char_capture(p, b','),
            CodePattern::FunctionArgumentsAt1 => self.argument_unpacking(p),
            CodePattern::LambdaIncomplete => self.lambda_incomplete(p, b"),"),
            CodePattern::FunctionArgumentsAt4 | CodePattern::ClassKwarg => {
                self.name_equals(p, Equals::NotDouble)
            }
            CodePattern::FunctionArgumentsAt5
            | CodePattern::ClassInheritanceAt2
            | CodePattern::AnnotatedParameterAt1 => self.equals_alone(p),
            CodePattern::FunctionArgumentsAt7 => self.close_open(p),
            CodePattern::IllegalObjectName => self.word_in(p, &[b"False", b"None", b"True"]),
            CodePattern::Ellipsis => self.lit(p, b"..."),
            CodePattern::LineContinuationAt0 => self.continuation_junk(p),
            CodePattern::LineContinuationAt1 => self.continuation_begin(p),
            CodePattern::LineContinuationAt1End => self.continuation_end(p),
            CodePattern::MemberAccess | CodePattern::MemberAccessClass => {
                self.member_access_begin(p)
            }
            CodePattern::MemberAccessEnd => self.member_access_end(p, Member::Access),
            CodePattern::MemberAccessClassEnd => self.member_access_end(p, Member::Class),
            CodePattern::ClassDeclarationAt0 => self.class_begin(p),
            CodePattern::ClassDeclarationAt0End => self.class_end(p),
            CodePattern::ReturnAnnotationEnd => self.colon_ahead(p),
            CodePattern::ClassInheritanceAt3 => self.word_in(p, &[b"metaclass"]),
            CodePattern::FunctionDeclaration => self.def_begin(p),
            CodePattern::FunctionDeclarationEnd => self.def_end(p),
            CodePattern::FunctionArguments
            | CodePattern::ClassInheritance
            | CodePattern::Parameters => self.char_capture(p, b'('),
            CodePattern::LambdaAt2At0 | CodePattern::ParametersAt0 => {
                (self.at(p) == b'/').then_some(p + 1)
            }
            CodePattern::LambdaAt2At1
            | CodePattern::ClassInheritanceAt0
            | CodePattern::ParametersAt1 => self.star_run(p),
            CodePattern::ParameterSpecial => self.parameter_special(p),
            CodePattern::ParametersAt6 => self.parameter_name(p),
            CodePattern::LooseDefault => self.char_capture(p, b'='),
            CodePattern::LooseDefaultEnd | CodePattern::AnnotatedParameterEnd => {
                self.parameter_end(p)
            }
            CodePattern::AnnotatedParameter => self.annotated_begin(p),
            CodePattern::ReturnAnnotation => self.arrow_begin(p),
            CodePattern::StatementKeywordAt0 => self.def_keyword(p),
            CodePattern::StatementKeywordAt1 => self.as_flow(p),
            CodePattern::ImportAt1At0 | CodePattern::StatementKeywordAt2 => self.as_keyword(p),
            CodePattern::StatementKeywordAt3 => self.statement_flow(p),
            CodePattern::StatementKeywordAt4 => self
                .word_in(p, &[b"global", b"nonlocal"])
                .filter(|_| !self.prev_is(p, b'.')),
            CodePattern::StatementKeywordAt5 => self
                .word_in(p, &[b"class"])
                .filter(|_| !self.prev_is(p, b'.')),
            CodePattern::StatementKeywordAt6 => self.case_match(p),
            CodePattern::AssignmentOperator => self.assignment_operator(p),
            CodePattern::Decorator => self.decorator_begin(p),
            CodePattern::DecoratorEnd => self.decorator_end(p),
            CodePattern::DecoratorNameAt2 => self.decorator_name(p),
            CodePattern::DecoratorNameAt4 => self.decorator_junk(p),
            CodePattern::SemicolonAt0 => {
                (self.at(p) == b';' && self.at_eol(p + 1)).then_some(p + 1)
            }
        }
    }

    /// A one-byte match of `byte` whose capture group 1 is that byte.
    fn char_capture(&mut self, p: usize, byte: u8) -> Option<usize> {
        if self.at(p) != byte || p >= self.lim() {
            return None;
        }
        self.capture(1, p, p + 1);
        Some(p + 1)
    }

    /// The regex `(#)`.
    fn hash(&mut self, p: usize) -> Option<usize> {
        self.char_capture(p, b'#')
    }

    /// The regex `\.+`.
    fn dots(&self, p: usize) -> Option<usize> {
        let end = self.skip(p, |b| b == b'.');
        (end > p).then_some(end)
    }

    /// The regex `(\*\*?)`.
    fn star_run(&self, p: usize) -> Option<usize> {
        if self.at(p) != b'*' || p >= self.lim() {
            return None;
        }
        Some(p + 1 + usize::from(self.at(p + 1) == b'*' && p + 1 < self.lim()))
    }

    /// The regex `=(?!=)`.
    fn equals_alone(&self, p: usize) -> Option<usize> {
        (self.at(p) == b'=' && p < self.lim() && self.at(p + 1) != b'=').then_some(p + 1)
    }
}
