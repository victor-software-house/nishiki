//! Word lists and keyword matchers for Objective-C and C.

use crate::bytes;
use crate::objective_c::engine::ObjcMemory;
use crate::objective_c::words;
use crate::rules::{Chars, Grammar, Lexer};

/// The property attributes of `PropertiesAt0At0`.
pub(super) const PROPERTY_ATTRIBUTES: &[&[u8]] = &[
    b"getter",
    b"setter",
    b"readonly",
    b"readwrite",
    b"assign",
    b"retain",
    b"copy",
    b"nonatomic",
    b"atomic",
    b"strong",
    b"weak",
    b"nonnull",
    b"nullable",
    b"null_resettable",
    b"null_unspecified",
    b"class",
    b"direct",
];

/// The qualifiers of `ProtocolTypeQualifier`.
pub(super) const QUALIFIERS: &[&[u8]] = &[
    b"in",
    b"out",
    b"inout",
    b"oneway",
    b"bycopy",
    b"byref",
    b"nonnull",
    b"nullable",
    b"_Nonnull",
    b"_Nullable",
    b"_Null_unspecified",
];

/// The macros of `AppleFoundationFunctionalMacros`.
const AVAILABILITY: &[&[u8]] = &[
    b"API_AVAILABLE",
    b"API_DEPRECATED",
    b"API_UNAVAILABLE",
    b"NS_AVAILABLE",
    b"NS_AVAILABLE_MAC",
    b"NS_AVAILABLE_IOS",
    b"NS_DEPRECATED",
    b"NS_DEPRECATED_MAC",
    b"NS_DEPRECATED_IOS",
    b"NS_SWIFT_NAME",
];

/// The types of `AnonymousPattern12`.
pub(super) const OBJC_TYPES: &[&[u8]] = &[
    b"IBOutlet",
    b"IBAction",
    b"BOOL",
    b"SEL",
    b"id",
    b"unichar",
    b"IMP",
    b"Class",
    b"instancetype",
];

/// The control words of `CLangAt5`.
pub(super) const CONTROL: &[&[u8]] = &[
    b"break",
    b"continue",
    b"do",
    b"else",
    b"for",
    b"goto",
    b"if",
    b"_Pragma",
    b"return",
    b"while",
];

/// The modifiers of `CLangAt9`.
pub(super) const MODIFIERS: &[&[u8]] = &[
    b"const",
    b"extern",
    b"register",
    b"restrict",
    b"static",
    b"volatile",
    b"inline",
    b"__block",
];

/// The storage types of `CStorageTypesAt0`.
pub(super) const PRIMITIVES: &[&[u8]] = &[
    b"void",
    b"char",
    b"short",
    b"int",
    b"signed",
    b"unsigned",
    b"long",
    b"float",
    b"double",
    b"bool",
    b"_Bool",
];

/// The system types of `CLangAt25`.
pub(super) const SYSTEM_TYPES: &[&[u8]] = &[
    b"u_char",
    b"u_short",
    b"u_int",
    b"u_long",
    b"ushort",
    b"uint",
    b"u_quad_t",
    b"quad_t",
    b"qaddr_t",
    b"caddr_t",
    b"daddr_t",
    b"div_t",
    b"dev_t",
    b"fixpt_t",
    b"blkcnt_t",
    b"blksize_t",
    b"gid_t",
    b"in_addr_t",
    b"in_port_t",
    b"ino_t",
    b"key_t",
    b"mode_t",
    b"nlink_t",
    b"id_t",
    b"pid_t",
    b"off_t",
    b"segsz_t",
    b"swblk_t",
    b"uid_t",
    b"clock_t",
    b"size_t",
    b"ssize_t",
    b"time_t",
    b"useconds_t",
    b"suseconds_t",
];

/// The `pthread_` types of `CLangAt26`.
pub(super) const PTHREAD_TYPES: &[&[u8]] = &[
    b"pthread_attr_t",
    b"pthread_cond_t",
    b"pthread_condattr_t",
    b"pthread_mutex_t",
    b"pthread_mutexattr_t",
    b"pthread_once_t",
    b"pthread_rwlock_t",
    b"pthread_rwlockattr_t",
    b"pthread_t",
    b"pthread_key_t",
];

/// The integer prefixes of `CLangAt27`, each followed by `_t`.
const STDINT: &[&[u8]] = &[
    b"int8",
    b"int16",
    b"int32",
    b"int64",
    b"uint8",
    b"uint16",
    b"uint32",
    b"uint64",
    b"int_least8",
    b"int_least16",
    b"int_least32",
    b"int_least64",
    b"uint_least8",
    b"uint_least16",
    b"uint_least32",
    b"uint_least64",
    b"int_fast8",
    b"int_fast16",
    b"int_fast32",
    b"int_fast64",
    b"uint_fast8",
    b"uint_fast16",
    b"uint_fast32",
    b"uint_fast64",
    b"intptr",
    b"uintptr",
    b"intmax",
    b"uintmax",
];

/// Whether a name may contain `-`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dash {
    /// After the first character.
    Allowed,
    /// It ends the name.
    Refused,
}

#[cfg_attr(
    nishiki_unstable,
    expect(private_bounds, reason = "the bound and the methods are crate-private")
)]
impl<G: Grammar> Lexer<'_, G>
where
    G::Extra: ObjcMemory,
{
    /// `AppleFoundationFunctionalMacros`: an availability macro followed by
    /// `(`.
    pub(super) fn availability_macro(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) || self.word_at(p).is_none() {
            return None;
        }
        let end = self.word_end(p);
        if !bytes::contains(AVAILABILITY, self.text(p, end)) {
            return None;
        }
        let paren = self.space_end(end);
        if self.at(paren) != b'(' || paren >= self.lim() {
            return None;
        }
        self.capture(1, p, end);
        self.capture(2, paren, paren + 1);
        Some(paren + 1)
    }

    /// `CStorageTypesAt1`: a storage word from [`words::STORAGE`].
    pub(super) fn storage_word(&self, p: usize) -> Option<usize> {
        if self.word_before(p) {
            return None;
        }
        let end = self.word_end(p);
        (end > p && self.lists(p, end) & words::STORAGE != 0).then_some(end)
    }

    /// `CStorageTypesAt2`: `asm`, `__asm__`, `enum`, `struct` or `union`.
    pub(super) fn storage_keyword(&mut self, p: usize) -> Option<usize> {
        let end = self.word_in(p, &[b"asm", b"__asm__", b"enum", b"struct", b"union"])?;
        self.capture(1, p, end);
        Some(end)
    }

    /// `CLangAt27`: a `<stdint.h>` integer name ending in `_t`.
    pub(super) fn stdint_word(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) || self.word_at(p).is_none() {
            return None;
        }
        let end = self.word_end(p);
        let word = self.text(p, end);
        let ok = word
            .strip_suffix(b"_t")
            .is_some_and(|stem| bytes::contains(STDINT, stem));
        ok.then_some(end)
    }

    /// `(@)(words)\b`: `@` recorded as group 1 and a word of `words` right
    /// after it.
    pub(super) fn at_sign_word(&mut self, p: usize, words: &[&[u8]]) -> Option<usize> {
        let start = self.lit(p, b"@")?;
        let end = self.word_end(start);
        if !bytes::contains(words, self.text(start, end)) {
            return None;
        }
        self.capture(1, p, start);
        Some(end)
    }

    /// `(?<!\w)(words)(?!\w)` at `p`.
    pub(super) fn free_word_in(&self, p: usize, words: &[&[u8]]) -> Option<usize> {
        if self.word_before(p) || self.word_at(p).is_none() {
            return None;
        }
        let end = self.word_end(p);
        bytes::contains(words, self.text(p, end)).then_some(end)
    }

    /// `[$A-Z_a-z][$\w]*`, with `-` among the later characters for
    /// [`Dash::Allowed`].
    pub(super) fn dollar_name(&self, p: usize, dash: Dash) -> Option<usize> {
        let b = self.at(p);
        if !(b == b'$' || b == b'_' || b.is_ascii_alphabetic()) || p >= self.lim() {
            return None;
        }
        let mut i = p + 1;
        loop {
            let c = self.at(i);
            if (c == b'$' || (dash == Dash::Allowed && c == b'-')) && i < self.lim() {
                i += 1;
            } else if let Some(width) = self.word_at(i) {
                i += width;
            } else {
                break;
            }
        }
        self.spend(i - p);
        Some(i)
    }
}
