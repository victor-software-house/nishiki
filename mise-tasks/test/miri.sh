#!/usr/bin/env bash
#MISE description="Run Miri over the one unsafe crate, nishiki-alloc-count"
# The library forbids unsafe code everywhere else, so Miri covers the
# repository's entire unsafe surface under both Stacked Borrows and Tree
# Borrows with strict provenance.
#
# Its target directory stays apart from lint's and test's, because Miri builds
# its own sysroot.
# Only the nightly toolchain carries the Miri component (`mise.toml`).
set -euo pipefail
export CARGO_TARGET_DIR=target/miri
MIRIFLAGS="-Zmiri-strict-provenance" \
  cargo "+${RUST_NIGHTLY}" miri test --locked -p nishiki-alloc-count
MIRIFLAGS="-Zmiri-strict-provenance -Zmiri-tree-borrows" \
  cargo "+${RUST_NIGHTLY}" miri test --locked -p nishiki-alloc-count
