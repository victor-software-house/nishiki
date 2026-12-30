//! Lean, zero-copy WebAssembly SDK bridge for
//! [nishiki](https://github.com/victor-software-house/nishiki).
//!
//! This crate exposes a flat `u32`-buffer C ABI in [`abi`] backed by the safe
//! Rust [`SdkEngine`] type.
//! Hot-path highlighting and diff calls write packed `u32` tuples into
//! reusable linear-memory buffers without JSON serialization.

#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod abi;
#[cfg(feature = "diff")]
mod diff;
#[cfg(feature = "highlight")]
mod highlight;
mod state;

#[cfg(feature = "diff")]
pub use diff::{
    DIFF_FLAG_ALGORITHM_MASK, DIFF_FLAG_ALGORITHM_MYERS, DIFF_FLAG_ALGORITHM_PATIENCE,
    DIFF_FLAG_ALGORITHM_WU, DIFF_FLAG_DISABLE_SLIDER, DIFF_FLAG_ENABLE_MOVES,
    DIFF_FLAG_INCLUDE_EOF_FLAGS, DIFF_FLAG_INTRALINE_CHAR, DIFF_FLAG_INTRALINE_MASK,
    DIFF_FLAG_INTRALINE_OFF, DIFF_FLAG_WHITESPACE_ALL, DIFF_FLAG_WHITESPACE_MASK,
    DIFF_FLAG_WHITESPACE_TRAILING, DIFF_LINE_FLAG_NEW_MISSING_NEWLINE,
    DIFF_LINE_FLAG_OLD_MISSING_NEWLINE, DIFF_LINE_OP_MASK,
};
#[cfg(feature = "highlight")]
pub use highlight::{
    STYLE_FLAG_BOLD, STYLE_FLAG_HAS_BG, STYLE_FLAG_ITALIC, STYLE_FLAG_STRIKETHROUGH,
    STYLE_FLAG_UNDERLINE,
};
pub use state::SdkEngine;

/// Current binary ABI version returned by [`abi::nk_abi_version`].
pub const ABI_VERSION: u32 = 4;

/// Sentinel ID returned when a language, theme, or registration fails.
pub const NOT_FOUND: u32 = u32::MAX;

/// Base ID assigned to custom runtime-registered themes and grammars.
pub const CUSTOM_ID_BASE: u32 = 0x8000_0000;

/// Number of `u32` words per token record:
/// `[byte_start, byte_end, fg_rgba, style_flags, bg_rgba]`.
pub const TOKEN_STRIDE: usize = 5;

/// Number of `u32` words per diff line record:
/// `[op_and_flags, old_line, new_line, byte_start, byte_len, span_start_idx,
/// span_count, old_byte_start, old_byte_len]`.
///
/// `op_and_flags` stores the [`EditOp`](nishiki::diff::EditOp) code in bits
/// `0..2` (`DIFF_LINE_OP_MASK`), `DIFF_LINE_FLAG_OLD_MISSING_NEWLINE` in bit
/// `2`, and `DIFF_LINE_FLAG_NEW_MISSING_NEWLINE` in bit `3`.
pub const DIFF_LINE_STRIDE: usize = 9;

/// Number of `u32` words per diff hunk record:
/// `[old_start, old_count, new_start, new_count, line_start_idx, line_count]`.
pub const DIFF_HUNK_STRIDE: usize = 6;

/// Number of `u32` words per record of one intraline byte span: `[start, end]`.
pub const DIFF_SPAN_STRIDE: usize = 2;

/// Number of `u32` words per moved block record:
/// `[old_start, new_start, line_count]`.
pub const DIFF_MOVE_STRIDE: usize = 3;

/// Number of `u32` words in the diff stats summary:
/// `[additions, deletions, unchanged, hunk_count]`.
pub const DIFF_STATS_LEN: usize = 4;
