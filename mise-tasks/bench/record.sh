#!/usr/bin/env bash
#MISE description="Record a benchmark session under bench/results/<host-class>/<date>-<sha8>.json"
#MISE env={CARGO_TARGET_DIR = "target/bench"}
# Captures the Linux host's hardware specs dynamically on a clean tree
# (bench/AGENTS.md): `mise run bench:record`.
# bench/record.ts says what a session runs.
set -euo pipefail
bun bench/record.ts "$@"
