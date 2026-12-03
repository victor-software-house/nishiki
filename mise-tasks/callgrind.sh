#!/usr/bin/env bash
#MISE description="Instructions to lex and colour the oracle fixtures, against another commit"
#USAGE arg "[base]" default="origin/main" help="Git ref to compare against"
#USAGE arg "[languages]" var=#true help="Languages to measure (defaults to all)"
# Both commits build with the `textmate` tier and `json`.
#
# Both commits run examples/lex.rs under callgrind over the fixtures present
# in both trees.
# Callgrind counts are independent of machine load.
# A language missing from the base is listed as new.
# Runs execute in parallel, one valgrind per core.
#
# The gate builds both sides with one codegen unit.
# Moving code between units can shift counts by a few percent, so a single
# unit keeps the counts stable as a review signal.
# The tables also include the default sixteen-unit layout for information
# only; those columns never fail the task.
#
# One callgrind run per build and language counts the harness's three passes,
# each on its own.
# - Lexing: the second pass, lexing alone, after the one-time work.
# - First document: the first pass of the process, lexing and styling.
#   It contains the one-time work, such as building each rule's pattern tables.
# - Colour: a warm pass that lexes and styles every token with github-dark.
#
# Prints a Markdown table of millions of instructions and head/base for each
# pass. Fails when any pass of a language rises more than
# CALLGRIND_TOLERANCE_PCT (0.5).
# Then prints, for information, what one pass over each language's fixtures
# allocates on each side (examples/memory.rs).
#
# Needs valgrind from the bench profile.
# That is MISE_ENV=ci,bench in CI and MISE_ENV=dev,bench locally (Linux only).
# The task stops when the valgrind on PATH is not the version mise.bench.toml
# pins.
set -euo pipefail
# Callgrind builds run without mbx (MBX_DISABLE=1).
# mbx can compile one source two ways at one codegen unit.
# The two binaries' instruction counts can differ by 2%.
# A comparison would then measure mbx variance instead.
export MBX_DISABLE=1
. "$(dirname "$0")/lib/commit-target.sh"
base="${usage_base?}"
languages=()
if [ -n "${usage_languages:-}" ]; then
  eval "languages=(${usage_languages})"
fi
# Every directory of fixtures is a language, named as `Language::from_name`
# reads it; `themes/` contains no fixtures.
if [ "${#languages[@]}" -eq 0 ]; then
  for language_dir in tests/oracle/*/; do
    language=$(basename "$language_dir")
    if compgen -G "$language_dir*.txt" >/dev/null; then
      languages+=("$language")
    fi
  done
fi
tolerance="${CALLGRIND_TOLERANCE_PCT:-0.5}"
# The counts are compared against runs of the pinned valgrind.
# Another version stops the task here.
# So does no valgrind on PATH, when the bench profile is not loaded.
# Either would otherwise yield empty or shifted counts.
pin=$(taplo get -f mise.bench.toml 'tools."conda:valgrind".version')
found=$(valgrind --version 2>/dev/null || echo none)
if [ "$found" != "valgrind-$pin" ]; then
  echo "valgrind $found is not the pinned $pin (mise.bench.toml);" \
    "run with MISE_ENV=dev,bench, or ci,bench in CI" >&2
  exit 1
fi
dir=target/callgrind
base_target=$(commit_target "$dir" base "$base")
head_target=$(commit_target "$dir" head HEAD)
keep_commit_targets "$dir" "$base_target" "$head_target"
rm -rf "$dir/base"
mkdir -p "$dir/base/examples"
git archive "$base" | tar -x -C "$dir/base"
cp examples/lex.rs "$dir/base/examples/lex.rs"
# The memory counts use this tree's harness and counter on both sides.
# A base with an older nishiki-alloc-count then still builds them.
cp examples/memory.rs "$dir/base/examples/memory.rs"
alloc_base="$dir/base/nishiki-alloc-count"
if [ -d "$dir/base/crates/nishiki-alloc-count" ]; then
  alloc_base="$dir/base/crates/nishiki-alloc-count"
fi
rm -rf "$alloc_base/src"
cp -R crates/nishiki-alloc-count/src "$alloc_base/src"
# Both binaries lex only the fixtures present in both this tree and the base.
# New inputs added by a pull request therefore do not skew the counts.
fixtures="$dir/fixtures"
rm -rf "$fixtures"
for language in "${languages[@]}"; do
  mkdir -p "$fixtures/$language"
  for file in tests/oracle/"$language"/*.txt; do
    if [ -f "$dir/base/$file" ]; then
      ln -s "$PWD/$file" "$fixtures/$language/"
    fi
  done
done
# The TextMate engine's languages need the `textmate` tier.
# Older bases lack that tier, so those languages appear as new there.
# The harness styles tokens with github-dark via the `json` feature.
head_features=(--features textmate --features json)
base_features=(--features json)
if grep -q '^textmate = ' "$dir/base/Cargo.toml" 2>/dev/null ||
  grep -q '^textmate = ' "$dir/base/crates/nishiki/Cargo.toml" 2>/dev/null; then
  base_features=(--features textmate --features json)
fi
# The examples build in their own package, which a base from before it lacks.
# Such a base builds the copies above as its own examples.
base_manifest="$dir/base/Cargo.toml"
if [ -f "$dir/base/examples/Cargo.toml" ]; then
  base_manifest="$dir/base/examples/Cargo.toml"
fi
# Each side builds once at one codegen unit, which gates.
# Each side also builds at the default sixteen, which the table shows for
# information only.
# The memory counts do not depend on the layout.
# Only the default build has them.
for units in 1 16; do
  examples=(--example lex)
  if [ "$units" = 16 ]; then
    examples+=(--example memory)
  fi
  CARGO_PROFILE_RELEASE_CODEGEN_UNITS=$units CARGO_TARGET_DIR="$base_target/cgu-$units" \
    cargo build --quiet --release --locked --manifest-path "$base_manifest" \
    "${base_features[@]}" "${examples[@]}"
  CARGO_PROFILE_RELEASE_CODEGEN_UNITS=$units CARGO_TARGET_DIR="$head_target/cgu-$units" \
    cargo build --quiet --release --locked --package nishiki-examples \
    "${head_features[@]}" "${examples[@]}"
done
# Counts one build (base-1, head-1, base-16 or head-16) on one language.
# It writes counts/<build>.<language>.<pass>, for the passes first, lex and
# colour.
#
# Collection is on only inside the three passes.
# Each pass's count is its function's inclusive cost, from callgrind_annotate.
# The lexing count read this way is within 0.01% of a run that collects that
# pass alone (Python, 2026-11-05).
#
# callgrind's --dump-before and --dump-after split the passes wrongly here.
# valgrind runs one thread, so the runs go in parallel, one per core.
# callgrind's counts do not depend on the load.
#
# valgrind's output stays in counts/<build>.<language>.log.
# A run that fails prints the log's tail, and xargs then exits non-zero.
# The child shells set -euo pipefail themselves.
# They do not inherit it from this shell.
counts="$dir/counts"
rm -rf "$counts"
mkdir -p "$counts"
# The target directory of one build: base-1, head-1, base-16 or head-16.
build_target() {
  case "$1" in
  base-*) echo "$base_target/cgu-${1#base-}" ;;
  head-*) echo "$head_target/cgu-${1#head-}" ;;
  *)
    echo "no build named $1" >&2
    return 1
    ;;
  esac
}
count() {
  local log="$counts/$1.$2.log" out="$counts/$1.$2.out" pass function
  if ! valgrind --tool=callgrind --callgrind-out-file="$out" --collect-atstart=no \
    --toggle-collect='*lex::first_pass*' --toggle-collect='*lex::measured*' \
    --toggle-collect='*lex::colour_pass*' \
    "$(build_target "$1")/release/examples/lex" "$fixtures" "$2" >"$log" 2>&1; then
    echo "valgrind failed on $1 $2; the end of $log:" >&2
    tail -n 20 "$log" >&2
    return 1
  fi
  callgrind_annotate --inclusive=yes --threshold=100 "$out" >"$out.txt"
  for pass in first lex colour; do
    case "$pass" in
    first) function=first_pass ;;
    lex) function=measured ;;
    colour) function=colour_pass ;;
    esac
    sed -n "s/^ *\([0-9,]*\) .*:lex::$function \[.*/\1/p" "$out.txt" |
      tr -d , >"$counts/$1.$2.$pass"
  done
  rm -f "$out" "$out.txt"
}
export -f build_target count
export base_target head_target fixtures counts
for language in "${languages[@]}"; do
  if [ -n "$(ls -A "$fixtures/$language")" ]; then
    printf '%s %s\n' base-1 "$language" head-1 "$language" base-16 "$language" head-16 "$language"
  fi
done | xargs -P "$(nproc)" -n 2 bash -euo pipefail -c 'count "$1" "$2"' _
failed=()
notes=()
# Prints the table of one pass (first, lex or colour) and records each
# language that rises past the tolerance.
# Only the lexing pass records the note on sixteen units, which rule 13 of
# bench/AGENTS.md is about.
pass_table() {
  local pass=$1 language b h b16 h16 note
  echo "| language | base (M) | head (M) | head/base | base, 16 units (M) | head, 16 units (M) | head/base, 16 units (not gated) |"
  echo "|:--|--:|--:|--:|--:|--:|--:|"
  for language in "${languages[@]}"; do
    if [ -z "$(ls -A "$fixtures/$language")" ]; then
      echo "| $language | new | | | | | |"
      continue
    fi
    b=$(cat "$counts/base-1.$language.$pass")
    h=$(cat "$counts/head-1.$language.$pass")
    b16=$(cat "$counts/base-16.$language.$pass")
    h16=$(cat "$counts/head-16.$language.$pass")
    if [ "${b:-0}" = 0 ] || [ "${h:-0}" = 0 ] || [ "${b16:-0}" = 0 ] || [ "${h16:-0}" = 0 ]; then
      echo "callgrind counted nothing for $language's $pass pass:" \
        "a pass of examples/lex.rs was not found" >&2
      exit 1
    fi
    awk -v l="$language" -v b="$b" -v h="$h" -v b16="$b16" -v h16="$h16" 'BEGIN {
      printf "| %s | %.1f | %.1f | %.4f | %.1f | %.1f | %.4f |\n",
        l, b / 1e6, h / 1e6, h / b, b16 / 1e6, h16 / 1e6, h16 / b16
    }'
    if awk -v b="$b" -v h="$h" -v t="$tolerance" 'BEGIN { exit !(h > b * (1 + t / 100)) }'; then
      failed+=("$language ($pass)")
    fi
    if [ "$pass" = lex ] && awk -v h="$h" -v h16="$h16" 'BEGIN { exit !(h16 > h * 1.03) }'; then
      note=$(awk -v l="$language" -v h="$h" -v h16="$h16" \
        'BEGIN { printf "%s +%.1f%%", l, (h16 / h - 1) * 100 }')
      notes+=("$note")
    fi
  done
}
echo "Lexing: the second pass, lexing alone."
echo
pass_table lex
if [ "${#notes[@]}" -gt 0 ]; then
  echo
  echo "Note, not a failure: at sixteen codegen units" \
    "the head runs more than 3% more instructions than at one in ${notes[*]}." \
    "A matcher its scan calls in another module may lack \`#[inline]\` (bench/AGENTS.md rule 13)."
fi
echo
echo "First document: the first pass of a fresh process, lexing and styling every token," \
  "with the work a process does once."
echo
pass_table first
echo
echo "Colour: a warm pass that lexes and styles every token with github-dark."
echo
pass_table colour
# What one pass over each language's fixtures allocates, from fresh
# highlighters (examples/memory.rs).
# The counts are exact and for information only.
echo
echo "Memory, for information: allocations, then KiB allocated," \
  "then the most KiB one document held at once."
echo
echo "| language | allocations, base | allocations, head | KiB, base | KiB, head | peak KiB, base | peak KiB, head |"
echo "|:--|--:|--:|--:|--:|--:|--:|"
memory=cgu-16/release/examples/memory
for language in "${languages[@]}"; do
  if [ -z "$(ls -A "$fixtures/$language")" ]; then
    echo "| $language | new | | | | | |"
    continue
  fi
  read -r base_allocs base_bytes base_peak < <("$base_target/$memory" "$fixtures" "$language")
  read -r head_allocs head_bytes head_peak < <("$head_target/$memory" "$fixtures" "$language")
  if [ -z "${base_peak:-}" ] || [ -z "${head_peak:-}" ]; then
    echo "examples/memory.rs printed no counts for $language" >&2
    exit 1
  fi
  awk -v l="$language" \
    -v b_n="$base_allocs" -v h_n="$head_allocs" \
    -v b_bytes="$base_bytes" -v h_bytes="$head_bytes" \
    -v b_peak="$base_peak" -v h_peak="$head_peak" 'BEGIN {
      printf "| %s | %d | %d | %.1f | %.1f | %.1f | %.1f |\n",
        l, b_n, h_n, b_bytes / 1024, h_bytes / 1024, b_peak / 1024, h_peak / 1024
    }'
done
if [ "${#failed[@]}" -gt 0 ]; then
  echo "instructions rose more than ${tolerance}% in: ${failed[*]}" >&2
  exit 1
fi
