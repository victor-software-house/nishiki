//! Compile-time byte and word lookup tables.
//!
//! [`WordSet`] rejects non-matching words with length, first-byte, and
//! last-byte bitmasks before scanning its backing slice with
//! [`crate::bytes::same`].

#[cfg(any(
    test,
    feature = "lang-cpp",
    feature = "lang-elixir",
    feature = "lang-gdscript",
    feature = "lang-go",
    feature = "lang-jinja",
    feature = "lang-latex",
    feature = "lang-nix",
    feature = "lang-objective-c",
    feature = "lang-perl",
    feature = "lang-postcss",
    feature = "lang-powershell",
    feature = "lang-python",
    feature = "lang-ruby",
    feature = "lang-sass",
    feature = "lang-scala",
    feature = "lang-zig"
))]
use nishiki_core::__internal::bytes;

/// Builds a 256-entry membership table for `bytes` at compile time.
#[cfg(any(
    test,
    feature = "lang-java",
    feature = "lang-python",
    feature = "lang-yaml"
))]
#[expect(
    clippy::as_conversions,
    reason = "u8 to usize is lossless and usize::from is not const"
)]
#[must_use]
pub(crate) const fn byte_table(bytes: &[u8]) -> [bool; 256] {
    let mut table = [false; 256];
    let mut i = 0;
    while i < bytes.len() {
        table[bytes[i] as usize] = true;
        i += 1;
    }
    table
}

/// Compile-time indexed set of static byte words.
#[cfg(any(
    test,
    feature = "lang-cpp",
    feature = "lang-elixir",
    feature = "lang-gdscript",
    feature = "lang-go",
    feature = "lang-jinja",
    feature = "lang-latex",
    feature = "lang-nix",
    feature = "lang-objective-c",
    feature = "lang-perl",
    feature = "lang-postcss",
    feature = "lang-powershell",
    feature = "lang-python",
    feature = "lang-ruby",
    feature = "lang-sass",
    feature = "lang-scala",
    feature = "lang-zig"
))]
#[derive(Clone, Copy, Debug)]
pub(crate) struct WordSet {
    /// Bit `n` is set when any word has length `n` (bit 63 covers `>= 63`).
    len_mask: u64,
    /// ASCII first-byte membership mask (bits 0..128).
    first_mask: [u64; 2],
    /// ASCII last-byte membership mask (bits 0..128).
    last_mask: [u64; 2],
    has_non_ascii_first: bool,
    has_non_ascii_last: bool,
    words: &'static [&'static [u8]],
}

#[cfg(any(
    test,
    feature = "lang-cpp",
    feature = "lang-elixir",
    feature = "lang-gdscript",
    feature = "lang-go",
    feature = "lang-jinja",
    feature = "lang-latex",
    feature = "lang-nix",
    feature = "lang-objective-c",
    feature = "lang-perl",
    feature = "lang-postcss",
    feature = "lang-powershell",
    feature = "lang-python",
    feature = "lang-ruby",
    feature = "lang-sass",
    feature = "lang-scala",
    feature = "lang-zig"
))]
impl WordSet {
    /// Builds a lookup set over `words` at compile time.
    #[must_use]
    pub(crate) const fn new(words: &'static [&'static [u8]]) -> Self {
        let mut len_mask = 0_u64;
        let mut first_mask = [0_u64; 2];
        let mut last_mask = [0_u64; 2];
        let mut has_non_ascii_first = false;
        let mut has_non_ascii_last = false;
        let mut i = 0;
        while i < words.len() {
            let word = words[i];
            let len = word.len();
            let bit = if len < 63 { len } else { 63 };
            len_mask |= 1_u64 << bit;
            if len > 0 {
                let first = word[0];
                if first < 64 {
                    first_mask[0] |= 1_u64 << first;
                } else if first < 128 {
                    first_mask[1] |= 1_u64 << (first - 64);
                } else {
                    has_non_ascii_first = true;
                }
                let last = word[len - 1];
                if last < 64 {
                    last_mask[0] |= 1_u64 << last;
                } else if last < 128 {
                    last_mask[1] |= 1_u64 << (last - 64);
                } else {
                    has_non_ascii_last = true;
                }
            }
            i += 1;
        }
        Self {
            len_mask,
            first_mask,
            last_mask,
            has_non_ascii_first,
            has_non_ascii_last,
            words,
        }
    }

    /// Returns whether `word` is present in this set.
    #[inline]
    #[must_use]
    pub(crate) fn contains(&self, word: &[u8]) -> bool {
        let len = word.len();
        if len == 0 {
            return (self.len_mask & 1) != 0;
        }
        if (self.len_mask >> len.min(63)) & 1 == 0 {
            return false;
        }
        let first = word[0];
        if first < 128 {
            if (self.first_mask[usize::from(first >> 6)] >> (first & 63)) & 1 == 0 {
                return false;
            }
        } else if !self.has_non_ascii_first {
            return false;
        }
        let last = word[len - 1];
        if last < 128 {
            if (self.last_mask[usize::from(last >> 6)] >> (last & 63)) & 1 == 0 {
                return false;
            }
        } else if !self.has_non_ascii_last {
            return false;
        }
        self.contains_slow(word, first, last)
    }

    /// Scans the backing slice after all three bitmasks accept `word`.
    #[inline(never)]
    fn contains_slow(&self, word: &[u8], first: u8, last: u8) -> bool {
        let len = word.len();
        for &cand in self.words {
            if cand.len() == len
                && cand[0] == first
                && cand[len - 1] == last
                && bytes::same(cand, word)
            {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{WordSet, byte_table};

    #[test]
    fn word_set_matches_exact_entries_only() {
        const SET: WordSet = WordSet::new(&[b"for", b"while", b"return", b"const_eval"]);
        assert!(SET.contains(b"for"), "matches short entry");
        assert!(SET.contains(b"while"), "matches middle entry");
        assert!(SET.contains(b"const_eval"), "matches longest entry");
        assert!(!SET.contains(b""), "rejects empty when absent");
        assert!(!SET.contains(b"wh"), "rejects prefix");
        assert!(!SET.contains(b"fora"), "rejects extension");
        assert!(
            !SET.contains(b"far"),
            "rejects same first/last/len mismatch"
        );
    }

    #[test]
    fn byte_table_marks_present_bytes() {
        const TBL: [bool; 256] = byte_table(b"abcXYZ");
        assert!(TBL[usize::from(b'a')], "present byte is true");
        assert!(TBL[usize::from(b'Z')], "present uppercase byte is true");
        assert!(!TBL[usize::from(b'd')], "absent byte is false");
    }
}
