#!/usr/bin/env bash
#MISE description="Lint with nishiki::unstable, and run its doctests"
#MISE wait_for=["doc"]
# nishiki::unstable compiles only with --cfg nishiki_unstable.
# Its own target directory keeps the cfg's builds from replacing lint's.
set -euo pipefail

export CARGO_TARGET_DIR="target/unstable"
export RUSTFLAGS="--cfg nishiki_unstable"
export RUSTDOCFLAGS="--cfg nishiki_unstable"

common=(--locked --all-features)
cargo clippy "${common[@]}" --workspace --all-targets -- -D warnings
cargo test "${common[@]}" --package nishiki --doc --no-fail-fast -- unstable
