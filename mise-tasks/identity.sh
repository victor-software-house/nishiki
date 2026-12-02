#!/usr/bin/env bash
#MISE description="Compare the tokens of edited oracle fixtures with another commit"
#USAGE arg "[base]" default="origin/main" help="Git ref to compare against"
# Checks that a refactor or speed change keeps token output identical.
#
# Both commits lex this tree's fixtures and the same edited copies of them
# via `examples/identity.rs`.
# The task prints any documents whose tokens differ and fails on mismatches.
# A language absent from the base appears as added lines only and passes.
#
# A change that means to change output names its languages in
# IDENTITY_CHANGES, such as `IDENTITY_CHANGES="python java"`: documents of
# those languages may differ, and any other difference still fails. CI reads
# them from a pull request's `identity: changes <languages>` line.
set -euo pipefail
. "$(dirname "$0")/lib/commit-target.sh"
base="${usage_base?}"
dir=target/identity
base_target=$(commit_target "$dir" base "$base")
head_target=$(commit_target "$dir" head HEAD)
keep_commit_targets "$dir" "$base_target" "$head_target"
rm -rf "$dir/base"
mkdir -p "$dir/base"
echo "[identity] archiving base $base" >&2
git archive "$base" | tar -x -C "$dir/base"
mkdir -p "$dir/base/examples"
cp examples/identity.rs "$dir/base/examples/identity.rs"
# The example builds in its own package, which a base from before it lacks.
# Such a base builds the copy above as its own example.
base_manifest="$dir/base/Cargo.toml"
if [ -f "$dir/base/examples/Cargo.toml" ]; then
  base_manifest="$dir/base/examples/Cargo.toml"
fi
fixtures="$PWD/tests/oracle"
echo "[identity] building base ($base)" >&2
CARGO_TARGET_DIR="$base_target" cargo build --release --locked \
  --manifest-path "$base_manifest" --example identity
echo "[identity] running base ($base)" >&2
"$base_target/release/examples/identity" "$fixtures" >"$dir/base.txt"
echo "[identity] base done: $(tail -n 1 "$dir/base.txt")" >&2
echo "[identity] building head" >&2
CARGO_TARGET_DIR="$head_target" cargo build --release --locked \
  --package nishiki-examples --example identity
echo "[identity] running head" >&2
"$head_target/release/examples/identity" "$fixtures" >"$dir/head.txt"
echo "[identity] head done: $(tail -n 1 "$dir/head.txt")" >&2
echo "[identity] comparing outputs" >&2
if diff "$dir/base.txt" "$dir/head.txt" >"$dir/diff.txt"; then
  echo "identical to $base: $(tail -n 1 "$dir/head.txt")"
  exit 0
fi
cat "$dir/diff.txt"
declared=" ${IDENTITY_CHANGES:-} "
undeclared=()
while read -r language; do
  case "$declared" in
  *" $language "*) ;;
  *) undeclared+=("$language") ;;
  esac
done < <(sed -n 's|^< \([^/ ]*\)/.*|\1|p' "$dir/diff.txt" | sort -u)
if [ "${#undeclared[@]}" -gt 0 ]; then
  echo "output differs from $base in: ${undeclared[*]};" \
    "declare it with IDENTITY_CHANGES," \
    "or in CI with a pull request line \`identity: changes <languages>\`" >&2
  exit 1
fi
echo "differs from $base only in the declared languages:${declared% }"
