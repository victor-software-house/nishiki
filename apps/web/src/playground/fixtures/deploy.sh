#!/usr/bin/env bash
set -euo pipefail

readonly TARGET="wasm32-unknown-unknown"
readonly OUT="apps/web/public/nishiki.wasm"

cargo build -p nishiki-wasm --target "$TARGET" --profile wasm-release --target-dir apps/web/wasm/target
cp "apps/web/wasm/target/$TARGET/wasm-release/nishiki_wasm.wasm" "$OUT"
printf 'built %s (%s bytes)\n' "$OUT" "$(wc -c < "$OUT")"
