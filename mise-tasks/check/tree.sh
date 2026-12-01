#!/usr/bin/env bash
#MISE description="Verify crate dependency boundaries stay acyclic and minimal"
# Ensures:
# - nishiki-core stays free of regex-automata and nishiki-langs;
# - nishiki-langs stays free of serde, serde_json, regex-automata, and nishiki-textmate;
# - nishiki-textmate stays free of nishiki-langs.
set -euo pipefail

forbid() {
  local pkg=$1
  shift
  local tree
  tree=$(cargo tree --locked -p "$pkg" --all-features --edges normal --prefix none)
  for dep in "$@"; do
    if grep -qE "^${dep} v" <<<"$tree"; then
      echo "check:tree: $pkg must not depend on $dep (normal edges)" >&2
      exit 1
    fi
  done
}

forbid nishiki-core regex-automata nishiki-langs
forbid nishiki-langs serde serde_json regex-automata nishiki-textmate
forbid nishiki-textmate nishiki-langs
echo "✔ crate dependency boundaries are clean"
