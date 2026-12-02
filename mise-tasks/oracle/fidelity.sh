#!/usr/bin/env bash
#MISE description="Write target/fidelity/: each grammar, its sample's scopes, the engine's tables"
#MISE depends=["check:bun-lockfile", "check:sources"]
# Reads Shiki's sample of every language Shiki bundles from the
# nishiki-sources checkout in NISHIKI_SOURCES, and writes what check:fidelity
# compares. Nothing it writes is committed.
set -euo pipefail
rm -rf target/fidelity
bun run oracle/fidelity.ts target/fidelity
