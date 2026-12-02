//! Zero-allocation language detection for
//! [nishiki](https://github.com/victor-software-house/nishiki).
//!
//! [`Detector`] inspects signals from strongest to weakest certainty:
//!
//! 1. exact filename (`Dockerfile`, `Makefile`, `Cargo.lock`, `.bashrc`);
//! 2. compound extension (`.d.ts`, `.blade.php`, `.html.erb`);
//! 3. file extension covering every Shiki language;
//! 4. `#!` shebang (including `/usr/bin/env -S` and versioned interpreters);
//! 5. editor modeline (Vim, Emacs, and Kate in the first or last five lines);
//! 6. shell command redirection or file-printing command (`cat > deploy.py
//!    <<'EOF'`, `tee x.ts`, `head foo.rs`);
//! 7. single-pass `<= 4 KiB` quantized `int8` content classification with
//!    leading comment-header skipping.
//!
//! The crate depends only on [`nishiki_core`], performs no IO, denies unsafe
//! code, and compiles cleanly for `wasm32-unknown-unknown`.

#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(test)]
#[global_allocator]
static ALLOCATOR: nishiki_alloc_count::CountingAllocator = nishiki_alloc_count::CountingAllocator;

mod content;
mod fence;
mod filename;
mod lookup;
#[rustfmt::skip]
mod model;
mod modeline;
mod shebang;
mod shell;
#[rustfmt::skip]
mod shiki_table;
#[cfg(test)]
mod tests;

pub use fence::{FenceDecision, FenceLockConfig, FenceLockConfigBuilder, UntaggedFenceTracker};
use nishiki_core::SyntaxIdentity;

/// Which signal produced a [`Detection`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DetectionSource {
    /// Exact filename match (such as `Dockerfile`, `Makefile`, or `.bashrc`).
    Filename,
    /// Compound extension match (such as `.d.ts`, `.blade.php`, or
    /// `.html.erb`).
    CompoundExtension,
    /// Single file extension match (such as `.rs` or `.py`).
    Extension,
    /// Direct Shiki language id or alias lookup.
    Alias,
    /// Interpreter parsed from a leading `#!` shebang line.
    Shebang,
    /// Vim, Emacs, or Kate editor modeline in the first or last five lines.
    Modeline,
    /// Target filename extracted from a shell redirection or file-printing
    /// command.
    ShellCommand,
    /// Statistical content classifier score.
    Content,
}

/// Result of language detection from [`Detector`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Detection {
    /// Canonical Shiki language id (such as `"python"` or `"shellscript"`).
    pub language: &'static str,
    /// Root `TextMate` grammar scope for [`Detection::language`], when known.
    pub scope: Option<&'static str>,
    /// Confidence score in `0.0..=1.0` (`1.0` for deterministic signals).
    pub confidence: f32,
    /// Score margin between the top-1 and top-2 candidates (`1.0` for
    /// deterministic signals).
    pub margin: f32,
    /// Which signal produced this detection.
    pub source: DetectionSource,
}

impl Detection {
    /// Creates a deterministic detection (`confidence = 1.0`, `margin = 1.0`).
    #[inline]
    #[must_use]
    pub const fn deterministic(
        language: &'static str,
        scope: Option<&'static str>,
        source: DetectionSource,
    ) -> Self {
        Self {
            language,
            scope,
            confidence: 1.0,
            margin: 1.0,
            source,
        }
    }

    /// Creates a scored detection with explicit `confidence` and `margin`.
    #[inline]
    #[must_use]
    pub const fn scored(
        language: &'static str,
        scope: Option<&'static str>,
        confidence: f32,
        margin: f32,
        source: DetectionSource,
    ) -> Self {
        Self {
            language,
            scope,
            confidence,
            margin,
            source,
        }
    }

    /// Canonical Shiki language id.
    #[inline]
    #[must_use]
    pub const fn language(&self) -> &'static str {
        self.language
    }

    /// Root `TextMate` grammar scope, when known.
    #[inline]
    #[must_use]
    pub const fn scope(&self) -> Option<&'static str> {
        self.scope
    }

    /// Confidence score in `0.0..=1.0`.
    #[inline]
    #[must_use]
    pub const fn confidence(&self) -> f32 {
        self.confidence
    }

    /// Top-1 minus top-2 score margin.
    #[inline]
    #[must_use]
    pub const fn margin(&self) -> f32 {
        self.margin
    }

    /// Signal that produced this detection.
    #[inline]
    #[must_use]
    pub const fn source(&self) -> DetectionSource {
        self.source
    }

    /// Function-free [`SyntaxIdentity`] metadata for the detected language.
    #[inline]
    #[must_use]
    pub const fn identity(&self) -> SyntaxIdentity {
        SyntaxIdentity {
            id: self.language,
            grammar_scope: match self.scope {
                Some(scope) => scope,
                None => "",
            },
            halts: false,
            pops_host: false,
            reads_scopes: &[],
        }
    }
}

/// Stateless, zero-allocation language detector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Detector {
    _private: (),
}

impl Detector {
    /// Creates a new [`Detector`].
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self { _private: () }
    }

    /// Resolves any Shiki language id or alias (ASCII case-insensitive) to its
    /// canonical Shiki id.
    #[expect(
        clippy::unused_self,
        reason = "method receiver keeps Detector extensible without breaking callers"
    )]
    #[inline]
    #[must_use]
    pub fn canonical_id(self, name: &str) -> Option<&'static str> {
        lookup::canonical_id(name)
    }

    /// Returns the root `TextMate` scope for a canonical Shiki language id or
    /// alias.
    #[expect(
        clippy::unused_self,
        reason = "method receiver keeps Detector extensible without breaking callers"
    )]
    #[inline]
    #[must_use]
    pub fn scope_of(self, name: &str) -> Option<&'static str> {
        let id = lookup::canonical_id(name)?;
        lookup::scope_of(id)
    }

    /// Returns function-free [`SyntaxIdentity`] metadata for a canonical Shiki
    /// language id or alias.
    #[expect(
        clippy::unused_self,
        reason = "method receiver keeps Detector extensible without breaking callers"
    )]
    #[inline]
    #[must_use]
    pub fn identity_of(self, name: &str) -> Option<SyntaxIdentity> {
        lookup::identity_of(name)
    }

    /// Resolves a Shiki language id or alias into a [`Detection`].
    #[expect(
        clippy::unused_self,
        reason = "method receiver keeps Detector extensible without breaking callers"
    )]
    #[inline]
    #[must_use]
    pub fn detect_alias(self, name: &str) -> Option<Detection> {
        let id = lookup::canonical_id(name)?;
        Some(Detection::deterministic(
            id,
            lookup::scope_of(id),
            DetectionSource::Alias,
        ))
    }

    /// Detects a language from a file path or file name without touching the
    /// filesystem.
    #[expect(
        clippy::unused_self,
        reason = "method receiver keeps Detector extensible without breaking callers"
    )]
    #[inline]
    #[must_use]
    pub fn detect_filename(self, path: &str) -> Option<Detection> {
        filename::detect(path)
    }

    /// Detects a language from a leading `#!` shebang line.
    #[expect(
        clippy::unused_self,
        reason = "method receiver keeps Detector extensible without breaking callers"
    )]
    #[inline]
    #[must_use]
    pub fn detect_shebang(self, text: &str) -> Option<Detection> {
        shebang::detect(text)
    }

    /// Detects a language from a Vim, Emacs, or Kate editor modeline in the
    /// first or last five lines of `text`.
    #[expect(
        clippy::unused_self,
        reason = "method receiver keeps Detector extensible without breaking callers"
    )]
    #[inline]
    #[must_use]
    pub fn detect_modeline(self, text: &str) -> Option<Detection> {
        modeline::detect(text)
    }

    /// Detects the target language of a shell command that writes a
    /// here-document to a file or prints a file (such as
    /// `cat > deploy.py <<'EOF'`, `tee x.ts`, or `head foo.rs`).
    #[expect(
        clippy::unused_self,
        reason = "method receiver keeps Detector extensible without breaking callers"
    )]
    #[inline]
    #[must_use]
    pub fn detect_shell_command(self, command: &str) -> Option<Detection> {
        shell::detect(command)
    }

    /// Classifies `text` by content using the single-pass `<= 4 KiB` quantized
    /// `int8` classifier with leading comment-header skipping.
    #[expect(
        clippy::unused_self,
        reason = "method receiver keeps Detector extensible without breaking callers"
    )]
    #[inline]
    #[must_use]
    pub fn detect_content(self, text: &str) -> Option<Detection> {
        content::detect(text)
    }

    /// Like [`Detector::detect_content`], restricted to candidate language ids
    /// (or aliases) listed in `allowed` with zero allocations.
    #[expect(
        clippy::unused_self,
        reason = "method receiver keeps Detector extensible without breaking callers"
    )]
    #[inline]
    #[must_use]
    pub fn detect_content_in(self, text: &str, allowed: &[&str]) -> Option<Detection> {
        content::detect_in(text, allowed)
    }

    /// Runs the full evidence ladder over an optional `filename` and `text`:
    /// filename, shebang, modeline, then content classification.
    #[inline]
    #[must_use]
    pub fn detect(self, filename: Option<&str>, text: &str) -> Option<Detection> {
        if let Some(path) = filename
            && let Some(hit) = self.detect_filename(path)
        {
            return Some(hit);
        }
        if let Some(hit) = self.detect_shebang(text) {
            return Some(hit);
        }
        if let Some(hit) = self.detect_modeline(text) {
            return Some(hit);
        }
        self.detect_content(text)
    }

    /// Like [`Detector::detect`], restricted to candidate language ids (or
    /// aliases) listed in `allowed`.
    #[inline]
    #[must_use]
    pub fn detect_in(
        self,
        filename: Option<&str>,
        text: &str,
        allowed: &[&str],
    ) -> Option<Detection> {
        if let Some(path) = filename
            && let Some(hit) = self.detect_filename(path)
            && lookup::is_allowed(hit.language, allowed)
        {
            return Some(hit);
        }
        if let Some(hit) = self.detect_shebang(text)
            && lookup::is_allowed(hit.language, allowed)
        {
            return Some(hit);
        }
        if let Some(hit) = self.detect_modeline(text)
            && lookup::is_allowed(hit.language, allowed)
        {
            return Some(hit);
        }
        self.detect_content_in(text, allowed)
    }
}

/// The README's example, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))]
struct ReadmeDoctests;

const fn assert_send_sync<T: Send + Sync>() {}

const _: () = {
    assert_send_sync::<DetectionSource>();
    assert_send_sync::<Detection>();
    assert_send_sync::<Detector>();
    assert_send_sync::<FenceLockConfig>();
    assert_send_sync::<FenceLockConfigBuilder>();
    assert_send_sync::<FenceDecision>();
    assert_send_sync::<UntaggedFenceTracker>();
};
