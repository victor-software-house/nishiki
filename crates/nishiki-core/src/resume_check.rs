//! Test-only toggle forcing rule-engine and shell lexers to rebuild open
//! frames from the arena on every line instead of reusing kept frames.
//!
//! Compiled out completely unless the internal `_resume-check` feature is
//! enabled by workspace dev-dependencies.

#[cfg(feature = "_resume-check")]
use std::cell::Cell;

#[cfg(feature = "_resume-check")]
thread_local! {
    static REBUILDS: Cell<bool> = const { Cell::new(false) };
}

/// Whether lexers should rebuild frames from the arena on this thread.
#[inline]
#[must_use]
pub fn rebuilds() -> bool {
    #[cfg(feature = "_resume-check")]
    {
        REBUILDS.get()
    }
    #[cfg(not(feature = "_resume-check"))]
    {
        false
    }
}

/// Where a lexer takes the open rules of the last line from.
#[cfg(feature = "_resume-check")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frames {
    /// The arena, on every line.
    Rebuilt,
    /// The frames it kept.
    Kept,
}

/// Sets where lexers take their frames from on this thread.
#[cfg(feature = "_resume-check")]
pub fn set_frames(frames: Frames) {
    REBUILDS.set(frames == Frames::Rebuilt);
}
