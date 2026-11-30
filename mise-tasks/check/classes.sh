#!/usr/bin/env bash
#MISE description="The character classes' facts are what oracle/classes.ts measures"
#MISE tools={bun="1.4.4"}
# oracle/classes.ts writes its fact file in place, and the check fails if the
# result differs from the committed file.
# codegen/ builds src/classes/table.rs from those facts, which verify checks
# via `mise run codegen -- --check`.
#
# Because Bun fetches Shiki from npm, this check sits outside offline verify.
set -euo pipefail

files=(oracle/facts/classes.json)
bun oracle/classes.ts >/dev/null
changed=$(git status --porcelain -- "${files[@]}")
if [ -n "$changed" ]; then
  echo "$changed" >&2
  echo "these files differ from what oracle/classes.ts writes; run bun oracle/classes.ts" >&2
  exit 1
fi
