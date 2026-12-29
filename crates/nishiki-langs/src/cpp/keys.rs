//! The sorted word lists of [`super::types`] as integer keys.
//! A lookup then compares integers instead of calling `memcmp` at every step
//! of its binary search.
//!
//! A key is a word's bytes packed big-endian into three `u64`s and padded
//! with zeros.
//! Packed that way, keys sort as their words do, because no word contains a
//! zero byte.
//!
//! The tables are built from the generated lists at compile time.
//! The build fails when a word is longer than a key or a list is out of
//! order.

use super::types::{BEHIND_4D9B, NOT_0C8F, NOT_C3E4, PRIMITIVE_TYPES, STDINT_TYPES, TYPE_WORDS};

/// A word packed into three big-endian `u64`s.
type Key = [u64; 3];

/// The longest word a key holds.
const KEY_BYTES: usize = 24;

/// A sorted word list as keys, with compile-time bitmasks for fast rejection.
pub(super) struct Words {
    len_mask: u32,
    first_mask: [u64; 2],
    last_mask: [u64; 2],
    keys: &'static [Key],
}

impl Words {
    /// Builds a keyed word list with length, first-byte, and last-byte masks.
    const fn new(mut words: &[&[u8]], keys: &'static [Key]) -> Self {
        let mut len_mask = 0_u32;
        let mut first_mask = [0_u64; 2];
        let mut last_mask = [0_u64; 2];
        while let [word, rest @ ..] = words {
            let len = word.len();
            if len > 0 && len <= KEY_BYTES {
                len_mask |= 1_u32 << len;
                if let &[first, ..] = *word {
                    if first < 64 {
                        first_mask[0] |= 1_u64 << first;
                    } else if first < 128 {
                        first_mask[1] |= 1_u64 << (first - 64);
                    }
                }
                if let &[.., last] = *word {
                    if last < 64 {
                        last_mask[0] |= 1_u64 << last;
                    } else if last < 128 {
                        last_mask[1] |= 1_u64 << (last - 64);
                    }
                }
            }
            words = rest;
        }
        Self {
            len_mask,
            first_mask,
            last_mask,
            keys,
        }
    }

    /// Whether any word in this list can start with `byte`.
    #[inline]
    pub(super) fn accepts_first(&self, byte: u8) -> bool {
        byte < 128
            && (self
                .first_mask
                .get(usize::from(byte >> 6))
                .copied()
                .unwrap_or(0)
                >> (byte & 63))
                & 1
                != 0
    }

    /// Whether `word` is in the list.
    #[inline]
    pub(super) fn contains(&self, word: &[u8]) -> bool {
        let len = word.len();
        if len == 0 || len > KEY_BYTES || (self.len_mask >> len) & 1 == 0 {
            return false;
        }
        let (Some(&first), Some(&last)) = (word.first(), word.last()) else {
            return false;
        };
        if !self.accepts_first(first) {
            return false;
        }
        if last >= 128
            || (self
                .last_mask
                .get(usize::from(last >> 6))
                .copied()
                .unwrap_or(0)
                >> (last & 63))
                & 1
                == 0
        {
            return false;
        }
        self.contains_key(word)
    }

    #[inline]
    fn contains_key(&self, word: &[u8]) -> bool {
        self.keys.binary_search(&key(word)).is_ok()
    }
}

/// Packs up to 8 bytes big-endian into a `u64`, padded with trailing zeros,
/// and returns the remaining slice.
const fn pack_u64(word: &[u8]) -> (u64, &[u8]) {
    match word {
        [b0, b1, b2, b3, b4, b5, b6, b7, rest @ ..] => (
            u64::from_be_bytes([*b0, *b1, *b2, *b3, *b4, *b5, *b6, *b7]),
            rest,
        ),
        [b0, b1, b2, b3, b4, b5, b6] => (
            u64::from_be_bytes([*b0, *b1, *b2, *b3, *b4, *b5, *b6, 0]),
            &[],
        ),
        [b0, b1, b2, b3, b4, b5] => (
            u64::from_be_bytes([*b0, *b1, *b2, *b3, *b4, *b5, 0, 0]),
            &[],
        ),
        [b0, b1, b2, b3, b4] => (u64::from_be_bytes([*b0, *b1, *b2, *b3, *b4, 0, 0, 0]), &[]),
        [b0, b1, b2, b3] => (u64::from_be_bytes([*b0, *b1, *b2, *b3, 0, 0, 0, 0]), &[]),
        [b0, b1, b2] => (u64::from_be_bytes([*b0, *b1, *b2, 0, 0, 0, 0, 0]), &[]),
        [b0, b1] => (u64::from_be_bytes([*b0, *b1, 0, 0, 0, 0, 0, 0]), &[]),
        [b0] => (u64::from_be_bytes([*b0, 0, 0, 0, 0, 0, 0, 0]), &[]),
        [] => (0, &[]),
    }
}

/// The key of `word`, which is at most [`KEY_BYTES`] long.
const fn key(word: &[u8]) -> Key {
    let (k0, rest) = pack_u64(word);
    let (k1, rest) = pack_u64(rest);
    let (k2, _) = pack_u64(rest);
    [k0, k1, k2]
}

/// Whether key `a` sorts before key `b`.
const fn before(a: &Key, b: &Key) -> bool {
    let [a0, a1, a2] = *a;
    let [b0, b1, b2] = *b;
    if a0 != b0 {
        a0 < b0
    } else if a1 != b1 {
        a1 < b1
    } else {
        a2 < b2
    }
}

/// The keys of `words`.
/// The words must number `N`, each fit in a key, and be sorted without
/// repeats.
const fn keys<const N: usize>(mut words: &[&[u8]]) -> [Key; N] {
    assert!(words.len() == N, "the list has N words");
    let mut out = [[0; 3]; N];
    let mut dst: &mut [Key] = &mut out;
    let mut prev: Option<Key> = None;
    while let ([word, rest_words @ ..], [slot, rest_dst @ ..]) = (words, dst) {
        assert!(word.len() <= KEY_BYTES, "a listed word fits in a key");
        let k = key(word);
        if let Some(p) = prev {
            assert!(before(&p, &k), "the list is sorted");
        }
        *slot = k;
        prev = Some(k);
        words = rest_words;
        dst = rest_dst;
    }
    out
}

/// [`PRIMITIVE_TYPES`] as keys.
pub(super) const PRIMITIVE_KEYS: Words = Words::new(
    PRIMITIVE_TYPES,
    &keys::<{ PRIMITIVE_TYPES.len() }>(PRIMITIVE_TYPES),
);
/// [`STDINT_TYPES`] as keys.
pub(super) const STDINT_KEYS: Words =
    Words::new(STDINT_TYPES, &keys::<{ STDINT_TYPES.len() }>(STDINT_TYPES));
/// [`TYPE_WORDS`] as keys.
pub(super) const TYPE_KEYS: Words =
    Words::new(TYPE_WORDS, &keys::<{ TYPE_WORDS.len() }>(TYPE_WORDS));
/// [`BEHIND_4D9B`] as keys.
pub(super) const BEHIND_KEYS: Words =
    Words::new(BEHIND_4D9B, &keys::<{ BEHIND_4D9B.len() }>(BEHIND_4D9B));
/// [`NOT_0C8F`] as keys.
pub(super) const NOT_0C8F_KEYS: Words = Words::new(NOT_0C8F, &keys::<{ NOT_0C8F.len() }>(NOT_0C8F));
/// [`NOT_C3E4`] as keys.
pub(super) const NOT_C3E4_KEYS: Words = Words::new(NOT_C3E4, &keys::<{ NOT_C3E4.len() }>(NOT_C3E4));

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[test]
    fn keys_find_every_listed_word() {
        for word in TYPE_WORDS {
            assert!(TYPE_KEYS.contains(word));
        }
    }

    #[rstest]
    #[case(b"")]
    #[case(b"in")]
    #[case(b"intx")]
    #[case(b"int8")]
    #[case(b"uint_least8_t_")]
    #[case(b"\xc3\xa9")]
    fn keys_find_a_word_only_where_the_list_has_it(#[case] word: &[u8]) {
        assert_eq!(
            TYPE_KEYS.contains(word),
            TYPE_WORDS.binary_search(&word).is_ok()
        );
    }

    #[test]
    fn keys_find_no_word_longer_than_a_key() {
        assert!(!NOT_0C8F_KEYS.contains(&[b'a'; KEY_BYTES + 1]));
    }
}
