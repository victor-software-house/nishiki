//! Scope identifiers and keyed static scope lists shared across all lexers.
//!
//! A scope number packs a language table's slot in the high 16 bits and the
//! scope index in the low 16 bits.
//! Scope numbers with bit 31 set ([`DYNAMIC`]) name scopes created at run time
//! and stored in [`Arena`](crate::arena::Arena).

/// A scope name: a language's table base plus the name's index in it, or a
/// dynamic scope interned in [`Arena`](crate::arena::Arena).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scope(u32);

/// Scope numbers from here up name scopes made at run time, such as the
/// delimiter of a here-document.
pub const DYNAMIC: u32 = 0x8000_0000;

/// What the low 16 bits of a scope number index: the most names one table
/// can hold.
pub const TABLE_SPAN: usize = 1 << 16;

/// How many slots a frame tag's high byte can name.
pub const SLOTS: usize = 0x100;

/// The slot of the table whose language has the frame tag `tag`.
#[expect(
    clippy::as_conversions,
    reason = "`usize::from` is not const, and a `u16` widens without loss"
)]
#[inline]
#[must_use]
pub const fn slot(tag: u16) -> usize {
    (tag >> 8) as usize
}

/// The base of the table whose language has the frame tag `tag`.
#[expect(
    clippy::as_conversions,
    reason = "`u32::from` is not const, and a `u16` widens without loss"
)]
#[inline]
#[must_use]
pub const fn base(tag: u16) -> u32 {
    ((tag >> 8) as u32) << 16
}

impl Scope {
    /// The placeholder scope of the empty stack.
    pub const NONE: Self = Self(0);

    /// The scope at `index` in the table numbered from `base`.
    #[expect(
        clippy::as_conversions,
        reason = "`u32::from` is not const, and a `u16` widens without loss"
    )]
    #[inline]
    #[must_use]
    pub const fn new(base: u32, index: u16) -> Self {
        Self(base + index as u32)
    }

    /// The scope made at run time from the arena's string number `index`.
    #[expect(
        clippy::as_conversions,
        reason = "`u32::from` is not const, and a `u16` widens without loss"
    )]
    #[inline]
    #[must_use]
    pub const fn dynamic(index: u16) -> Self {
        Self(DYNAMIC + index as u32)
    }

    /// The raw packed identifier of this scope.
    #[inline]
    #[must_use]
    pub const fn id(self) -> u32 {
        self.0
    }

    /// The index of the arena string that names the scope, when it was made
    /// at run time.
    #[inline]
    #[must_use]
    pub fn dynamic_index(self) -> Option<usize> {
        self.0
            .checked_sub(DYNAMIC)
            .and_then(|index| usize::try_from(index).ok())
    }

    /// Resolves this static scope against `tables`.
    #[inline]
    #[must_use]
    pub fn name_in(self, tables: &'static [&'static [&'static str]]) -> &'static str {
        let slot = usize::try_from(self.0 >> 16).ok();
        let index = usize::try_from(self.0 & 0xffff).ok();
        slot.and_then(|slot| tables.get(slot))
            .zip(index)
            .and_then(|(names, index)| names.get(index))
            .copied()
            .unwrap_or("")
    }

    /// The low half of the scope's number, keying runtime scope lists in
    /// tests and dynamic grammars.
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        reason = "a key only spreads lists over slots, so the high half may be dropped"
    )]
    #[inline]
    #[must_use]
    pub const fn code(self) -> u16 {
        self.0 as u16
    }

    /// The empty scope list for dynamic `Scope` grammars.
    pub const NO_SCOPES: Scopes<Self> = &Keyed::new([], []);
}

/// A scope list of a grammar's tables, with a key computed from its scopes
/// at compile time.
#[derive(Debug)]
pub struct Keyed<T: ?Sized> {
    /// The codes of the scopes, folded as the digits of a number in base
    /// `KEY_STEP`, each code plus one.
    pub key: u16,
    /// The scopes.
    pub list: T,
}

/// A static scope list with its key; `scopes!` builds one.
pub type Scopes<S> = &'static Keyed<[S]>;

/// The base of the fold that keys a list.
const KEY_STEP: u16 = 0x9e37;

impl<S, const N: usize> Keyed<[S; N]> {
    /// The list `list`, keyed by `codes`, the codes of its scopes in order.
    #[must_use]
    pub const fn new(list: [S; N], codes: [u16; N]) -> Self {
        let mut key: u16 = 0;
        let mut rest = codes.as_slice();
        while let Some((&code, tail)) = rest.split_first() {
            key = key
                .wrapping_mul(KEY_STEP)
                .wrapping_add(code.wrapping_add(1));
            rest = tail;
        }
        Self { key, list }
    }
}

/// The slots of a path cache.
pub const PATH_SLOTS: usize = 1024;
/// The shift that leaves the top ten bits of a `u32`.
const PATH_SHIFT: u32 = 22;
/// The multiplier of the slot hash, the 32-bit golden ratio.
const PATH_HASH: u32 = 0x9e37_79b9;
const _: () = assert!(
    PATH_SLOTS == 1 << (u32::BITS - PATH_SHIFT),
    "PATH_SLOTS must match the top bits kept by PATH_SHIFT"
);

/// The slot of the list keyed `key` on the stack `base` in a path cache.
#[inline]
#[must_use]
pub fn path_slot(base: u32, key: u16) -> usize {
    let hash = (base ^ u32::from(key).rotate_left(16)).wrapping_mul(PATH_HASH);
    usize::try_from(hash >> PATH_SHIFT).unwrap_or(0)
}

/// The [`Scopes`] of the scopes given: `scopes![S::A, S::B]`.
#[macro_export]
#[doc(hidden)]
macro_rules! scopes {
    ($($scope:expr),+ $(,)?) => {
        const { &$crate::__internal::scope::Keyed::new([$($scope),+], [$($scope.code()),+]) }
    };
}
