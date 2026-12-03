//! The scope names the lexer emits, in Shiki's naming.
//!
//! The `typescript`, `javascript`, `jsx` and `tsx` grammars differ only in the
//! suffix of their names.
//! One table therefore contains the four spellings one after another.
//! A scope's number is its index plus a whole table's length for each dialect
//! before its own.

mod js;
mod jsx;
mod ts;
mod tsx;

use super::Dialect;
use crate::scope::{self, Scope};

macro_rules! scope_ids {
    ($($(#[cfg($($cfg:tt)*)])* $id:ident,)*) => {
        /// A scope name.
        /// The discriminant indexes the table of each dialect.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u16)]
        pub(crate) enum S {
            $($(#[cfg($($cfg)*)])* $id,)*
        }
    };
}

scope_ids! {
    Source,
    CaseClauseExpr,
    CastExpr,
    CommentBlockDocumentation,
    CommentBlock,
    CommentLineDoubleSlash,
    CommentLineShebang,
    CommentLineTripleSlashDirective,
    ConstantCharacterControlRegexp,
    ConstantCharacterEscapeBackslashRegexp,
    ConstantCharacterEscape,
    ConstantCharacterNumericRegexp,
    ConstantLanguageAccessTypeJsdoc,
    ConstantLanguageBooleanFalse,
    ConstantLanguageBooleanTrue,
    ConstantLanguageImportExportAll,
    ConstantLanguageInfinity,
    ConstantLanguageNan,
    ConstantLanguageNull,
    ConstantLanguageSymbolTypeJsdoc,
    ConstantLanguageUndefined,
    ConstantNumericBinary,
    ConstantNumericDecimal,
    ConstantNumericHex,
    ConstantNumericOctal,
    ConstantOtherCharacterClassRangeRegexp,
    ConstantOtherCharacterClassRegexp,
    ConstantOtherCharacterClassSetRegexp,
    ConstantOtherDescriptionJsdoc,
    ConstantOtherEmailLinkUnderlineJsdoc,
    EntityNameFunctionTaggedTemplate,
    EntityNameFunction,
    EntityNameLabel,
    EntityNameTagDirective,
    EntityNameTagInlineJsdoc,
    EntityNameTypeAlias,
    EntityNameTypeClass,
    EntityNameTypeEnum,
    EntityNameTypeInstanceJsdoc,
    EntityNameTypeInterface,
    EntityNameTypeModule,
    EntityNameType,
    EntityOtherAttributeNameDirective,
    EntityOtherInheritedClass,
    InvalidIllegalNewline,
    InvalidIllegalSyntaxJsdoc,
    KeywordControlAnchorRegexp,
    KeywordControlAs,
    KeywordControlAssert,
    KeywordControlConditional,
    KeywordControlDefault,
    KeywordControlExport,
    KeywordControlFlow,
    KeywordControlFrom,
    KeywordControlImport,
    KeywordControlIntrinsic,
    KeywordControlLoop,
    KeywordControlNew,
    KeywordControlRequire,
    KeywordControlSatisfies,
    KeywordControlSwitch,
    KeywordControlTrycatch,
    KeywordControl,
    KeywordControlType,
    KeywordControlWith,
    KeywordGeneratorAsterisk,
    KeywordOperatorArithmetic,
    KeywordOperatorAssignmentCompoundBitwise,
    KeywordOperatorAssignmentCompound,
    KeywordOperatorAssignmentJsdoc,
    KeywordOperatorAssignment,
    KeywordOperatorBitwiseShift,
    KeywordOperatorBitwise,
    KeywordOperatorComparison,
    KeywordOperatorControlJsdoc,
    KeywordOperatorDecrement,
    KeywordOperatorDefiniteassignment,
    KeywordOperatorExpressionDelete,
    KeywordOperatorExpressionExtends,
    KeywordOperatorExpressionImport,
    KeywordOperatorExpressionIn,
    KeywordOperatorExpressionInfer,
    KeywordOperatorExpressionInstanceof,
    KeywordOperatorExpressionIs,
    KeywordOperatorExpressionKeyof,
    KeywordOperatorExpressionOf,
    KeywordOperatorExpressionTypeof,
    KeywordOperatorExpressionVoid,
    KeywordOperatorIncrement,
    KeywordOperatorLogical,
    KeywordOperatorNegationRegexp,
    KeywordOperatorNew,
    KeywordOperatorOptional,
    KeywordOperatorOrRegexp,
    KeywordOperatorQuantifierRegexp,
    KeywordOperatorRelational,
    KeywordOperatorRest,
    KeywordOperatorSpread,
    KeywordOperatorTernary,
    KeywordOperatorTypeAnnotation,
    KeywordOperatorTypeAsserts,
    KeywordOperatorTypeModifier,
    KeywordOperatorType,
    KeywordOtherBackReferenceRegexp,
    KeywordOtherDebugger,
    KeywordOther,
    MetaArrayBindingPatternVariable,
    MetaArrayLiteral,
    MetaArrow,
    MetaAssertionLookAheadRegexp,
    MetaAssertionLookBehindRegexp,
    MetaAssertionNegativeLookAheadRegexp,
    MetaAssertionNegativeLookBehindRegexp,
    MetaBlock,
    MetaBraceAngle,
    MetaBraceRound,
    MetaBraceSquare,
    MetaClass,
    MetaDecorator,
    MetaDefinitionFunction,
    MetaDefinitionMethod,
    MetaDefinitionProperty,
    MetaDefinitionVariable,
    MetaDelimiterDecimalPeriod,
    MetaEmbeddedLine,
    MetaEnumDeclaration,
    MetaExampleJsdoc,
    MetaExportDefault,
    MetaExport,
    MetaFieldDeclaration,
    MetaFunctionCall,
    MetaFunctionExpression,
    MetaFunction,
    MetaGroupAssertionRegexp,
    MetaGroupRegexp,
    MetaImportEqualsExternal,
    MetaImportEqualsInternal,
    MetaImport,
    MetaIndexerDeclaration,
    MetaIndexerMappedtypeDeclaration,
    MetaInterface,
    MetaMethodDeclaration,
    MetaNamespaceDeclaration,
    MetaObjectBindingPatternVariable,
    MetaObjectLiteralKey,
    MetaObjectMember,
    MetaObjectType,
    MetaObjectliteral,
    MetaParameterObjectBindingPattern,
    MetaParameters,
    MetaParameterArrayBindingPattern,
    MetaReturnTypeArrow,
    MetaReturnType,
    MetaTag,
    MetaTemplateExpression,
    MetaTypeAnnotation,
    MetaTypeConstructor,
    MetaTypeDeclaration,
    MetaTypeFunctionReturn,
    MetaTypeFunction,
    MetaTypeInfer,
    MetaTypeParameters,
    MetaTypeParenCover,
    MetaTypeTuple,
    MetaVarSingleVariableExpr,
    MetaVarExpr,
    NewExpr,
    PunctuationAccessorOptional,
    PunctuationAccessor,
    PunctuationDecoratorInternaldeclaration,
    PunctuationDecorator,
    PunctuationDefinitionBindingPatternArray,
    PunctuationDefinitionBindingPatternObject,
    PunctuationDefinitionBlockTagJsdoc,
    PunctuationDefinitionBlock,
    PunctuationDefinitionBracketAngleBeginJsdoc,
    PunctuationDefinitionBracketAngleEndJsdoc,
    PunctuationDefinitionBracketCurlyBeginJsdoc,
    PunctuationDefinitionBracketCurlyEndJsdoc,
    PunctuationDefinitionBracketSquareBeginJsdoc,
    PunctuationDefinitionBracketSquareEndJsdoc,
    PunctuationDefinitionCharacterClassRegexp,
    PunctuationDefinitionComment,
    PunctuationDefinitionGroupAssertionRegexp,
    PunctuationDefinitionGroupNoCaptureRegexp,
    PunctuationDefinitionGroupRegexp,
    PunctuationDefinitionInlineTagJsdoc,
    PunctuationDefinitionOptionalValueBeginBracketSquareJsdoc,
    PunctuationDefinitionOptionalValueEndBracketSquareJsdoc,
    PunctuationDefinitionParametersBegin,
    PunctuationDefinitionParametersEnd,
    PunctuationDefinitionSectionCaseStatement,
    PunctuationDefinitionStringBeginJsdoc,
    PunctuationDefinitionStringBegin,
    PunctuationDefinitionStringEndJsdoc,
    PunctuationDefinitionStringEnd,
    PunctuationDefinitionStringTemplateBegin,
    PunctuationDefinitionStringTemplateEnd,
    PunctuationDefinitionTagDirective,
    PunctuationDefinitionTemplateExpressionBegin,
    PunctuationDefinitionTemplateExpressionEnd,
    PunctuationDefinitionTypeparametersBegin,
    PunctuationDefinitionTypeparametersEnd,
    PunctuationDestructuring,
    PunctuationSeparatorComma,
    PunctuationSeparatorKeyValue,
    PunctuationSeparatorLabel,
    PunctuationSeparatorParameter,
    PunctuationSeparatorPipeJsdoc,
    PunctuationTerminatorStatement,
    PunctuationWhitespaceCommentLeading,
    SourceEmbedded,
    StorageModifierAsync,
    StorageModifier,
    StorageTypeClassJsdoc,
    StorageTypeClass,
    StorageTypeEnum,
    StorageTypeFunctionArrow,
    StorageTypeFunction,
    StorageTypeInterface,
    StorageTypeInternaldeclaration,
    StorageTypeNamespace,
    StorageTypeNumericBigint,
    StorageTypeProperty,
    StorageType,
    StorageTypeType,
    StringQuotedAlias,
    StringQuotedDouble,
    StringQuotedSingle,
    StringRegexp,
    StringTemplate,
    SupportClassPromise,
    SupportClass,
    SupportTypeBuiltin,
    SupportTypeObjectModule,
    SupportTypePrimitive,
    SupportVariablePropertyImportmeta,
    SupportVariablePropertyTarget,
    SupportVariableProperty,
    SwitchBlockExpr,
    SwitchExpressionExpr,
    SwitchStatementExpr,
    VariableLanguageArguments,
    VariableLanguageSuper,
    VariableLanguageThis,
    VariableObjectProperty,
    VariableOtherConstantObjectProperty,
    VariableOtherConstantObject,
    VariableOtherConstantProperty,
    VariableOtherConstant,
    VariableOtherDescriptionJsdoc,
    VariableOtherEnummember,
    VariableOtherJsdoc,
    VariableOtherLinkUnderlineJsdoc,
    VariableOtherObjectProperty,
    VariableOtherObject,
    VariableOtherProperty,
    VariableOtherReadwriteAlias,
    VariableOtherReadwrite,
    VariableOtherRegexp,
    VariableParameter,
    ConstantCharacterEntity,
    EntityNameTagNamespace,
    EntityNameTag,
    EntityOtherAttributeNameNamespace,
    EntityOtherAttributeName,
    InvalidIllegalAttribute,
    MetaEmbeddedExpression,
    MetaJsxChildren,
    MetaTagAttributes,
    MetaTagWithoutAttributes,
    PunctuationDefinitionEntity,
    PunctuationDefinitionTagBegin,
    PunctuationDefinitionTagEnd,
    PunctuationSectionEmbeddedBegin,
    PunctuationSectionEmbeddedEnd,
    PunctuationSeparatorNamespace,
    SupportClassComponent,
    #[cfg(any(feature = "lang-svelte", feature = "_textmate"))]
    PunctuationDefinitionVariableSvelte,
}

/// The number of scope names a dialect has.
const COUNT_USIZE: usize = ts::NAMES.len();

/// The number of scope names a dialect has, as a `u16` offset.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "`u16::try_from` is not const; the table has a few hundred names"
)]
const COUNT: u16 = COUNT_USIZE as u16;

#[cfg(any(feature = "lang-svelte", feature = "_textmate"))]
const LAST: S = S::PunctuationDefinitionVariableSvelte;
#[cfg(not(any(feature = "lang-svelte", feature = "_textmate")))]
const LAST: S = S::SupportClassComponent;

#[expect(
    clippy::as_conversions,
    reason = "a fieldless `repr(u16)` enum has no `From` impl for its discriminant"
)]
const _: () = assert!(LAST as u16 + 1 == COUNT, "scope enum and tables differ");

impl S {
    /// The scope in `dialect`'s spelling, in the crate's shared numbering.
    #[expect(
        clippy::as_conversions,
        reason = "a fieldless `repr(u16)` enum has no `From` impl for its discriminant"
    )]
    pub(crate) const fn scope(self, dialect: Dialect) -> Scope {
        Scope::new(scope::TYPESCRIPT, self as u16 + COUNT * dialect.index())
    }
}

const TABLE: [&str; COUNT_USIZE * 4] = {
    let dialects = [ts::NAMES, js::NAMES, jsx::NAMES, tsx::NAMES];
    let mut table = [""; COUNT_USIZE * 4];
    let mut dialect = 0;
    while dialect < dialects.len() {
        let names = dialects[dialect];
        assert!(
            names.len() == COUNT_USIZE,
            "dialect scope table length differs"
        );
        let mut i = 0;
        while i < COUNT_USIZE {
            table[dialect * COUNT_USIZE + i] = names[i];
            i += 1;
        }
        dialect += 1;
    }
    table
};

/// The name of every scope of every dialect: `typescript`, then
/// `javascript`, then `jsx`, then `tsx`.
pub(crate) const NAMES: &[&str] = &TABLE;
