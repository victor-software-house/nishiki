#!/usr/bin/env bash
#MISE description="This repository's own checks"
#MISE depends=[
#MISE   "check:bench-report",
#MISE   "check:bun-imports",
#MISE   "check:corpus",
#MISE   "check:feature-lines",
#MISE   "check:file-size",
#MISE   "check:layout",
#MISE   "check:literals",
#MISE   "check:tiers",
#MISE   "check:traces",
#MISE   "check:tree",
#MISE ]
# Each published crate includes its README and licence texts, and stays free of
# bundled grammars outside nishiki-grammars.
set -euo pipefail

listed=$(cargo package --list --locked --allow-dirty -p nishiki)
for file in README.md LICENSE-APACHE LICENSE-MIT THIRD-PARTY-NOTICES.md; do
  if ! grep -qxF "$file" <<<"$listed"; then
    echo "the packaged crate lacks $file; add it to include in crates/nishiki/Cargo.toml" >&2
    exit 1
  fi
  if ! cmp -s "$file" "crates/nishiki/$file"; then
    echo "crates/nishiki/$file differs from $file" >&2
    exit 1
  fi
done

# The facade crate contains src/ and its root files, and no grammar.
# Cargo adds Cargo.toml.orig, Cargo.lock and .cargo_vcs_info.json itself.
root=(
  .cargo_vcs_info.json
  Cargo.lock
  Cargo.toml
  Cargo.toml.orig
  LICENSE-APACHE
  LICENSE-MIT
  README.md
  THIRD-PARTY-NOTICES.md
)
outside=$(grep -v '^src/' <<<"$listed" | grep -vxF -f <(printf '%s\n' "${root[@]}") || true)
grammars=$(grep -E '^src/.*\.(json|plist|tmLanguage)$' <<<"$listed" || true)
packaged=$(printf '%s\n%s\n' "$outside" "$grammars" | grep -v '^$' || true)
if [[ -n "$packaged" ]]; then
  echo "the packaged crate contains a file outside src/ and the root's own, or a grammar:" >&2
  echo "$packaged" >&2
  echo "drop it from include in crates/nishiki/Cargo.toml" >&2
  exit 1
fi

for crate in nishiki-core nishiki-langs nishiki-textmate; do
  crate_listed=$(cargo package --list --locked --allow-dirty -p "$crate")
  for file in README.md LICENSE-APACHE LICENSE-MIT; do
    if ! grep -qxF "$file" <<<"$crate_listed"; then
      echo "$crate lacks $file; add it to include in crates/$crate/Cargo.toml" >&2
      exit 1
    fi
  done
  for licence in LICENSE-APACHE LICENSE-MIT; do
    if ! cmp -s "$licence" "crates/$crate/$licence"; then
      echo "crates/$crate/$licence differs from $licence" >&2
      exit 1
    fi
  done
done
