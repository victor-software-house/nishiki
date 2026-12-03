//! Tag, element, and attribute classifications packed into a frame's carried
//! bits.

/// The category the grammar sorts a tag into, which names its scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Category {
    Metadata,
    Structure,
    Inline,
    Object,
    Other,
}

impl Category {
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Category::Metadata => "metadata",
            Category::Structure => "structure",
            Category::Inline => "inline",
            Category::Object => "object",
            Category::Other => "other",
        }
    }

    const fn from_bits(bits: u32) -> Category {
        match bits {
            0 => Category::Metadata,
            1 => Category::Structure,
            2 => Category::Inline,
            3 => Category::Object,
            _ => Category::Other,
        }
    }

    #[expect(
        clippy::as_conversions,
        reason = "a fieldless `repr(u8)` enum has no `From` impl for its discriminant"
    )]
    const fn bits(self) -> u32 {
        self as u32
    }
}

/// The tag rule that matched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum TagRule {
    /// `<name`, ending at `>`.
    Start,
    /// `</name`, ending at `>`.
    End,
    /// `<name` of a tag without content, ending at `>` or `/>`.
    Void,
    /// `<name-name`, ending at `>` or `/>`.
    CustomStart,
    /// `</name-name`, ending at `>`.
    CustomEnd,
    /// A tag the grammar does not know, ending at `>`, `/>` or ` />`.
    Unrecognized,
    /// A tag that html-derivative's own rule takes, `(</?)(\w[^<>\s]*)`,
    /// ending as an unrecognized tag does.
    Derivative,
}

impl TagRule {
    #[expect(
        clippy::as_conversions,
        reason = "a fieldless `repr(u8)` enum has no `From` impl for its discriminant"
    )]
    const fn bits(self) -> u32 {
        self as u32
    }

    const fn from_bits(bits: u32) -> TagRule {
        match bits {
            0 => TagRule::Start,
            1 => TagRule::End,
            2 => TagRule::Void,
            3 => TagRule::CustomStart,
            4 => TagRule::CustomEnd,
            5 => TagRule::Unrecognized,
            _ => TagRule::Derivative,
        }
    }
}

/// How the grammar classes a tag: what a [`Rule::Tag`](super::Rule::Tag) frame
/// carries besides its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TagClass {
    pub(crate) category: Category,
    pub(crate) rule: TagRule,
}

impl TagClass {
    pub(crate) const fn bits(self) -> u32 {
        self.category.bits() | self.rule.bits() << 3
    }

    pub(crate) const fn from_bits(bits: u32) -> TagClass {
        TagClass {
            category: Category::from_bits(bits & 7),
            rule: TagRule::from_bits(bits >> 3 & 7),
        }
    }
}

/// The grammar of an element: `svg` or `math`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Namespace {
    Svg,
    Math,
}

impl Namespace {
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Namespace::Svg => "svg",
            Namespace::Math => "math",
        }
    }
}

/// How an element's tag is sorted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Flavor {
    /// A tag of the namespace's list.
    Known,
    /// An SVG tag that is deprecated.
    Deprecated,
    /// A tag the namespace does not list.
    Invalid,
}

/// How the grammar classes an element: what a
/// [`Rule::Element`](super::Rule::Element) or
/// [`Rule::ElementStart`](super::Rule::ElementStart) frame carries besides its
/// name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ElementClass {
    pub(crate) namespace: Namespace,
    pub(crate) category: Category,
    pub(crate) flavor: Flavor,
    /// The `svg` or `math` element itself, whose rule differs from its
    /// children's.
    pub(crate) root: bool,
}

impl ElementClass {
    #[expect(
        clippy::as_conversions,
        reason = "`From<bool>` is not callable in a `const fn`"
    )]
    pub(crate) const fn bits(self) -> u32 {
        let namespace = match self.namespace {
            Namespace::Svg => 0,
            Namespace::Math => 1,
        };
        let flavor = match self.flavor {
            Flavor::Known => 0,
            Flavor::Deprecated => 1,
            Flavor::Invalid => 2,
        };
        namespace | self.category.bits() << 1 | flavor << 4 | (self.root as u32) << 6
    }

    pub(crate) const fn from_bits(bits: u32) -> ElementClass {
        ElementClass {
            namespace: if bits & 1 == 0 {
                Namespace::Svg
            } else {
                Namespace::Math
            },
            category: Category::from_bits(bits >> 1 & 7),
            flavor: match bits >> 4 & 3 {
                0 => Flavor::Known,
                1 => Flavor::Deprecated,
                _ => Flavor::Invalid,
            },
            root: bits >> 6 & 1 == 1,
        }
    }
}

/// The attribute rule that matched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum AttributeRule {
    /// A name of the namespace's list.
    Known,
    /// `style`, whose value is CSS.
    Style,
    /// `on…`, whose value is JavaScript.
    Event,
    /// `data-…`.
    Data,
    /// `align`, `bgcolor` and `border`.
    Deprecated,
    /// Any other name.
    Unrecognized,
}

impl AttributeRule {
    #[expect(
        clippy::as_conversions,
        reason = "a fieldless `repr(u8)` enum has no `From` impl for its discriminant"
    )]
    pub(crate) const fn bits(self) -> u32 {
        self as u32
    }

    pub(crate) const fn from_bits(bits: u32) -> AttributeRule {
        match bits {
            0 => AttributeRule::Known,
            1 => AttributeRule::Style,
            2 => AttributeRule::Event,
            3 => AttributeRule::Data,
            4 => AttributeRule::Deprecated,
            _ => AttributeRule::Unrecognized,
        }
    }
}

/// Packs the bits a rule carries with the interned id of the name the
/// rule's scope is built from.
pub(crate) const fn pack(bits: u32, name: u32) -> u32 {
    bits | name << 8
}

/// The bits of a carried value made by [`pack`].
pub(crate) const fn carried_bits(carried: u32) -> u32 {
    carried & 0xff
}

/// The interned name of a carried value made by [`pack`].
pub(crate) const fn name(carried: u32) -> u32 {
    carried >> 8
}
