//! Fixed stack-buffer sizes and Shiki's Oniguruma call-depth bound for C++
//! matchers.
//! The configurable per-line limits live on [`Limits`](nishiki_core::Limits).

/// The deepest that self-calling groups (`\g<3>`) nest, as in Oniguruma.
/// Oniguruma lets a group call itself 19 times inside its own definition.
/// 20 levels of `<` or `[` therefore match, and a 21st fails.
/// Lowering `Limits::max_type_depth` bounds it sooner, and disabling
/// `Limits::max_type_depth` lifts this cap.
pub(crate) const MAX_CALL_DEPTH: usize = 20;

/// Stack buffer capacity for attribute ends (`[[…]]`, `__attribute__((…))`,
/// `__declspec(…)`, `alignas(…)`), bounded further by
/// `Limits::max_qualified_segments`.
pub(crate) const MAX_ENDS: usize = 16;

/// Stack buffer capacity for comment-run backtracking between two tokens,
/// bounded further by `Limits::max_qualified_segments`.
pub(crate) const MAX_COMMENT_RUNS: usize = 8;
