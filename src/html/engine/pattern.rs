//! Match patterns, match hits, runtime scope parts, and HTML document
//! variants.

use super::super::blade::Blade;
use super::super::erb::Erb;
use super::super::state::Rule;
#[cfg(feature = "lang-vue")]
use super::super::vue::VuePattern;

/// A piece of a scope name built at run time.
#[derive(Clone, Copy)]
pub(in crate::html) enum Part<'a> {
    Lit(&'a str),
    Name(u32),
}

/// What a match is: the begin of a rule, a match rule, an end, or the
/// injection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::html) enum Pattern {
    /// The end of the innermost rule.
    End,
    /// The injection: a `<` that no rule claims.
    Inject,
    /// A rule that opens without text, such as `\G` or `(?!\G)`.
    Zero(Rule),
    /// `<?xml`.
    Processing,
    /// `<!--`.
    Comment,
    /// `<!` before `DOCTYPE`.
    Doctype,
    /// `<![CDATA[`.
    Cdata,
    /// The blanks before a `<style>` element and the lookahead for it.
    StyleWrap,
    /// The blanks before a `<script>` element and the lookahead for it.
    ScriptWrap,
    /// A tag: `<`, the name, and the tag's class in `bits`.
    Tag,
    /// An element of an `svg` or `math` tree that opens a rule.
    Element,
    /// An element of an `svg` or `math` tree that is one match.
    ElementVoid,
    /// `<style`.
    StyleTag,
    /// `<script`.
    ScriptTag,
    /// The `>` that ends a `<script>` start tag and opens its content.
    ScriptJs,
    /// An attribute's name.
    Attribute,
    /// `=` that opens an attribute's value.
    Equals,
    /// A quote that opens a string.
    Quote,
    /// The quote that opens a string of a doctype.
    DoctypeQuote,
    /// `//` in an event handler.
    JsLine,
    /// `/*` in an event handler.
    JsBlock,
    /// An entity with a name.
    EntityNamed,
    /// A decimal character reference.
    EntityDecimal,
    /// A hexadecimal character reference.
    EntityHexadecimal,
    /// An `&` that is followed by a name and a `;` that is not an entity.
    EntityAmbiguous,
    /// What the grammar cannot take as an attribute.
    AttributeIllegal,
    /// An unexpected `=`.
    EqualsIllegal,
    /// A character a comment may not hold.
    CommentIllegal,
    /// `DOCTYPE`.
    DoctypeKeyword,
    /// The other words of a doctype.
    DoctypeWord,
    /// An unquoted value.
    Unquoted,
    /// An unquoted value of a `style` attribute.
    UnquotedCss,
    /// An unquoted value of an event handler.
    UnquotedJs,
    /// JavaScript text in a quoted value of an event handler.
    JsText,
    /// A pattern of ERB's injection, or of the rules that wrap a comment or
    /// code that its line does not close.
    Erb(Erb),
    /// ERB: `(#).*?(?=-?%>)` in code, a comment up to the code's end.
    ErbHash,
    /// A pattern of Vue's rules.
    #[cfg(feature = "lang-vue")]
    Vue(VuePattern),
    /// A pattern of Blade's injection or of Blade's rules that opens a rule.
    Blade(Blade),
    /// A pattern of Blade's injection or of Blade's rules that opens none.
    BladeMatch(Blade),
}

/// The grammar a document is lexed with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::html) enum Document {
    /// HTML.
    Html,
    /// HTML embedded in a document whose grammar compiles html-derivative's
    /// rules before HTML's, such as Markdown.
    ///
    /// It is HTML, except for the grammar's rule for invalid tags.
    /// Compiled through html-derivative, that rule's attributes resolve to
    /// HTML's list.
    /// Compiled through HTML, they resolve to MathML's.
    DerivativeFirst,
    /// html-derivative: HTML plus a rule of its own for the tags no other
    /// rule takes, which Vue's templates use.
    #[cfg_attr(
        not(feature = "lang-html-derivative"),
        expect(dead_code, reason = "only the html-derivative language lexes it")
    )]
    Derivative,
    /// ERB: HTML with ERB's injection instead of the HTML grammar's.
    #[cfg_attr(
        not(feature = "lang-erb"),
        expect(dead_code, reason = "only the ERB language lexes ERB")
    )]
    Erb,
    /// Vue: a single-file component, whose template is html-derivative with
    /// Vue's own tag rules. No injection applies.
    #[cfg_attr(
        not(feature = "lang-vue"),
        expect(dead_code, reason = "only the Vue language lexes Vue")
    )]
    Vue,
    /// Blade: html-derivative with Blade's injection instead of the
    /// grammar's.
    #[cfg_attr(
        not(feature = "lang-blade"),
        expect(dead_code, reason = "only the Blade language lexes Blade")
    )]
    Blade,
}

impl Document {
    /// The document when a grammar that compiles html-derivative first
    /// embeds it.
    /// Markdown has no ERB fence, and html-derivative and Vue already read
    /// HTML's attribute list for invalid tags.
    pub(super) fn derivative_first(self) -> Self {
        match self {
            Document::Html | Document::DerivativeFirst => Document::DerivativeFirst,
            Document::Derivative | Document::Erb | Document::Blade | Document::Vue => self,
        }
    }
}

/// A match: the bytes `start..end`, and the positions and bits that the
/// pattern's captures need.
#[derive(Clone, Copy, Debug)]
pub(in crate::html) struct Hit {
    pub(in crate::html) start: usize,
    pub(in crate::html) end: usize,
    pub(in crate::html) pattern: Pattern,
    /// Positions inside the match, by pattern.
    pub(in crate::html) at: [usize; 5],
    /// The bits the match carries, such as a tag's class.
    pub(in crate::html) bits: u32,
}

impl Hit {
    pub(in crate::html) fn new(pattern: Pattern, start: usize, end: usize) -> Hit {
        Hit {
            start,
            end,
            pattern,
            at: [0; 5],
            bits: 0,
        }
    }

    pub(in crate::html) fn with(mut self, at: [usize; 5], bits: u32) -> Hit {
        self.at = at;
        self.bits = bits;
        self
    }
}
