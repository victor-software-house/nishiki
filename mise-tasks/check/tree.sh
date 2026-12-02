#!/usr/bin/env bash
#MISE description="Verify crate dependency boundaries stay acyclic and minimal"
#MISE tags=["check"]
# Ensures:
# - nishiki-core stays free of regex-automata and nishiki-langs;
# - nishiki-langs stays free of serde by default, and free of serde_json,
#   regex-automata, and nishiki-textmate under all features;
# - nishiki-textmate stays free of nishiki-langs.
set -euo pipefail

forbid() {
  local pkg=$1
  local features=$2
  shift 2
  local tree
  # shellcheck disable=SC2086
  tree=$(cargo tree --locked -p "$pkg" $features --edges normal --prefix none)
  for dep in "$@"; do
    if grep -qE "^${dep} v" <<<"$tree"; then
      echo "check:tree: $pkg must not depend on $dep (normal edges, $features)" >&2
      exit 1
    fi
  done
}

forbid nishiki-core --all-features regex-automata nishiki-langs
forbid nishiki-detect --all-features regex-automata regex-syntax nishiki-langs nishiki-textmate \
  nishiki-render serde serde_json
forbid nishiki-langs "" serde
forbid nishiki-langs --all-features serde_json regex-automata nishiki-textmate
forbid nishiki-render --all-features regex-automata nishiki-langs nishiki-textmate serde serde_json
forbid nishiki-textmate --all-features nishiki-langs
forbid nishiki-grammars --all-features nishiki-langs
forbid nishiki-themes --all-features \
  regex-automata regex-syntax nishiki-langs nishiki-textmate serde serde_json
echo "✔ crate dependency boundaries are clean"
