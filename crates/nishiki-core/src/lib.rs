//! Core types, arena, themes, limits, streaming documents, and shared lexer
//! primitives for [nishiki](https://github.com/victor-software-house/nishiki).
//!
//! Most callers depend on `nishiki`, which re-exports these items alongside
//! compiled lexers and the `TextMate` engine.
//! Depend on `nishiki-core` directly when writing a renderer, detector, or
//! custom syntax integration without pulling in compiled languages or regex
//! crates.

#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(test)]
#[global_allocator]
static ALLOCATOR: nishiki_alloc_count::CountingAllocator = nishiki_alloc_count::CountingAllocator;

mod arena;
mod bytes;
mod case_fold;
#[cfg(feature = "_classes")]
mod classes;
mod context;
mod document;
mod emit;
mod fnv;
mod hand_off;
mod highlighter;
mod limits;
mod resume_check;
mod scope;
mod space;
mod tag;
mod theme;
#[cfg(all(nishiki_unstable, feature = "_classes"))]
#[cfg_attr(docsrs, doc(cfg(nishiki_unstable)))]
pub mod unstable;
mod utf8;

pub use arena::Scopes;
pub use document::{
    Changes, Document, DocumentLine, EditError, Freshness, Stability, StyleDeltas, StyledTokens,
    Tail, Until,
};
pub use hand_off::{HandOff, HandOffTarget, SyntaxIdentity};
pub use highlighter::{Highlighter, Syntax};
pub use limits::{Budget, Limit, Limits, LimitsBuilder, LineReport, ReachedLimits, Work};
pub use theme::{
    Color, ColorScheme, FontStyle, ParseColorError, RuleScope, Style, StyleMatch, Theme, ThemeRule,
    ThemeSource,
};
#[cfg(feature = "json")]
pub use theme::{ThemeError, ThemeErrorReason};

/// Internal building blocks shared with sibling workspace crates
/// (`nishiki-langs`, `nishiki-textmate`, `nishiki`).
///
/// # Invariants
///
/// - Items here are either sibling-crate plumbing or internal fast paths.
/// - Fast-path hooks may improve speed or binary size, never change observable
///   tokens, scopes, styles, or limit reports.
/// - Nothing under `__internal` is part of the public API or covered by semver.
#[doc(hidden)]
pub mod __internal {
    pub mod arena {
        pub use crate::arena::{Arena, Frame, IdHasher, IdMap, ROOT, Scopes};
    }
    pub mod bytes {
        pub use crate::bytes::{contains, ends_with, order, same, starts_with};
    }
    pub mod case_fold {
        pub use crate::case_fold::{letters, literal_at, literal_end, lower_into, reference_end};
    }
    #[cfg(feature = "_classes")]
    pub mod classes {
        pub use crate::classes::{
            digit_width, is_alnum, is_alpha, is_ascii_space, is_ascii_word, is_connector, is_digit,
            is_letter, is_letter_number, is_lower, is_lower_or_other_letter, is_mark,
            is_nonenclosing_mark, is_number, is_space, is_symbol, is_symbol_or_punctuation,
            is_title, is_title_or_upper, is_upper, is_word, space_width, word_before, word_width,
        };
    }
    pub mod context {
        pub use crate::context::{
            Context, CoreScratch, Halt, Halts, HasCoreScratch, Line, LineFeed, NO_HALTS, Parts,
            Places, RootStart, StopReason, Stopped, cut_tokens, halt_before,
        };
    }
    #[cfg(feature = "_test-counts")]
    pub mod document {
        pub use crate::document::Counts;
    }
    pub mod emit {
        pub use crate::emit::Emitter;
    }
    pub mod fnv {
        pub use crate::fnv::{Fnv, FnvMap};
    }
    pub mod hand_off {
        pub use crate::hand_off::{HandOffCall, HandOffScratch, HandOffTarget, SyntaxIdentity};
    }
    pub mod highlighter {
        pub use crate::highlighter::{
            DefaultSyntax, DirectSyntax, LanguageSyntax, LinkableSyntax, SealedSyntax, lex_line,
        };
        use crate::{Highlighter, Syntax};

        /// Returns the monotonic arena id identifying `highlighter`'s interned
        /// stacks.
        #[inline]
        #[must_use]
        pub fn highlighter_id<S: Syntax>(highlighter: &Highlighter<S>) -> u64 {
            highlighter.arena_id()
        }
    }
    pub mod limits {
        pub use crate::limits::{Finished, Steps};
    }
    pub mod resume_check {
        pub use crate::resume_check::rebuilds;
        #[cfg(feature = "_resume-check")]
        pub use crate::resume_check::{Frames, set_frames};
    }
    pub mod scope {
        pub use crate::scope::{
            DYNAMIC, Keyed, PATH_SLOTS, SLOTS, Scope, Scopes, TABLE_SPAN, base, path_slot, slot,
        };
    }
    pub mod space {
        pub use crate::space::len;
    }
    pub mod tag {
        pub use crate::tag::{RULE_MASK, TEXTMATE};
    }
    pub mod theme {
        pub use crate::theme::{
            BakeError, BakedTheme, STATIC_THEME_ID_BIT, StaticTheme, StringPool,
        };
        use crate::{FontStyle, Style, Theme};

        /// Builds a [`FontStyle`] from its 4-bit Shiki mask in `const`
        /// contexts.
        #[inline]
        #[must_use]
        pub const fn font_style_from_bits(bits: u8) -> FontStyle {
            FontStyle::from_raw_bits(bits)
        }

        /// Wraps a pre-baked [`StaticTheme`] into a [`Theme`] with zero heap
        /// allocation.
        #[inline]
        #[must_use]
        pub const fn from_static(baked: &'static StaticTheme) -> Theme {
            Theme::from_static(baked)
        }

        /// Serializes an owned [`Theme`] into packed static tables for
        /// `codegen`.
        ///
        /// # Errors
        ///
        /// Returns [`BakeError`] when the theme is already static, uses
        /// non-hex CSS colours, or exceeds packed index bounds.
        pub fn bake(theme: &Theme, pool: &mut StringPool) -> Result<BakedTheme, BakeError> {
            theme.bake(pool)
        }

        /// Returns the monotonic id identifying `theme`'s resolved rule table.
        #[inline]
        #[must_use]
        pub fn theme_id(theme: &Theme) -> u64 {
            theme.id()
        }

        /// Packs all 12 bytes of `style` (foreground, background, font flags,
        /// and theme-local non-hex CSS handles) into the low 96 bits of a
        /// `u128` for fast equality and cache keying.
        #[inline]
        #[must_use]
        pub const fn style_key(style: Style) -> u128 {
            let fg = style.foreground;
            let bg = style.background;
            let css = style.raw_css_bytes();
            u128::from_le_bytes([
                fg.r,
                fg.g,
                fg.b,
                fg.a,
                bg.r,
                bg.g,
                bg.b,
                bg.a,
                style.font.bits(),
                css[0],
                css[1],
                css[2],
                0,
                0,
                0,
                0,
            ])
        }
    }
    pub mod utf8 {
        pub use crate::utf8::{char_at, char_len, char_start, is_continuation, multibyte_at};
    }
}

/// The README's example, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))]
struct ReadmeDoctests;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// A run of bytes in one line that shares one scope stack.
///
/// A token starts where the previous token of its line ended, or at byte 0,
/// and ends at [`Token::end`]. The tokens of a line cover it without gaps.
///
/// This value type stays closed because a token is defined solely by its end
/// byte offset and interned [`Stack`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Token {
    /// Exclusive byte offset where the token ends.
    pub(crate) end: usize,
    /// Interned scope stack handle.
    pub(crate) stack: Stack,
}

impl Token {
    /// Creates a token ending at `end` with `stack`.
    #[doc(hidden)]
    #[inline]
    #[must_use]
    pub const fn from_parts(end: usize, stack: Stack) -> Self {
        Self { end, stack }
    }

    /// The byte offset in the line where the token ends, exclusive.
    #[inline]
    #[must_use]
    pub const fn end(self) -> usize {
        self.end
    }

    /// Mutable access to `end`, used when shifting tokens emitted on slices.
    #[doc(hidden)]
    #[inline]
    pub fn set_end(&mut self, end: usize) {
        self.end = end;
    }

    /// The token's scope stack, which [`Highlighter::scopes`] resolves to
    /// scope names.
    #[inline]
    #[must_use]
    pub const fn stack(self) -> Stack {
        self.stack
    }
}

/// An interned scope stack, which only the highlighter that produced it can
/// resolve, with [`Highlighter::scopes`].
///
/// This value type stays closed because it is an opaque interned handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Stack(pub(crate) u32);

impl Stack {
    /// Wraps an arena stack id.
    #[doc(hidden)]
    #[inline]
    #[must_use]
    pub const fn from_raw(id: u32) -> Self {
        Self(id)
    }

    /// Returns the raw arena stack id.
    #[doc(hidden)]
    #[inline]
    #[must_use]
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// Returns this interned stack's compact numeric identifier, unique within
    /// the [`Highlighter`] that produced it.
    #[inline]
    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0
    }
}

/// A lexer state between two lines: the contexts left open, such as a
/// string or a comment.
///
/// This value type stays closed because it is an opaque interned handle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct State(pub(crate) u32);

// Compile-time layout pins for hot value types.
#[cfg(target_pointer_width = "64")]
const _: () = assert!(
    size_of::<Token>() == 16,
    "Token must stay 16 bytes on 64-bit targets"
);
const _: () = assert!(size_of::<Stack>() == 4, "Stack must stay 4 bytes");
const _: () = assert!(size_of::<State>() == 4, "State must stay 4 bytes");
const _: () = assert!(size_of::<Color>() == 4, "Color must stay 4 bytes");
const _: () = assert!(size_of::<FontStyle>() == 1, "FontStyle must stay 1 byte");
const _: () = assert!(size_of::<Style>() <= 12, "Style must fit within 12 bytes");
const _: () = assert!(size_of::<LineReport>() == 2, "LineReport must stay 2 bytes");
