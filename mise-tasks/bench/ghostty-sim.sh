#!/usr/bin/env bash
#MISE description="Launch the live ghostty-web 0.4.0 streaming simulator"
set -euo pipefail
bun bench/ghostty-sim/serve.ts "$@"
