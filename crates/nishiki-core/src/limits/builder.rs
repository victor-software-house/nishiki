//! Builder for [`Limits`].

use super::{Limits, Work};

/// Builder for [`Limits`].
///
/// Starts from [`Limits::new`] (the defaults) when constructed via
/// [`Limits::builder`] or [`LimitsBuilder::default`], or from no limits via
/// [`LimitsBuilder::unlimited`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LimitsBuilder {
    pub(super) limits: Limits,
}

impl LimitsBuilder {
    /// Starts a builder from [`Limits::new`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            limits: Limits::new(),
        }
    }

    /// Starts a builder from [`Limits::unlimited`].
    #[must_use]
    pub const fn unlimited() -> Self {
        Self {
            limits: Limits::unlimited(),
        }
    }

    /// Sets [`Limits::line_bytes`].
    #[must_use]
    pub const fn line_bytes(mut self, line_bytes: Option<usize>) -> Self {
        self.limits.line_bytes = line_bytes;
        self
    }

    /// Sets [`Limits::work`].
    #[must_use]
    pub const fn work(mut self, work: Option<Work>) -> Self {
        self.limits.work = work;
        self
    }

    /// Sets [`Limits::depth`].
    #[must_use]
    pub const fn depth(mut self, depth: Option<usize>) -> Self {
        self.limits.depth = depth;
        self
    }

    /// Sets [`Limits::nodes`].
    #[must_use]
    pub const fn nodes(mut self, nodes: Option<usize>) -> Self {
        self.limits.nodes = nodes;
        self
    }

    /// Sets [`Limits::max_end_patterns`].
    #[must_use]
    pub const fn max_end_patterns(mut self, max_end_patterns: Option<usize>) -> Self {
        self.limits.max_end_patterns = max_end_patterns;
        self
    }

    /// Sets [`Limits::max_regex_instructions`].
    #[must_use]
    pub const fn max_regex_instructions(mut self, max_regex_instructions: Option<usize>) -> Self {
        self.limits.max_regex_instructions = max_regex_instructions;
        self
    }

    /// Sets [`Limits::max_regex_calls`].
    #[must_use]
    pub const fn max_regex_calls(mut self, max_regex_calls: Option<usize>) -> Self {
        self.limits.max_regex_calls = max_regex_calls;
        self
    }

    /// Sets [`Limits::max_type_depth`].
    #[must_use]
    pub const fn max_type_depth(mut self, max_type_depth: Option<usize>) -> Self {
        self.limits.max_type_depth = max_type_depth;
        self
    }

    /// Sets [`Limits::max_qualified_segments`].
    #[must_use]
    pub const fn max_qualified_segments(mut self, max_qualified_segments: Option<usize>) -> Self {
        self.limits.max_qualified_segments = max_qualified_segments;
        self
    }

    /// Sets [`Limits::max_loop_iterations`].
    #[must_use]
    pub const fn max_loop_iterations(mut self, max_loop_iterations: Option<usize>) -> Self {
        self.limits.max_loop_iterations = max_loop_iterations;
        self
    }

    /// Finishes the builder and returns [`Limits`].
    #[must_use]
    pub const fn build(self) -> Limits {
        self.limits
    }
}

impl Default for LimitsBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl From<Limits> for LimitsBuilder {
    fn from(limits: Limits) -> Self {
        Self { limits }
    }
}
