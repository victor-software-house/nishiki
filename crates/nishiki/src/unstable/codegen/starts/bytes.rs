//! Bit-set and analysis state used while computing pattern start sets.

use std::array;

/// A set of bytes, one bit each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Bytes(pub(super) [u64; 4]);

impl Bytes {
    /// No byte.
    pub(super) const NONE: Bytes = Bytes([0; 4]);
    /// Every byte.
    pub(super) const ALL: Bytes = Bytes([u64::MAX; 4]);
    /// Every byte above ASCII.
    pub(super) const WIDE: Bytes = Bytes([0, 0, u64::MAX, u64::MAX]);

    /// The set containing `b` alone.
    pub(super) fn of(b: u8) -> Bytes {
        let mut bytes = Bytes::NONE;
        bytes.add(b);
        bytes
    }

    /// The ASCII bytes of `bits`, one bit per code point below 128.
    pub(super) fn ascii(bits: u128) -> Bytes {
        let [low, high] =
            [bits, bits >> 64].map(|word| u64::try_from(word & u128::from(u64::MAX)).unwrap_or(0));
        Bytes([low, high, 0, 0])
    }

    /// The ASCII word characters: letters, digits and `_`.
    pub(super) fn ascii_word() -> Bytes {
        let mut bytes = Bytes::NONE;
        for b in (b'0'..=b'9').chain(b'A'..=b'Z').chain(b'a'..=b'z') {
            bytes.add(b);
        }
        bytes.add(b'_');
        bytes
    }

    /// Adds `b`.
    pub(super) fn add(&mut self, b: u8) {
        if let Some(word) = self.0.get_mut(usize::from(b >> 6)) {
            *word |= 1 << (b & 63);
        }
    }

    /// Whether the set contains `b`.
    pub(super) fn has(self, b: u8) -> bool {
        self.0
            .get(usize::from(b >> 6))
            .is_some_and(|word| word >> (b & 63) & 1 == 1)
    }

    /// The bytes in either set.
    pub(super) fn union(self, other: Bytes) -> Bytes {
        Bytes(array::from_fn(|i| self.0[i] | other.0[i]))
    }

    /// The bytes in both sets.
    pub(super) fn intersect(self, other: Bytes) -> Bytes {
        Bytes(array::from_fn(|i| self.0[i] & other.0[i]))
    }

    /// The bytes outside the set.
    pub(super) fn complement(self) -> Bytes {
        Bytes(self.0.map(|word| !word))
    }

    /// Whether the set is empty.
    pub(super) fn is_none(self) -> bool {
        self == Bytes::NONE
    }

    /// Whether the set contains every byte.
    pub(super) fn is_all(self) -> bool {
        self == Bytes::ALL
    }
}

/// What the analysis learns about a piece of a pattern.
#[derive(Clone, Copy, Debug)]
pub(super) struct Analysis {
    /// The bytes a match that takes a character can start at.
    pub(super) set: Bytes,
    /// For a piece that can match empty, the bytes that may follow such a
    /// match; none when it cannot.
    pub(super) empty: Option<Bytes>,
    /// Whether a match can start at any byte, as after `\G`.
    pub(super) anywhere: bool,
    /// The places the piece keeps every match from starting at.
    pub(super) kept: Kept,
    /// Whether a match that starts inside a word is impossible or can start
    /// earlier; when none, it follows from `set` and `kept`.
    pub(super) safe: Option<bool>,
    /// Whether `safe` contains only because a run of a class with every ASCII
    /// word character can move a match's start back to the word's start.
    pub(super) moves: Option<bool>,
}

impl Analysis {
    /// A piece that takes one character from `set`.
    pub(super) fn taking(set: Bytes) -> Analysis {
        Analysis {
            set,
            empty: None,
            anywhere: false,
            kept: Kept::NONE,
            safe: None,
            moves: None,
        }
    }

    /// A piece that takes no character, keeps matches from `kept`, and
    /// lets one start at any byte when `anywhere` holds.
    pub(super) fn zero_width(kept: Kept, anywhere: bool) -> Analysis {
        Analysis {
            set: Bytes::NONE,
            empty: Some(Bytes::ALL),
            anywhere,
            kept,
            safe: None,
            moves: None,
        }
    }

    /// Whether a match of the piece that starts inside a word is impossible or
    /// can start earlier.
    pub(super) fn safe_in_word(&self) -> bool {
        self.safe
            .unwrap_or(self.kept.out_of_words || self.set.intersect(Bytes::ascii_word()).is_none())
    }

    /// Whether the piece can match empty only where a condition applies, beside
    /// paths that take a character.
    pub(super) fn conditioned_empty(&self) -> bool {
        self.empty.is_some_and(|empty| {
            !empty.is_all()
                || self.kept.line_start_only
                || self.kept.out_of_words
                || self.kept.off_line_start
        })
    }
}

/// The places a piece of a pattern keeps every match from starting at.
#[derive(Clone, Copy, Debug)]
pub(super) struct Kept {
    /// Every place but the line's start, as `^` keeps them.
    pub(super) line_start_only: bool,
    /// The places inside a word, as `\b` keeps them.
    pub(super) out_of_words: bool,
    /// The line's start, as a lookbehind that needs a byte keeps it.
    pub(super) off_line_start: bool,
}

impl Kept {
    /// No place.
    pub(super) const NONE: Kept = Kept {
        line_start_only: false,
        out_of_words: false,
        off_line_start: false,
    };
}

/// Which of the three readings of a pattern's tree a reader makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reading {
    /// The bytes and places where a match can start.
    First,
    /// Whether a match can start where no byte follows.
    /// A back reference or a call may match empty there.
    AtEnd,
    /// The places where a match can start at a scan's first position.
    /// A match inside a word cannot start earlier there.
    Strict,
}
