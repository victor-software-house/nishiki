#!/usr/bin/env bash
#MISE description="Run the high-throughput ANSI streaming simulator"
#MISE env={CARGO_TARGET_DIR = "target/bench"}
set -euo pipefail
cargo run --quiet --locked --release --manifest-path bench/Cargo.toml \
  --bin stream-sim -- "$@"
