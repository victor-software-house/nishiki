#!/usr/bin/env bash
set -euo pipefail

readonly TARGET="wasm32-unknown-unknown"
readonly OUT="apps/web/public/nishiki.wasm"

cargo build --manifest-path apps/web/wasm/Cargo.toml --target "$TARGET" --release
cp "apps/web/wasm/target/$TARGET/release/nishiki_wasm.wasm" "$OUT"
printf 'built %s (%s bytes)\n' "$OUT" "$(wc -c < "$OUT")"
