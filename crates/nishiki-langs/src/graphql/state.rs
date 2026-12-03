//! The rules the lexer opens.
//! Each is a frame of the interned state.

use super::scope::S;
use crate::scope::{Scopes, scopes};
use crate::tag;

/// The high byte that marks a frame as one of the GraphQL lexer's.
const TAG: u16 = tag::GRAPHQL;

crate::tag::frame_rules! {
    /// A begin/end rule of the grammar.
    /// It can stay open at the end of a line.
    pub(crate) enum Rule: TAG {
        /// Outside every rule.
        Root,
        /// `"""` up to the next `"""`.
        CommentTriple,
        /// `"` up to the next `"`.
        CommentSingle,
        /// `fragment A on B` up to the `}` that closes its selection set.
        Fragment,
        /// `directive @a` up to the next token.
        DirectiveDefinition,
        /// `on` and the locations of a directive definition.
        DirectiveLocations,
        /// `type`, `interface` and `input` with their name.
        TypeInterface,
        /// `implements` up to the `{` of the type.
        Implements,
        /// `enum A` up to the `}` of its values.
        Enum,
        /// The `{` of an enum up to its `}`.
        EnumBody,
        /// `schema` up to the `}` of its body.
        Schema,
        /// The `{` of a schema up to its `}`.
        SchemaBody,
        /// A field of a schema, up to the next one.
        SchemaField,
        /// `union A`.
        Union,
        /// The `=` and members of a union.
        UnionMembers,
        /// `@name`.
        Directive,
        /// `(` up to `)` after a field or directive.
        Arguments,
        /// One argument.
        Argument,
        /// A string value.
        String,
        /// A list value.
        List,
        /// An object value.
        Object,
        /// The `(` of variable definitions up to `)`.
        Variables,
        /// One variable definition.
        Variable,
        /// A list type `[T]`.
        TypeList,
        /// The `= default` of a variable.
        Default,
        /// `{` up to `}` of selections.
        Selection,
        /// `...Name`.
        Spread,
        /// `... on T` and `...`.
        InlineFragment,
        /// The `{` of a type up to its `}`.
        TypeObject,
        /// One field of a type.
        TypeField,
        /// `${` up to `}` in a selection set, around a JavaScript expression.
        Interpolation,
    }
}

impl Rule {
    /// The scopes the rule adds to its begin, its content and its end.
    pub(crate) fn name(self) -> Scopes<S> {
        match self {
            Self::CommentTriple | Self::CommentSingle => scopes![S::CommentLine],
            Self::Fragment => scopes![S::MetaFragment],
            Self::TypeInterface => scopes![S::MetaTypeInterface],
            Self::Enum => scopes![S::MetaEnum],
            Self::EnumBody | Self::TypeObject => scopes![S::MetaTypeObject],
            Self::Arguments => scopes![S::MetaArguments],
            Self::List => scopes![S::MetaList],
            Self::Object => scopes![S::MetaObject],
            Self::Variable => scopes![S::MetaVariables],
            Self::TypeList => scopes![S::MetaTypeList],
            Self::Selection => scopes![S::MetaSelection],
            Self::Interpolation => scopes![S::Interpolation],
            Self::Root
            | Self::DirectiveDefinition
            | Self::DirectiveLocations
            | Self::Implements
            | Self::Schema
            | Self::SchemaBody
            | Self::SchemaField
            | Self::Union
            | Self::UnionMembers
            | Self::Directive
            | Self::Argument
            | Self::String
            | Self::Variables
            | Self::Default
            | Self::Spread
            | Self::InlineFragment
            | Self::TypeField => S::NO_SCOPES,
        }
    }

    /// The scopes the rule adds to its content only, after its begin.
    pub(crate) fn content(self) -> Scopes<S> {
        if self == Self::String { scopes![S::StringDouble] } else { S::NO_SCOPES }
    }
}
