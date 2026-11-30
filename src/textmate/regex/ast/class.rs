//! Character class matching, ASCII bitsets, and case-insensitive class
//! widening.

use std::iter;

use super::super::folds::NEXT;
use super::fold::{class_folds, orbit};
use super::{Class, Member, Node, Polarity, Property};

impl Member {
    /// The item's members below 128, one bit per code point.
    fn ascii(&self) -> u128 {
        match self {
            Member::Range(lo, hi) => ascii_range(u32::from(*lo), u32::from(*hi)),
            Member::Property(Property(ranges), polarity) => {
                let held = ranges
                    .iter()
                    .fold(0, |held, &(first, last)| held | ascii_range(first, last));
                match polarity {
                    Polarity::Positive => held,
                    Polarity::Negated => !held,
                }
            }
            Member::Nested(class) => class.ascii(),
        }
    }
}

/// The code points `first..=last` below 128, one bit each.
fn ascii_range(first: u32, last: u32) -> u128 {
    let last = last.min(127);
    if first > last {
        return 0;
    }
    (u128::MAX >> (127 - last)) & (u128::MAX << first)
}

impl Class {
    /// Whether `c` is in the class.
    #[cfg_attr(
        not(all(nishiki_unstable, feature = "_rule-engine")),
        expect(unreachable_pub, reason = "public only through nishiki::unstable")
    )]
    #[must_use]
    pub fn matches(&self, c: char) -> bool {
        let found = self.unions.iter().all(|union| {
            union.iter().any(|item| match item {
                Member::Range(lo, hi) => (*lo..=*hi).contains(&c),
                Member::Property(prop, polarity) => {
                    prop.matches(c) == (*polarity == Polarity::Positive)
                }
                Member::Nested(class) => class.matches(c),
            })
        });
        found != self.negated
    }

    /// The class's members below 128, one bit per code point, as
    /// [`Class::matches`] decides them.
    /// They come from its ranges and sets rather than a test of each
    /// character.
    #[cfg_attr(
        not(all(nishiki_unstable, feature = "_rule-engine")),
        expect(unreachable_pub, reason = "public only through nishiki::unstable")
    )]
    #[must_use]
    pub fn ascii(&self) -> u128 {
        let found = self.unions.iter().fold(u128::MAX, |all, union| {
            all & union.iter().fold(0, |any, item| any | item.ascii())
        });
        if self.negated { !found } else { found }
    }

    /// The class's members when it is one union of ranges, not negated.
    pub(in super::super) fn ranges(&self) -> Option<&[Member]> {
        match self.unions.as_slice() {
            [union]
                if !self.negated && union.iter().all(|item| matches!(item, Member::Range(..))) =>
            {
                Some(union)
            }
            _ => None,
        }
    }

    /// The class as `(?i)` reads it, with the fold strings of its members
    /// whose fold is longer.
    ///
    /// A class that is not negated tries itself first and then those strings,
    /// as Oniguruma does.
    /// For example, `(?i)[\w]x` takes `ssx` from its start.
    /// `(?i)[a-z]x` matches one character later.
    pub(in super::super) fn insensitive_node(self) -> Node {
        class_folds(self.insensitive(), |_| true)
    }

    /// The class as `(?i)` reads it, as Oniguruma does.
    /// The characters it applies before its negation take in the rest of their
    /// orbits.
    /// Its negation applies after.
    /// For example, `(?i)[^k]` refuses the Kelvin sign.
    ///
    /// A class of ASCII ranges meets only the orbits of ASCII characters.
    /// Only those orbits are tried.
    /// They sort first in the table.
    ///
    /// A union of ranges takes the added members as more ranges.
    /// It stays a class that the analysis and the scanner's automaton read
    /// exactly.
    fn insensitive(self) -> Class {
        let negated = self.negated;
        let positive = Class {
            negated: false,
            unions: self.unions,
        };
        let ascii = positive
            .unions
            .iter()
            .flatten()
            .all(|item| matches!(item, Member::Range(_, hi) if hi.is_ascii()));
        let candidates = if ascii {
            NEXT.get(..NEXT.partition_point(|&(member, _)| member < 0x80))
                .unwrap_or(NEXT)
        } else {
            NEXT
        };
        let mut added: Vec<char> = candidates
            .iter()
            .filter_map(|&(member, _)| char::from_u32(member))
            .filter(|&c| positive.matches(c))
            .flat_map(|c| orbit(c).into_members())
            .filter(|&m| !positive.matches(m))
            .collect();
        added.sort_unstable();
        added.dedup();
        if added.is_empty() {
            return Class {
                negated,
                unions: positive.unions,
            };
        }
        let extra = added.into_iter().map(|m| Member::Range(m, m));
        let parts = if positive.ranges().is_some() {
            vec![positive.unions.into_iter().flatten().chain(extra).collect()]
        } else {
            vec![iter::once(Member::Nested(positive)).chain(extra).collect()]
        };
        Class {
            negated,
            unions: parts,
        }
    }
}
