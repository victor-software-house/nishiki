#!/usr/bin/env bash
#MISE description="Build rustdoc for the requested feature mode and deny warnings"
#USAGE arg "<mode>" help="Feature mode to document" {
#USAGE   choices "all" "default" "minimal"
#USAGE }
set -euo pipefail

PUBLISHED_CRATES=(nishiki nishiki-core nishiki-langs nishiki-textmate)

mode="${usage_mode?}"
export RUSTDOCFLAGS="--cfg docsrs -D warnings"

args=()
case "$mode" in
  all)
    export CARGO_TARGET_DIR="target/rustdoc"
    args=(--workspace --all-features)
    ;;
  default)
    export CARGO_TARGET_DIR="target/rustdoc-default"
    for crate in "${PUBLISHED_CRATES[@]}"; do
      args+=(-p "$crate")
    done
    ;;
  minimal)
    export CARGO_TARGET_DIR="target/rustdoc-minimal"
    args=(--no-default-features)
    for crate in "${PUBLISHED_CRATES[@]}"; do
      args+=(-p "$crate")
    done
    ;;
  *)
    echo "unknown doc mode: $mode" >&2
    exit 2
    ;;
esac

# Pre-create per-crate doc directories so parallel rustdoc builds do not race.
for crate in "${PUBLISHED_CRATES[@]}"; do
  mkdir -p "${CARGO_TARGET_DIR}/doc/${crate//-/_}"
done

cargo "+${RUST_NIGHTLY}" doc --locked --no-deps "${args[@]}"
