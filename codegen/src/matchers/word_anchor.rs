//! The test for a `\b` or `\B` that reads only one side.

use nishiki::unstable::regex::Node;

use super::{
    chars::Chars,
    shape::{Follow, last_chars},
};

/// The one-sided test that replaces a `\b` or `\B` when one side is settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WordTest {
    /// The character at the position must not be a word character.
    NoWordAt,
    /// The character at the position must be a word character.
    WordAt,
    /// The character before the position must not be a word character.
    NoWordBefore,
    /// The character before the position must be a word character.
    WordBefore,
}

/// A word anchor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WordAnchor {
    /// `\b`.
    Boundary,
    /// `\B`.
    Inside,
}

/// A one-sided test for `\b` or `\B`, when one side of it is settled.
///
/// - `before` are the nodes before the anchor in its sequence. When they must
///   read, the character before the anchor is one they end with.
/// - `after` is what follows the anchor. When it must read, the match fails
///   unless the character at the anchor is one it starts with.
///
/// When every such character is a `\w`, or none is, that side is known.
/// The test then reads only the other side.
pub(super) fn word_test(anchor: WordAnchor, before: &[Node], after: &Follow) -> Option<WordTest> {
    let mut last = Chars::default();
    let reads_before = !before.iter().rev().all(|node| last_chars(node, &mut last));
    let reads_after = !after.always && !after.empty;
    let word = Chars::word();
    let (at_word, before_word) = if reads_before && last.within(&word) {
        (Some(false), None)
    } else if reads_before && !last.meets(&word) {
        (Some(true), None)
    } else if reads_after && after.first.within(&word) {
        (None, Some(false))
    } else if reads_after && !after.first.meets(&word) {
        (None, Some(true))
    } else {
        (None, None)
    };
    match (at_word, before_word) {
        (Some(word_wanted), _) => Some(if word_wanted == (anchor == WordAnchor::Boundary) {
            WordTest::WordAt
        } else {
            WordTest::NoWordAt
        }),
        (None, Some(word_wanted)) => Some(if word_wanted == (anchor == WordAnchor::Boundary) {
            WordTest::WordBefore
        } else {
            WordTest::NoWordBefore
        }),
        (None, None) => None,
    }
}
