//! The syntax tree of a pattern, and the character classes in it.
//!
//! The tree is visible to the whole crate, and public through
//! `nishiki::unstable::regex`.
//! Code that reads a pattern outside the regex engine reads this tree, so
//! the crate has one parser.

mod class;
mod fold;
mod lean;
mod property;

pub(super) use fold::{Folds, insensitive_run, orbit, prune_repeated_folds};
pub(super) use lean::lean;
pub(super) use property::{builtin, is_word, property_named};

/// A position the engine can test without consuming text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// `^`: the start of the text, or after a newline that is not its end.
    LineStart,
    /// `$`: the end of the text, or before a newline.
    LineEnd,
    /// `\A`: the start of the document, where the caller marks it.
    TextStart,
    /// `\z`: the end of the text.
    TextEnd,
    /// `\Z`: the end of the text, or before a final newline.
    TextEndOrFinalNewline,
    /// `\G`: where the last match of the grammar ended.
    LastMatchEnd,
    /// `\b`.
    WordBoundary,
    /// `\B`.
    NotWordBoundary,
}

/// Whether letters match only in the case the pattern spells them.
/// Oniguruma's `(?i)` flag decides it.
/// Characters and classes take it in when the pattern parses.
/// A back-reference keeps it, because it compares two pieces of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    /// Only in the pattern's case.
    Sensitive,
    /// In any case.
    Insensitive,
}

/// Whether a set of characters matches its members or every other
/// character, as `\d` and `\D` differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Polarity {
    /// Its members.
    Positive,
    /// Every character but its members.
    Negated,
}

impl Polarity {
    /// The other polarity.
    pub(super) fn inverse(self) -> Self {
        match self {
            Self::Positive => Self::Negated,
            Self::Negated => Self::Positive,
        }
    }
}

/// How a repeat takes its iterations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Greediness {
    /// As many as it can, giving back on failure.
    Greedy,
    /// As few as it can, taking more on failure.
    Lazy,
    /// As many as it can, never giving back.
    Possessive,
}

/// One member of a class.
#[derive(Clone, Debug)]
pub enum Member {
    /// `a-z`, or a single character as `a-a`.
    Range(char, char),
    /// `\d`, `[:alpha:]` or `\p{Lu}`, negated or not.
    Property(Property, Polarity),
    /// A class inside a class.
    Nested(Class),
}

/// A character class: the intersection of unions of items, negated or not.
#[derive(Clone, Debug)]
pub struct Class {
    /// Whether the class matches every character outside its members.
    pub negated: bool,
    /// The sets the class intersects, each a union of its members.
    /// `[a-z&&[^aeiou]]` has two.
    pub unions: Vec<Vec<Member>>,
}

/// A named set of characters: ranges of code points, ascending.
#[derive(Clone, Copy, Debug)]
pub struct Property(&'static [(u32, u32)]);

/// A node of the tree.
#[derive(Clone, Debug)]
pub enum Node {
    /// Nothing: an empty pattern or alternative.
    Empty,
    /// A character.
    /// Under `(?i)`, the parser writes a character that folds with others as
    /// the class of its orbit.
    Char(char),
    /// `.`: any character.
    Any {
        /// Whether it matches a newline too, as the `m` flag sets.
        newline: bool,
    },
    /// A class.
    /// Under `(?i)`, the parser has already widened it to the orbits of its
    /// members.
    Class(Box<Class>),
    /// The nodes in order.
    Sequence(Vec<Self>),
    /// The nodes as alternatives, the first that matches taken.
    Alternation(Vec<Self>),
    /// The alternatives a case fold adds under `(?i)`, as [`Node::Alternation`]
    /// reads them.
    /// Each is compiled to a split that reads the next byte first.
    /// The split tries only the alternatives that can start with that byte.
    /// A fold therefore costs next to nothing where the text contains none.
    Folds(Vec<Self>),
    /// A node repeated between `min` and `max` times.
    Repeat {
        /// The node repeated.
        node: Box<Self>,
        /// The fewest times it matches.
        min: u32,
        /// The most times it matches, or none for no limit.
        max: Option<u32>,
        /// How it takes its iterations.
        greediness: Greediness,
    },
    /// A group: capturing when it has an index.
    Group {
        /// The capture group's number, counted from 1, when it captures.
        index: Option<usize>,
        /// The node inside the group.
        node: Box<Self>,
    },
    /// A lookahead or lookbehind.
    Lookaround {
        /// Whether it looks ahead of the position; otherwise behind it.
        ahead: bool,
        /// Whether it matches where `node` does not.
        negative: bool,
        /// The node it tests.
        node: Box<Self>,
    },
    /// `(?>..)`.
    Atomic(Box<Self>),
    /// `\1`, case-insensitive when the flag is set.
    BackReference(usize, Case),
    /// `\k<name>`.
    NamedBackReference(String, Case),
    /// `\g<1>`.
    Subroutine(usize),
    /// `\g<name>`.
    NamedSubroutine(String),
    /// An anchor.
    Anchor(Anchor),
}

impl Node {
    /// The fewest and the most characters a match of the node takes.
    ///
    /// The most is `None` when nothing bounds it.
    /// A repeat with no `max` takes no most, unless its node takes no
    /// character, and its fewest is its node's fewest times its `min`.
    /// A back-reference or a subexpression call takes no most, and a
    /// back-reference's fewest is 0.
    #[must_use]
    pub fn width(&self) -> (usize, Option<usize>) {
        match self {
            Self::Empty
            | Self::Anchor(_)
            | Self::Lookaround {
                ahead: _,
                negative: _,
                node: _,
            } => (0, Some(0)),
            Self::Subroutine(_)
            | Self::NamedSubroutine(_)
            | Self::BackReference(..)
            | Self::NamedBackReference(..) => (0, None),
            Self::Char(..) | Self::Any { newline: _ } | Self::Class(..) => (1, Some(1)),
            Self::Sequence(items) => items.iter().fold((0, Some(0)), |(lo, hi), item| {
                let (a, b) = item.width();
                (lo + a, hi.zip(b).map(|(x, y)| x + y))
            }),
            Self::Alternation(alts) | Self::Folds(alts) => {
                let mut lo = usize::MAX;
                let mut hi = Some(0);
                for alt in alts {
                    let (a, b) = alt.width();
                    lo = lo.min(a);
                    hi = hi.zip(b).map(|(x, y)| x.max(y));
                }
                (if lo == usize::MAX { 0 } else { lo }, hi)
            }
            Self::Repeat {
                node,
                min,
                max,
                greediness: _,
            } => {
                let (a, b) = node.width();
                let min = usize::try_from(*min).unwrap_or(usize::MAX);
                let high = match (max, b) {
                    (Some(max), Some(b)) => {
                        Some(b.saturating_mul(usize::try_from(*max).unwrap_or(usize::MAX)))
                    }
                    (_, Some(0)) => Some(0),
                    _ => None,
                };
                (a.saturating_mul(min), high)
            }
            Self::Group { node, index: _ } | Self::Atomic(node) => node.width(),
        }
    }
}
