#!/usr/bin/env bash
#MISE description="Every Cargo.lock records nishiki's current version"
# A version bump leaves every Cargo.lock that records workspace crates stale.
# codegen/, bench/, and bench/compare/ are separate workspaces whose tasks pass
# --locked. The Version PR runs this task after each bump (.ctl/ver.yaml).
set -euo pipefail

cargo update --workspace

workspace_crates=$(
  cargo metadata --no-deps --format-version 1 | jq '[.packages[].name]'
)

update_manifest() {
  local manifest=$1
  local pkg
  local -a flags=()
  jq_filter='[.packages[] | select(.source == null) | .name
    | select(. as $n | $ws | index($n))] | unique[]'
  while IFS= read -r pkg; do
    [ -n "$pkg" ] || continue
    flags+=(-p "$pkg")
  done < <(
    cargo metadata --format-version 1 --manifest-path "$manifest" \
      | jq -r --argjson ws "$workspace_crates" "$jq_filter"
  )
  if [ "${#flags[@]}" -gt 0 ]; then
    cargo update --manifest-path "$manifest" "${flags[@]}"
  fi
}

for manifest in \
  apps/web/wasm/Cargo.toml \
  codegen/Cargo.toml \
  bench/Cargo.toml \
  bench/compare/Cargo.toml \
  bench/compare/arborium/Cargo.toml \
  bench/compare/lumis/Cargo.toml; do
  update_manifest "$manifest"
done
