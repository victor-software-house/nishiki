//! The bounds the C++ matchers put on their own recursion and backtracking.
//! The per-line limits (length, work, depth, nodes) are the highlighter's
//! [`Limits`](nishiki_core::Limits).

/// How many iterations of a loop that a matcher writes as recursion it
/// follows.
/// A loop of more is read as ending there.
/// A hostile line therefore cannot exhaust the stack or make the candidates
/// of a loop grow without bound.
pub(crate) const MAX_LOOPS: u32 = 64;

/// The deepest that self-calling groups (`\g<3>`) nest, as in Oniguruma.
/// Oniguruma lets a group call itself 19 times inside its own definition.
/// 20 levels of `<` or `[` therefore match, and a 21st fails.
/// That limit of Shiki's regex engine also bounds the matchers' recursion.
pub(crate) const MAX_CALL_DEPTH: usize = 20;

/// How many ends of an attribute (`[[…]]`, `__attribute__((…))`,
/// `__declspec(…)`, `alignas(…)`) a matcher tries.
/// The lazy `.*?` of the expression gives the next one each time the rest
/// fails.
/// A line with more than this many closings is read as having no later ones.
pub(crate) const MAX_ENDS: usize = 16;

/// How many ways a run of comments between two tokens is tried, the longest
/// first.
/// The expression takes every comment and gives them back one at a time
/// when the rest fails.
/// After this many it gives back no more.
pub(crate) const MAX_COMMENT_RUNS: usize = 8;

/// How many capture groups are lexed again with a rule's patterns inside one
/// another, as a scope chain's (`a::b::c::`) groups are.
/// Each level is a call of the lexer.
/// The bound keeps a hostile line from exhausting the stack, even with no
/// depth limit.
/// A deeper group keeps its own scopes, and its text is not lexed again.
pub(crate) const MAX_NESTED: u32 = 64;
