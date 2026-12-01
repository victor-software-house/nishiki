//! Unstable primitives re-exported under `nishiki::unstable`.
//!
//! This module compiles only with `--cfg nishiki_unstable` and is exempt from
//! semver.

#![cfg_attr(
    docsrs,
    doc(auto_cfg(hide(feature, values("_classes", "_resume-check"))))
)]

pub use crate::arena::Arena;
pub use crate::classes::{is_space, is_word};
pub use crate::scope::{Keyed, Scope, Scopes};
