//! The contexts the YAML lexer opens.
//! Each is a frame of the interned state.

use super::scope::S;
use crate::tag;

/// The high byte that marks a frame as one of YAML's.
const TAG: u16 = tag::YAML;

crate::tag::frame_rules! {
    /// An open context.
    pub(crate) enum Rule: TAG {
        /// Outside every context.
        Top,
        /// A block scalar's lines.
        /// The carried value is their indentation, 0 until the first line fixes it.
        Block,
        /// A double-quoted scalar that continues on the next line.
        Double,
        /// A single-quoted scalar that continues on the next line.
        Single,
        /// `[` up to `]`.
        FlowSequence,
        /// `{` up to `}`.
        FlowMapping,
        /// A flow pair from its `:` up to the `,` or closing bracket.
        Pair,
        /// `? ` in a block mapping.
        Complex,
        /// `?` in a flow collection, up to the `,` or closing bracket.
        Explicit,
    }
}

impl Rule {
    /// The scopes the context adds to every token inside it.
    pub(crate) fn scopes(self) -> &'static [S] {
        match self {
            Self::Top => &[],
            Self::Block => &[S::StrBlock],
            Self::Double => &[S::StrDouble],
            Self::Single => &[S::StrSingle],
            Self::FlowSequence => &[S::MetaFlowSeq],
            Self::FlowMapping => &[S::MetaFlowMap],
            Self::Pair => &[S::MetaFlowPair, S::MetaFlowPairValue],
            Self::Complex => &[S::MetaBlockMap],
            Self::Explicit => &[S::MetaFlowPairExplicit],
        }
    }
}
