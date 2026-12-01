#!/usr/bin/env bash
#MISE description="Each rule-engine language's tables match its oracle/<language>-grammar.ts"
#MISE tools={bun="1.4.4"}
# Runs every rule-engine generator, oracle/<language>-grammar.ts.
# oracle/rule-grammar.ts is the library every generator shares, so it is skipped.
# oracle/php-family-grammar.ts is the library PHP's and Hack's generators share.
#
# Its tests in oracle/rule-grammar.test.ts run first.
# Each generator regenerates its language's tables under src/ in place.
# It formats them as `mise run format` does.
# Each also writes its patterns to codegen/patterns/<language>.json.
#
# Most read their start sets from codegen/starts/<language>.json.
# `mise run codegen` writes those from the patterns.
# PHP's, Blade's, Hack's and Julia's compute their own.
#
# The check fails when a file under src/ or codegen/patterns/ then differs from the committed one.
# The generators and their output cannot drift apart.
# Bun fetches Shiki from npm.
# The check is therefore not part of the offline verify.
set -euo pipefail

bun test oracle/rule-grammar.test.ts

for generator in oracle/*-grammar.ts; do
  case "$generator" in
    oracle/rule-grammar.ts | oracle/php-family-grammar.ts) continue ;;
  esac
  bun "$generator" >/dev/null
done
changed=$(git status --porcelain -- crates/nishiki-langs/src codegen/patterns)
if [ -n "$changed" ]; then
  echo "$changed" >&2
  echo "crates/nishiki-langs/src/ or codegen/patterns/ differs from what" \
    "the oracle/<language>-grammar.ts generators write; run each with bun" >&2
  exit 1
fi
