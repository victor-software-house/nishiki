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
        REBUILDS.with(Cell::get)
    }
    #[cfg(not(feature = "_resume-check"))]
    {
        false
    }
}

/// Sets whether lexers rebuild frames from the arena on this thread.
#[cfg(feature = "_resume-check")]
pub fn set_rebuilds(value: bool) {
    REBUILDS.with(|cell| cell.set(value));
}
