//! Sets of bytes.
//! Each says where a rule can start.

/// A set of byte values, built in `const` context.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bytes {
    lo: u128,
    hi: u128,
}

impl Bytes {
    pub(crate) const NONE: Self = Self { lo: 0, hi: 0 };

    /// The set with every byte of `list`.
    pub(crate) const fn of(list: &[u8]) -> Self {
        let mut set = Self::NONE;
        let mut rest = list;
        while let Some((&b, tail)) = rest.split_first() {
            set = set.with(b);
            rest = tail;
        }
        set
    }

    /// The set with every byte from `low` to `high`.
    pub(crate) const fn range(low: u8, high: u8) -> Self {
        let mut set = Self::NONE;
        let mut b = low;
        while b < high {
            set = set.with(b);
            b += 1;
        }
        set.with(high)
    }

    pub(crate) const fn with(mut self, byte: u8) -> Self {
        if byte < 128 {
            self.lo |= 1_u128 << byte;
        } else {
            self.hi |= 1_u128 << (byte - 128);
        }
        self
    }

    pub(crate) const fn or(self, other: Self) -> Self {
        Self {
            lo: self.lo | other.lo,
            hi: self.hi | other.hi,
        }
    }

    #[inline]
    pub(crate) const fn has(self, byte: u8) -> bool {
        if byte < 128 {
            (self.lo >> byte) & 1 != 0
        } else {
            (self.hi >> (byte - 128)) & 1 != 0
        }
    }

    /// Builds a 256-entry bitmask table mapping each byte to the OR of bit
    /// flags for every `(bit, starts)` entry whose set contains that byte.
    pub(crate) const fn mask_table(entries: &[(u32, Self)]) -> [u32; 256] {
        const fn mask_at(entries: &[(u32, Bytes)], byte: u8) -> u32 {
            let mut mask = 0_u32;
            let mut rest = entries;
            while let Some((&(bit, set), tail)) = rest.split_first() {
                if set.has(byte) {
                    mask |= bit;
                }
                rest = tail;
            }
            mask
        }

        macro_rules! rows {
            ($($hi:expr),* $(,)?) => {
                [$(
                    mask_at(entries, $hi * 16),
                    mask_at(entries, $hi * 16 + 1),
                    mask_at(entries, $hi * 16 + 2),
                    mask_at(entries, $hi * 16 + 3),
                    mask_at(entries, $hi * 16 + 4),
                    mask_at(entries, $hi * 16 + 5),
                    mask_at(entries, $hi * 16 + 6),
                    mask_at(entries, $hi * 16 + 7),
                    mask_at(entries, $hi * 16 + 8),
                    mask_at(entries, $hi * 16 + 9),
                    mask_at(entries, $hi * 16 + 10),
                    mask_at(entries, $hi * 16 + 11),
                    mask_at(entries, $hi * 16 + 12),
                    mask_at(entries, $hi * 16 + 13),
                    mask_at(entries, $hi * 16 + 14),
                    mask_at(entries, $hi * 16 + 15),
                )*]
            };
        }

        rows!(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15)
    }
}

/// `a`-`z`.
pub(crate) const LOWER: Bytes = Bytes::range(b'a', b'z');

/// `A`-`Z`.
pub(crate) const UPPER: Bytes = Bytes::range(b'A', b'Z');

/// `0`-`9`.
pub(crate) const DIGIT: Bytes = Bytes::range(b'0', b'9');

/// The bytes of a character at or past U+0080.
/// Such a character may be a letter.
pub(crate) const HIGH: Bytes = Bytes::range(0x80, 0xff);

/// What `\s` reads, with the line's newline.
/// It also contains the first bytes of the Unicode spaces `\s` reads:
/// - U+0085, U+00A0 and U+1680;
/// - U+2000 to U+200A;
/// - U+2028, U+2029, U+202F, U+205F and U+3000.
pub(crate) const BLANK: Bytes = Bytes::of(b" \t\n\r\x0b\x0c\xc2\xe1\xe2\xe3");

/// Where a name can start: a letter, `$`, `_` or a non-ASCII character.
pub(crate) const NAME_START: Bytes = LOWER.or(UPPER).or(HIGH).or(Bytes::of(b"$_"));

/// `[$_[:alpha:]]` among ASCII bytes: a letter, `$` or `_`.
pub(crate) const ASCII_NAME_START: Bytes = LOWER.or(UPPER).or(Bytes::of(b"$_"));

/// `[$_[:alnum:]]` among ASCII bytes: a name's start or a digit.
pub(crate) const ASCII_NAME_CHAR: Bytes = ASCII_NAME_START.or(DIGIT);

/// Every byte.
pub(crate) const ANY: Bytes = Bytes::range(0, 255);

/// Where a string or a template literal can start.
/// That is a quote, a tag's name or member chain, or the blanks and `<` of a
/// tag that has type arguments.
pub(crate) const STRING_START: Bytes = NAME_START.or(BLANK).or(Bytes::of(br#"'"`.?<"#));

/// Where a comment can start: `/`, or the blanks before a `//` at the line's
/// start.
pub(crate) const COMMENT_START: Bytes = Bytes::of(b"/ \t");

/// Where an arrow function can start: its single parameter or `async`, its
/// `=>`, or the blanks, `(` and `<` before the parameters.
pub(crate) const ARROW_START: Bytes = NAME_START.or(BLANK).or(Bytes::of(b"=(<"));

/// Where a call's target can start: a name, a `.member` or the blanks, `?`,
/// `!`, `<` and `(` after a closing parenthesis.
pub(crate) const CALL_START: Bytes = NAME_START.or(BLANK).or(Bytes::of(b".?!<("));

/// Where a literal can start: a number, a keyword such as `true`, or an array
/// after blanks.
pub(crate) const LITERAL_START: Bytes = DIGIT.or(Bytes::of(b"tfnuNIs.[")).or(BLANK);

/// Where an operator can start: a keyword operator or a symbol.
pub(crate) const OPERATOR_START: Bytes = Bytes::of(b"aydionstv")
    .or(BLANK)
    .or(Bytes::of(b".*-/%+&^|<>!=?~"));

/// Where a class member can start.
/// That is a modifier or a name, a `*`, a computed or quoted key, a `#`
/// private name, a number, or the blanks before them.
pub(crate) const MEMBER_START: Bytes = NAME_START
    .or(BLANK)
    .or(DIGIT)
    .or(Bytes::of(br#"*[#"'`(<.-+"#));
