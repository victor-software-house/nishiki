//! Paths that the integration tests share.

use std::path::{Path, PathBuf};

/// The path of `relative`, which is relative to the repository root.
///
/// `.cargo/config.toml` sets the root in `NISHIKI_WORKSPACE_ROOT`.
/// Without it, the root is the parent of this package.
pub(crate) fn repository_path(relative: &str) -> PathBuf {
    option_env!("NISHIKI_WORKSPACE_ROOT")
        .map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join(".."),
            PathBuf::from,
        )
        .join(relative)
}
