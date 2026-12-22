//! nishiki's integration tests, linked as one binary.

mod alloc;
mod ansi_snapshots;
mod common;
mod fuzz;
mod grammars;
mod limits;
mod memory;
mod notices;
mod oracle;
mod sorted;
mod stream;
mod themes;

/// A highlighter can move between threads, be shared, and survive a caught
/// panic. A cell in its scratch would take away `Sync` and `RefUnwindSafe`,
/// which breaks the public API.
#[test]
fn a_highlighter_is_send_sync_and_unwind_safe() {
    use std::panic::{RefUnwindSafe, UnwindSafe};

    fn auto_traits<T: Send + Sync + UnwindSafe + RefUnwindSafe>() {}
    auto_traits::<nishiki::Highlighter<nishiki::Language>>();
    auto_traits::<nishiki::Document<nishiki::Language>>();
}
