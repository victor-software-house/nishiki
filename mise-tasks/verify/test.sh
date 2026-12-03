#!/usr/bin/env bash
#MISE description="Run a nextest suite with optional shard partitioning and diff filter"
#USAGE include file="../lib/shard.usage.kdl"
#USAGE use "shard"
#USAGE arg "<suite>" help="Test suite to run" {
#USAGE   choices "unit" "limits" "oracle" "stream"
#USAGE }
#USAGE flag "--filterset <expr>" env="TEST_FILTERSET" help="Nextest filterset to intersect"
# Runs cargo-nextest with the CI profile from .config/nextest.toml.
set -euo pipefail

suite="${usage_suite?}"
shard="${usage_shard:-}"
filterset="${usage_filterset:-}"

args=(cargo nextest run --profile ci --locked --all-features --no-tests=pass)
suite_filter=""

case "${suite}" in
  unit)
    args+=(--workspace --exclude nishiki-tests)
    ;;
  limits)
    args+=(-p nishiki-tests --test it)
    suite_filter='not (test(/^oracle::/) | test(/^stream::/))'
    ;;
  oracle)
    args+=(-p nishiki-tests --test it)
    suite_filter='test(/^oracle::/)'
    ;;
  stream)
    args+=(-p nishiki-tests --test it)
    suite_filter='test(/^stream::/)'
    ;;
esac

# Explicit 2-way splits keep heavy all-core sweeps separated instead of risking
# hash collisions putting two 60-85s sweeps on the same shard.
split_expr=""
case "${suite}:${shard}" in
  unit:1/2 | unit:2/2)
    split_expr='test(=document_tests::streaming_allocates_nothing_per_line)'
    split_expr="${split_expr} | test(=lua::tests::generated::the_matchers_match_the_regex_engine)"
    ;;
  stream:1/2 | stream:2/2)
    split_expr='test(=stream::every_language_streams_as_shiki_lexes)'
    ;;
esac

if [[ -n "${shard}" ]]; then
  if [[ ! "${shard}" =~ ^[1-9][0-9]*/[1-9][0-9]*$ ]]; then
    echo "invalid shard ${shard}; expected i/N (1-based)" >&2
    exit 2
  fi
  shard_index="${shard%/*}"
  shard_total="${shard#*/}"
  if ((shard_index > shard_total)); then
    echo "invalid shard ${shard}; index exceeds total" >&2
    exit 2
  fi
  if [[ -n "${split_expr}" ]]; then
    if [[ "${shard_index}" -eq 1 ]]; then
      shard_filter="(${split_expr})"
    else
      shard_filter="not (${split_expr})"
    fi
    if [[ -n "${suite_filter}" ]]; then
      suite_filter="(${suite_filter}) & (${shard_filter})"
    else
      suite_filter="${shard_filter}"
    fi
  else
    args+=(--partition "hash:${shard}")
  fi
fi

filter=""
if [[ -n "${suite_filter}" && -n "${filterset}" ]]; then
  filter="(${suite_filter}) & (${filterset})"
elif [[ -n "${suite_filter}" ]]; then
  filter="${suite_filter}"
elif [[ -n "${filterset}" ]]; then
  filter="${filterset}"
fi

if [[ -n "${filter}" ]]; then
  args+=(-E "${filter}")
fi

exec "${args[@]}"
