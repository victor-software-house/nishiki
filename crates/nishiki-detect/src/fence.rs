//! Margin-gated language lock-in for untagged streamed Markdown code fences.
//!
//! When an untagged fence (` ```\n `) streams in line by line, callers feed
//! accumulated fence body text into [`UntaggedFenceTracker::observe`].
//! Comment-only prefixes and low-margin snippets stay
//! [`FenceDecision::Pending`] until confidence and margin pass
//! [`FenceLockConfig`], then lock once.

use crate::{
    Detection, Detector,
    content::{detect_prefix, skip_leading_comments},
    lookup::is_allowed,
};

/// Lock-in thresholds for [`UntaggedFenceTracker`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct FenceLockConfig {
    /// Minimum top-1 minus top-2 score margin (`0.0..=1.0`) required to lock a
    /// content-classified language.
    pub margin: f32,
    /// Minimum calibrated confidence (`0.0..=1.0`) required to lock a
    /// content-classified language.
    pub confidence: f32,
    /// Minimum non-comment code bytes required before content classification
    /// may lock.
    pub min_code_bytes: usize,
}

impl Default for FenceLockConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl FenceLockConfig {
    /// Creates default lock-in thresholds (`margin = 0.20`,
    /// `confidence = 0.65`, `min_code_bytes = 24`).
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            margin: 0.20,
            confidence: 0.65,
            min_code_bytes: 24,
        }
    }

    /// Creates a [`FenceLockConfigBuilder`] seeded with
    /// [`FenceLockConfig::new`].
    #[inline]
    #[must_use]
    pub const fn builder() -> FenceLockConfigBuilder {
        FenceLockConfigBuilder { inner: Self::new() }
    }

    /// Converts these thresholds back into a builder.
    #[inline]
    #[must_use]
    pub const fn to_builder(self) -> FenceLockConfigBuilder {
        FenceLockConfigBuilder { inner: self }
    }
}

/// Builder for [`FenceLockConfig`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct FenceLockConfigBuilder {
    inner: FenceLockConfig,
}

impl FenceLockConfigBuilder {
    /// Sets [`FenceLockConfig::margin`].
    #[inline]
    #[must_use]
    pub const fn min_margin(mut self, margin: f32) -> Self {
        self.inner.margin = margin;
        self
    }

    /// Sets [`FenceLockConfig::confidence`].
    #[inline]
    #[must_use]
    pub const fn min_confidence(mut self, confidence: f32) -> Self {
        self.inner.confidence = confidence;
        self
    }

    /// Sets [`FenceLockConfig::min_code_bytes`].
    #[inline]
    #[must_use]
    pub const fn min_code_bytes(mut self, bytes: usize) -> Self {
        self.inner.min_code_bytes = bytes;
        self
    }

    /// Finalizes the [`FenceLockConfig`].
    #[inline]
    #[must_use]
    pub const fn build(self) -> FenceLockConfig {
        self.inner
    }
}

/// Outcome of observing an untagged Markdown fence prefix.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum FenceDecision {
    /// Signal is still comment-only, too short, or below lock-in margin.
    /// Keep lines muted so the fence never flashes a wrong language.
    Pending,
    /// Fence language is locked and will not change for later lines.
    Locked(Detection),
}

/// Stateful per-fence tracker that locks an untagged fence language once its
/// signal crosses [`FenceLockConfig`] thresholds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UntaggedFenceTracker {
    config: FenceLockConfig,
    locked: Option<Detection>,
}

impl UntaggedFenceTracker {
    /// Creates a tracker with `config`.
    #[inline]
    #[must_use]
    pub const fn new(config: FenceLockConfig) -> Self {
        Self {
            config,
            locked: None,
        }
    }

    /// Returns the active [`FenceLockConfig`].
    #[inline]
    #[must_use]
    pub const fn config(&self) -> FenceLockConfig {
        self.config
    }

    /// Returns the locked [`Detection`], if this fence has already locked.
    #[inline]
    #[must_use]
    pub const fn locked(&self) -> Option<Detection> {
        self.locked
    }

    /// Clears the lock state for reuse on a new fence.
    #[inline]
    pub fn reset(&mut self) {
        self.locked = None;
    }

    /// Observes the accumulated `fence_body` text (optionally scoped to
    /// `allowed` language ids or aliases) without heap allocations.
    pub fn observe(&mut self, fence_body: &str, allowed: Option<&[&str]>) -> FenceDecision {
        if let Some(hit) = self.locked {
            return FenceDecision::Locked(hit);
        }

        let detector = Detector::new();
        // Deterministic shebang, modeline, or document-prefix declaration
        // locks immediately when allowed.
        let deterministic = detector
            .detect_shebang(fence_body)
            .or_else(|| detector.detect_modeline(fence_body))
            .or_else(|| detect_prefix(fence_body))
            .filter(|hit| allowed.is_none_or(|list| is_allowed(hit.language, list)));

        // Comment-only prefixes or very short snippets stay pending.
        let hit = deterministic.or_else(|| {
            let code_tail = skip_leading_comments(fence_body)?;
            (code_tail.trim().len() >= self.config.min_code_bytes).then_some(())?;
            let candidate = allowed.map_or_else(
                || detector.detect_content(fence_body),
                |list| detector.detect_content_in(fence_body, list),
            )?;
            (candidate.margin >= self.config.margin
                && candidate.confidence >= self.config.confidence)
                .then_some(candidate)
        });

        match hit {
            Some(hit) => {
                self.locked = Some(hit);
                FenceDecision::Locked(hit)
            }
            None => FenceDecision::Pending,
        }
    }
}
