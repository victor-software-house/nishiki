#!/usr/bin/env bash
#MISE description="The engine's test grammars are what oracle/engine-grammars.ts writes"
#MISE tools={bun="1.4.4"}
# oracle/engine-grammars.ts writes tests/engine/grammars/ in place: each
# grammar as indented JSON, its linked tables, and its sources.
# The check fails if any written file differs from the committed version.
#
# Because Bun fetches Shiki from npm, this check sits outside offline verify.
set -euo pipefail

bun oracle/engine-grammars.ts >/dev/null
changed=$(git status --porcelain -- tests/engine/grammars)
if [ -n "$changed" ]; then
  echo "$changed" >&2
  echo "tests/engine/grammars/ differs from what oracle/engine-grammars.ts writes;" \
    "run bun oracle/engine-grammars.ts" >&2
  exit 1
fi
