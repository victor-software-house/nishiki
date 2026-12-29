#!/usr/bin/env bash
#MISE description="Build full and diff-only release WASM binaries for nishiki-sdk-wasm"
#MISE env={CARGO_TARGET_DIR = "target/sdk-wasm"}
set -euo pipefail

out_dir="${1:-target/sdk-wasm/dist}"
mkdir -p "$out_dir"

build_variant() {
  local name="$1"
  shift
  RUSTFLAGS="-C target-feature=+simd128" \
    cargo build --locked --release -p nishiki-sdk-wasm --target wasm32-unknown-unknown "$@"
  local src="${CARGO_TARGET_DIR}/wasm32-unknown-unknown/release/nishiki_sdk_wasm.wasm"
  local dst="${out_dir}/${name}.wasm"
  if command -v wasm-opt >/dev/null 2>&1; then
    wasm-opt -Oz --enable-simd "$src" -o "$dst"
  else
    cp "$src" "$dst"
  fi
  ls -lh "$dst"
}

build_variant "nishiki-sdk"
build_variant "nishiki-diff" --no-default-features --features diff
