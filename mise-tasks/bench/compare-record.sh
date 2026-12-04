#!/usr/bin/env bash
#MISE description="Record a comparison under bench/compare/results/<host-class>/<date>-<sha8>.json"
#MISE env={CARGO_TARGET_DIR = "target/compare"}
# Captures the Linux host's hardware specs dynamically on a clean tree
# (bench/AGENTS.md).
# bench/compare/record.ts says what a session runs.
set -euo pipefail
bun bench/compare/record.ts "$@"
