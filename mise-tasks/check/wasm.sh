#!/usr/bin/env bash
#MISE description="Verify nishiki-core compiles for wasm32-unknown-unknown"
#MISE env={CARGO_TARGET_DIR = "target/wasm"}
set -euo pipefail

cargo check --locked -p nishiki-core --target wasm32-unknown-unknown --no-default-features
cargo check --locked -p nishiki-core --target wasm32-unknown-unknown --all-features
cargo check --locked -p nishiki-detect --target wasm32-unknown-unknown --all-features
cargo check --locked -p nishiki-themes --target wasm32-unknown-unknown --no-default-features
cargo check --locked -p nishiki-render --target wasm32-unknown-unknown --all-features
cargo check --locked -p nishiki --target wasm32-unknown-unknown --features all,ansi,detect,grammars,html,textmate,themes
cargo check --locked -p nishiki-sdk-wasm --target wasm32-unknown-unknown
cargo check --locked -p nishiki-sdk-wasm --target wasm32-unknown-unknown --no-default-features
cargo check --locked -p nishiki-sdk-wasm --target wasm32-unknown-unknown --no-default-features --features diff
cargo check --locked -p nishiki-sdk-wasm --target wasm32-unknown-unknown --no-default-features --features highlight
