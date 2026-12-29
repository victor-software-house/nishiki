#!/usr/bin/env bash
#MISE description="Verify packaged crates include README and licences and exclude grammars"
#MISE tags=["check"]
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

for crate in \
  nishiki-core \
  nishiki-detect \
  nishiki-diff \
  nishiki-grammars \
  nishiki-langs \
  nishiki-render \
  nishiki-textmate \
  nishiki-themes
do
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

for notice_crate in nishiki-grammars nishiki-themes; do
  notice_listed=$(cargo package --list --locked --allow-dirty -p "$notice_crate")
  if ! grep -qxF "THIRD-PARTY-NOTICES.md" <<<"$notice_listed"; then
    echo "$notice_crate lacks THIRD-PARTY-NOTICES.md" >&2
    exit 1
  fi
  if ! cmp -s "THIRD-PARTY-NOTICES.md" "crates/$notice_crate/THIRD-PARTY-NOTICES.md"; then
    echo "crates/$notice_crate/THIRD-PARTY-NOTICES.md differs from THIRD-PARTY-NOTICES.md" >&2
    exit 1
  fi
done
