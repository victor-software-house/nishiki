//! The rules the lexer opens.
//! Each is a frame of the interned state.

use super::scope::S;
use crate::tag;

/// The high byte that marks a frame as one of the XML lexer's.
const TAG: u16 = tag::XML;

/// A begin/end rule of the grammar.
/// It can stay open at the end of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Rule {
    /// Outside every rule.
    Root,
    /// `<?name` up to `?>`.
    Instruction,
    /// `<!DOCTYPE name` up to `>`.
    Doctype,
    /// `[` of a doctype up to `]`.
    Subset,
    /// `<!ENTITY name` up to `>`.
    EntityDeclaration,
    /// `<!--` up to `-->`.
    Comment,
    /// A `--` inside a comment.
    /// The grammar gives it no end.
    CommentBad,
    /// `<%--`.
    /// The grammar gives it no end.
    CommentJsp,
    /// `<name` that closes right away as `></name>`.
    NoContent,
    /// `<name` and `</name` up to `>`.
    Tag,
    /// `<%@` up to `%>`.
    JspDirective,
    /// `<%` up to `%>`, around Java.
    Jsp,
    /// `<![CDATA[` up to `]]>`.
    Cdata,
    /// `"` up to the next `"`.
    Double,
    /// `'` up to the next `'`.
    Single,
}

impl Rule {
    /// The rules in code order.
    /// [`Rule::code`] numbers them.
    const ALL: [Self; 15] = [
        Self::Root,
        Self::Instruction,
        Self::Doctype,
        Self::Subset,
        Self::EntityDeclaration,
        Self::Comment,
        Self::CommentBad,
        Self::CommentJsp,
        Self::NoContent,
        Self::Tag,
        Self::JspDirective,
        Self::Jsp,
        Self::Cdata,
        Self::Double,
        Self::Single,
    ];

    /// The rule as a frame stores it: the XML tag in the high byte, the
    /// discriminant in the low one.
    #[expect(
        clippy::as_conversions,
        reason = "a fieldless `repr(u8)` enum has no `From` impl for its discriminant"
    )]
    pub(crate) const fn code(self) -> u16 {
        TAG | self as u16
    }

    /// The rule a frame's code names.
    /// It is [`Rule::Root`] for a code that is not the XML lexer's.
    pub(crate) fn from_code(code: u16) -> Self {
        if code & 0xff00 != TAG {
            return Self::Root;
        }
        Self::ALL
            .get(usize::from(code & 0xff))
            .copied()
            .unwrap_or(Self::Root)
    }

    /// The scope the rule adds to its begin, its content and its end.
    pub(crate) fn name(self) -> Option<S> {
        match self {
            Self::Instruction => Some(S::MetaPreprocessor),
            Self::Doctype => Some(S::MetaDoctype),
            Self::Subset => Some(S::MetaSubset),
            Self::Comment => Some(S::CommentBlock),
            Self::NoContent => Some(S::MetaNoContent),
            Self::Tag => Some(S::MetaTag),
            Self::JspDirective => Some(S::JavaProps),
            Self::Jsp => Some(S::JavaEmbedded),
            Self::Cdata => Some(S::Cdata),
            Self::Double => Some(S::StringDouble),
            Self::Single => Some(S::StringSingle),
            Self::Root | Self::EntityDeclaration | Self::CommentBad | Self::CommentJsp => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_codes_to_its_place_in_all() {
        for (index, rule) in Rule::ALL.iter().enumerate() {
            assert_eq!(usize::from(rule.code() & 0xff), index, "{rule:?}");
            assert_eq!(Rule::from_code(rule.code()), *rule);
        }
    }
}
