//! The end rule of each context.
//!
//! Each end is the grammar's end regular expression.
//! It is tried before the context's other rules at every position, as
//! `TextMate` does.
//! An end that is a lookahead closes the context without a token.

mod clauses;
mod declarations;

use declarations::TypeStart;

use super::declarations::DeclarationKeyword;
use super::lexer::Lexer;
use super::scope::S;
use super::state::Rule;

const BLOCK: S = S::PunctuationDefinitionBlock;
const ROUND: S = S::MetaBraceRound;

impl<const D: u8> Lexer<'_, D> {
    /// Closes the innermost context at `p` if its end rule matches there.
    ///
    /// One end tests for the grammar's misspelling of `satisfies`.
    /// A byte escape keeps the misspelling out of the source.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per context, in the order of the grammar"
    )]
    pub(crate) fn end(&mut self, rule: Rule, p: usize) -> Option<usize> {
        match rule {
            Rule::Top
            | Rule::Started
            | Rule::Script
            | Rule::Expression
            | Rule::ObjectMember
            | Rule::EntryObjectLiteral
            | Rule::EntryObjectBinding
            | Rule::EntryObjectBindingConst
            | Rule::EntryArrayBinding
            | Rule::EntryArrayBindingConst
            | Rule::EntryTypeParameters
            | Rule::EntryGenericAttribute
            | Rule::EntryTemplate => None,
            Rule::JsxExpressionNoAttributes => self
                .jsx_expression_no_attributes_ends(p)
                .then(|| self.close_here(p)),
            Rule::JsxNoAttributes => self.jsx_no_attributes_end(p),
            Rule::JsxExpressionTag => self.jsx_expression_tag_ends(p).then(|| self.close_here(p)),
            Rule::JsxTag => self.jsx_tag_end(p),
            Rule::JsxTagOpen | Rule::JsxAttributes => {
                self.jsx_open_ends(p).then(|| self.close_here(p))
            }
            Rule::JsxTagBody => self.starts(p, "</").then(|| self.close_here(p)),
            Rule::JsxEmbeddedExpression => self.end_char(p, b'}', S::PunctuationSectionEmbeddedEnd),
            Rule::JsxStringDouble => self.end_char(p, b'"', S::PunctuationDefinitionStringEnd),
            Rule::JsxStringSingle => self.end_char(p, b'\'', S::PunctuationDefinitionStringEnd),
            Rule::Block
            | Rule::ObjectLiteral
            | Rule::ClassBody
            | Rule::SwitchStatement
            | Rule::EnumBody
            | Rule::AssertClause
            | Rule::TypeObject
            | Rule::ImportBlock => self.end_char(p, b'}', BLOCK),
            Rule::ArrayLiteral | Rule::TypeTuple => self.end_char(p, b']', S::MetaBraceSquare),
            Rule::ArrayBinding
            | Rule::ArrayBindingConst
            | Rule::ParameterArrayBinding
            | Rule::ParameterArrayPattern => {
                self.end_char(p, b']', S::PunctuationDefinitionBindingPatternArray)
            }
            Rule::ObjectBinding
            | Rule::ObjectBindingConst
            | Rule::ParameterObjectBinding
            | Rule::ParameterObjectPattern => {
                self.end_char(p, b'}', S::PunctuationDefinitionBindingPatternObject)
            }
            Rule::ParenExpression
            | Rule::ForParen
            | Rule::SwitchExpression
            | Rule::IfParen
            | Rule::ParenArrowParameters
            | Rule::ObjectArrowParen
            | Rule::TypeParen
            | Rule::ImportEqualsExternal => self.end_char(p, b')', ROUND),
            Rule::Parameters => self.end_char(p, b')', S::PunctuationDefinitionParametersEnd),
            Rule::Cast => self.end_char(p, b'>', S::MetaBraceAngle),
            Rule::ArrowHead | Rule::ArrowReturn | Rule::PossibleArrowReturn => {
                self.arrow_end_at(p).then(|| self.close_here(p))
            }
            Rule::ArrowBody => self.arrow_body_end_at(p).then(|| self.close_here(p)),
            Rule::ArrowReturnObject
            | Rule::ClassDeclaration
            | Rule::EnumDeclaration
            | Rule::InterfaceDeclaration
            | Rule::LabelBlock
            | Rule::TypeFunctionReturnObject
            | Rule::ReturnObject
            | Rule::TypeOperatorObject
            | Rule::ForLoop
            | Rule::ObjectArrowGeneric
            | Rule::PossibleArrow
            | Rule::TypeConstructor
            | Rule::TypeFunction => {
                let want = if matches!(
                    rule,
                    Rule::ForLoop
                        | Rule::ObjectArrowGeneric
                        | Rule::PossibleArrow
                        | Rule::TypeConstructor
                        | Rule::TypeFunction
                ) {
                    ')'
                } else {
                    '}'
                };
                (self.prev_char(p) == Some(want)).then(|| self.close_here(p))
            }
            Rule::ObjectArrowOpen | Rule::TypeConstructorTypeParameters => {
                (self.prev_char(p) == Some('>')).then(|| self.close_here(p))
            }
            Rule::TypeConditional => (self.prev_char(p) == Some(':')).then(|| self.close_here(p)),
            Rule::JsDocBraces => {
                if self.byte(p) == b'}' {
                    return Some(self.close(p, p + 1, &[]));
                }
                self.starts(p, "*/").then(|| self.close_here(p))
            }
            Rule::JsDocBrackets => {
                if self.byte(p) == b']' {
                    return Some(self.close(p, p + 1, &[]));
                }
                self.starts(p, "*/").then(|| self.close_here(p))
            }
            Rule::ClassColon => self.class_colon_end(p).then(|| self.close_here(p)),
            Rule::Heritage => (self.byte(p) == b'{').then(|| self.close_here(p)),
            Rule::CommentDoc | Rule::CommentBlock => {
                if self.starts(p, "*/") {
                    return Some(self.close(p, p + 2, &[S::PunctuationDefinitionComment]));
                }
                None
            }
            Rule::ScriptBlockComment => {
                if self.starts(p, "*/") {
                    return Some(self.close(p, p + 2, &[S::PunctuationDefinitionComment]));
                }
                self.starts(p, "</script").then(|| self.close_here(p))
            }
            Rule::ScriptLineComment => {
                if p == self.len {
                    return Some(self.close(p, p + 1, &[]));
                }
                self.starts(p, "</script").then(|| self.close_here(p))
            }
            Rule::CommentLine | Rule::Directive => self.eol(p).then(|| self.close_here(p)),
            Rule::CommentLineNewline => Self::bol(p).then(|| self.close_here(p)),
            Rule::Return => self.statement_end(p).then(|| self.close_here(p)),
            Rule::SwitchBlock => (self.byte(p) == b'}').then(|| self.close_here(p)),
            Rule::CaseClause => (self.byte(p) == b':').then(|| self.close_here(p)),
            Rule::CaseBlock => {
                if self.byte(p) == b'}' {
                    return Some(self.close(p, p + 1, &[S::MetaBlock, BLOCK]));
                }
                None
            }
            Rule::IfOuter => {
                (matches!(self.byte(p), b';' | b'}') || self.eol(p)).then(|| self.close_here(p))
            }
            Rule::Decorator => self.space_at(p).then(|| self.close_here(p)),
            Rule::ObjectBindingVariable
            | Rule::ArrayBindingVariable
            | Rule::ObjectBindingVariableConst
            | Rule::ArrayBindingVariableConst => (self.eol(p)
                || Self::bol(p)
                || matches!(self.byte(p), b',' | b';' | b'=' | b'}')
                || self.of_in_ahead(p))
            .then(|| self.close_here(p)),
            Rule::DirectiveTag => {
                if self.starts(p, "/>") {
                    return Some(self.close(p, p + 2, &[S::PunctuationDefinitionTagDirective]));
                }
                None
            }
            Rule::JsDocExample => {
                (self.byte(p) == b'@' || self.starts(p, "*/")).then(|| self.close_here(p))
            }
            Rule::JsDocCaption => {
                if self.starts(p, "</caption>") {
                    let tag = S::EntityNameTagInlineJsdoc;
                    self.flush(p);
                    self.pop();
                    self.capture(
                        Rule::Top,
                        p,
                        p + 2,
                        &[tag, S::PunctuationDefinitionBracketAngleBeginJsdoc],
                    );
                    self.capture(Rule::Top, p + 2, p + 9, &[tag]);
                    self.capture(
                        Rule::Top,
                        p + 9,
                        p + 10,
                        &[tag, S::PunctuationDefinitionBracketAngleEndJsdoc],
                    );
                    return Some(p + 10);
                }
                self.starts(p, "*/").then(|| self.close_here(p))
            }
            Rule::JsDocTypeTag
            | Rule::JsDocParamTag
            | Rule::JsDocTypedefTag
            | Rule::JsDocReturnTag => self.doc_type_tag_end(p).then(|| self.close_here(p)),
            Rule::JsDocDefaultQuote => {
                if u32::from(self.byte(p)) == self.carried() && p < self.len {
                    return Some(self.close(
                        p,
                        p + 1,
                        &[
                            S::VariableOtherJsdoc,
                            S::PunctuationDefinitionStringEndJsdoc,
                        ],
                    ));
                }
                (self.eol(p) || self.starts(p, "*/")).then(|| self.close_here(p))
            }
            Rule::JsDocInlineLink => {
                if self.byte(p) == b'}' {
                    return Some(self.close(
                        p,
                        p + 1,
                        &[S::PunctuationDefinitionBracketCurlyEndJsdoc],
                    ));
                }
                self.starts(p, "*/").then(|| self.close_here(p))
            }
            Rule::JsDocType => {
                if self.byte(p) == b'}' {
                    let e = self.close(
                        p,
                        p + 1,
                        &[
                            S::EntityNameTypeInstanceJsdoc,
                            S::PunctuationDefinitionBracketCurlyEndJsdoc,
                        ],
                    );
                    let j = self.ws(e);
                    self.flush(j.min(self.len));
                    return Some(j);
                }
                self.starts(p, "*/").then(|| self.close_here(p))
            }
            Rule::EnumMember | Rule::EnumKey => {
                (matches!(self.byte(p), b',' | b'}') || self.eol(p)).then(|| self.close_here(p))
            }
            Rule::ExportDefault | Rule::Export => self.export_end(p).then(|| self.close_here(p)),
            Rule::Field => self.field_end(p).then(|| self.close_here(p)),
            Rule::CallOuter => {
                (self.prev_char(p) == Some(')') && !self.call_ahead(p)).then(|| self.close_here(p))
            }
            Rule::CallTarget => self.call_rest(p).then(|| self.close_here(p)),
            Rule::Call2Outer => (self.prev_char(p) == Some('>') && !self.call_open_ahead(p))
                .then(|| self.close_here(p)),
            Rule::Call2Target => self.open_generic_at(p).then(|| self.close_here(p)),
            Rule::FunctionDeclaration => (self.byte(p) == b';'
                || self.blank_line_at(p)
                || self.statement_start_at(p)
                || self.prev_char(p) == Some('}'))
            .then(|| self.close_here(p)),
            Rule::FunctionExpression => {
                (self.byte(p) == b';' || self.prev_char(p) == Some('}')).then(|| self.close_here(p))
            }
            Rule::Import => (!self.word_before_text(p, "import")
                && (self.byte(p) == b';' || self.eol(p) || Self::bol(p)))
            .then(|| self.close_here(p)),
            Rule::ImportFrom => {
                if self.starts(p, "from") && self.boundary(p) && self.boundary(p + "from".len()) {
                    return Some(self.close(p, p + "from".len(), &[S::KeywordControlFrom]));
                }
                None
            }
            Rule::ImportEqualsInternal => {
                (self.byte(p) == b';' || self.eol(p) || Self::bol(p)).then(|| self.close_here(p))
            }
            Rule::Indexer | Rule::IndexerMapped => self.end_indexer(rule, p),
            Rule::InstanceOf => self.instanceof_end(p).then(|| self.close_here(p)),
            Rule::NewExpression => self.new_end(p).then(|| self.close_here(p)),
            Rule::Method => (matches!(self.byte(p), b',' | b';' | b'}')
                || self.eol(p)
                || self.prev_char(p) == Some('}'))
            .then(|| self.close_here(p)),
            Rule::YieldComment => self.end_char(p, b'*', S::KeywordGeneratorAsterisk),
            Rule::MethodName | Rule::ObjectMethodNested => {
                (matches!(self.byte(p), b'(' | b'<')).then(|| self.close_here(p))
            }
            Rule::ObjectMethod | Rule::ObjectMethodAfterKey => {
                (matches!(self.byte(p), b',' | b';' | b'}') || self.prev_char(p) == Some('}'))
                    .then(|| self.close_here(p))
            }
            Rule::NamespaceDeclaration => (self.prev_char(p) == Some('}')
                || self.byte(p) == b';'
                || self.blank_line_at(p)
                || self.statement_start_at(p))
            .then(|| self.close_here(p)),
            Rule::ObjectBindingElement
            | Rule::ObjectBindingElementConst
            | Rule::ParameterObjectElement
            | Rule::ObjectSpread => {
                (matches!(self.byte(p), b',' | b'}')).then(|| self.close_here(p))
            }
            Rule::ObjectPropertyValue => {
                (matches!(self.byte(p), b',' | b'}')).then(|| self.close_here(p))
            }
            Rule::ObjectBindingProperty => self.end_char(p, b':', S::PunctuationDestructuring),
            Rule::ObjectKeyBracket => (self.byte(p) == b':'
                || (self.prev_char(p) == Some(']')
                    && matches!(self.byte(self.ws(p)), b'(' | b'<')))
            .then(|| self.close_here(p)),
            Rule::ObjectKeyString => (self.byte(p) == b':'
                || (matches!(self.prev_char(p), Some('"' | '\'' | '`'))
                    && self.key_string_tail(p)))
            .then(|| self.close_here(p)),
            Rule::ObjectKeyNumber => {
                let j = self.ws(p);
                let ok = self.byte(p) == b':'
                    || matches!(self.byte(j), b'(' | b',' | b'<' | b'}')
                    || (j > p && self.starts(j, "as"))
                    || self.starts(p, "satisi\x66ies");
                ok.then(|| self.close_here(p))
            }
            Rule::ObjectAs | Rule::AsType => self.as_type_end(rule, p).then(|| self.close_here(p)),
            Rule::ObjectInitializer => (matches!(self.byte(p), b',' | b'}')
                || self.eol(p)
                || self.starts(p, "//")
                || self.starts(p, "/*"))
            .then(|| self.close_here(p)),
            Rule::ParameterTypeAnnotation => (matches!(self.byte(p), b')' | b',')
                || (self.byte(p) == b'=' && self.byte(p + 1) != b'>'))
                .then(|| self.close_here(p)),
            Rule::Regex => self.end_regex(p),
            Rule::RegexGroup | Rule::RegexAssert => {
                self.end_char(p, b')', S::PunctuationDefinitionGroupRegexp)
            }
            Rule::RegexSet => self.end_char(p, b']', S::PunctuationDefinitionCharacterClassRegexp),
            Rule::ReturnType1 => (!matches!(self.prev_char(p), Some('&' | ':' | '|'))
                && (self.eol(p)
                    || Self::bol(p)
                    || matches!(self.byte(p), b',' | b';' | b'{' | b'}')
                    || self.starts(p, "//")))
            .then(|| self.close_here(p)),
            Rule::ReturnType2 => self.return_type2_end(p).then(|| self.close_here(p)),
            Rule::StringSingle => self.end_string(p, b'\''),
            Rule::StringDouble => self.end_string(p, b'"'),
            Rule::Template | Rule::TemplateType => {
                if self.byte(p) == b'`' {
                    return Some(self.close(
                        p,
                        p + 1,
                        &[S::StringTemplate, S::PunctuationDefinitionStringTemplateEnd],
                    ));
                }
                None
            }
            Rule::TemplateExpression | Rule::TemplateTypeExpression => {
                self.end_char(p, b'}', S::PunctuationDefinitionTemplateExpressionEnd)
            }
            Rule::TemplateCall | Rule::TemplateCall2 => {
                (self.byte(p) == b'`').then(|| self.close_here(p))
            }
            Rule::TemplateCallTarget => self.template_target_end(p).then(|| self.close_here(p)),
            Rule::Ternary => {
                let j = self.ws(p);
                if self.byte(j) == b':' {
                    return Some(self.close(j, j + 1, &[S::KeywordOperatorTernary]));
                }
                None
            }
            Rule::TypeAnnotation1 => self.type_annotation_close(p, TypeStart::SameLine),
            Rule::TypeAnnotation2 => self.type_annotation_close(p, TypeStart::NextLine),
            Rule::TypeArguments | Rule::TypeParameters => {
                self.end_char(p, b'>', S::PunctuationDefinitionTypeparametersEnd)
            }
            Rule::TypeNameArguments => (p < self.len && self.byte(p) == b'>').then(|| {
                self.close(
                    p,
                    p + 1,
                    &[
                        S::MetaTypeParameters,
                        S::PunctuationDefinitionTypeparametersEnd,
                    ],
                )
            }),
            Rule::TypeAlias | Rule::TypeAliasEquals => (matches!(self.byte(p), b';' | b'}')
                || self.blank_line_at(p)
                || self.statement_start_at(p))
            .then(|| self.close_here(p)),
            Rule::TypeConditionalQuestionMark => self.end_char(p, b':', S::KeywordOperatorTernary),
            Rule::TypeFunctionReturn1 => self
                .type_function_return_end(p, TypeStart::SameLine)
                .then(|| self.close_here(p)),
            Rule::TypeFunctionReturn2 => self
                .type_function_return_end(p, TypeStart::NextLine)
                .then(|| self.close_here(p)),
            Rule::TypeSpread => (matches!(self.byte(p), b',' | b';' | b'}')
                || self.eol(p)
                || self.prev_char(p) == Some('}'))
            .then(|| self.close_here(p)),
            Rule::TypeOperator => (!self.space_at(p) && p <= self.len && self.byte(p) != 0)
                .then(|| self.close_here(p)),
            Rule::Typeof => self.typeof_end(p).then(|| self.close_here(p)),
            Rule::VariableLet => self.end_variable(p, DeclarationKeyword::Let),
            Rule::VariableConst => self.end_variable(p, DeclarationKeyword::Const),
            Rule::VariableUsing => self.end_variable(p, DeclarationKeyword::Using),
            Rule::VariableKeyword => {
                (self.byte(p) != 0 && !self.space_at(p) && p < self.len).then(|| self.close_here(p))
            }
            Rule::VariableComma | Rule::VariableCommaConst | Rule::VariableCommaUsing => {
                self.end_variable_comma(p)
            }
            Rule::VariableSingle => (self.eol(p)
                || Self::bol(p)
                || matches!(self.byte(p), b',' | b';' | b'=' | b'}')
                || self.of_in_ahead(p)
                || self.blank_line_at(p)
                || self.statement_start_at(p))
            .then(|| self.close_here(p)),
            Rule::VariableInitializer1 => (self.eol(p)
                || Self::bol(p)
                || matches!(self.byte(p), b']' | b')' | b',' | b';' | b'}')
                || self.of_in_ahead(p))
            .then(|| self.close_here(p)),
            Rule::VariableInitializer2 => self
                .variable_initializer2_end(p)
                .then(|| self.close_here(p)),
        }
    }

    fn end_char(&mut self, p: usize, ch: u8, leaf: S) -> Option<usize> {
        (p < self.len && self.byte(p) == ch).then(|| self.close(p, p + 1, &[leaf]))
    }
}
