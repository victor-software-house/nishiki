#!/usr/bin/env bash
#MISE description="Build full and diff-only release WASM binaries for nishiki-sdk-wasm"
#MISE env={CARGO_TARGET_DIR = "target/sdk-wasm"}
set -euo pipefail

if ! command -v wasm-opt >/dev/null 2>&1; then
  echo "error: wasm-opt (binaryen) is required to build optimized release WASM binaries" >&2
  exit 1
fi

out_dir="${1:-target/sdk-wasm/dist}"
mkdir -p "$out_dir"

wasm_rustflags="${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS:-}"
wasm_rustflags="${wasm_rustflags:+${wasm_rustflags} }-C target-feature=+simd128"

build_variant() {
  local name="$1"
  shift
  CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="$wasm_rustflags" \
    cargo build --locked --release -p nishiki-sdk-wasm --target wasm32-unknown-unknown "$@"
  local src="${CARGO_TARGET_DIR}/wasm32-unknown-unknown/release/nishiki_sdk_wasm.wasm"
  local dst="${out_dir}/${name}.wasm"
  wasm-opt -Oz --enable-simd "$src" -o "$dst"
  ls -lh "$dst"
}

build_variant "nishiki-sdk"
build_variant "nishiki-diff" --no-default-features --features diff
