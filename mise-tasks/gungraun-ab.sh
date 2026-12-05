#!/usr/bin/env bash
#MISE description="Compare nishiki's callgrind.sh against Gungraun v0.20.1 on six representative languages"
#USAGE arg "[base]" default="HEAD" help="Git ref to compare against"
set -euo pipefail

export MBX_DISABLE=1
langs=(python rust typescript go yaml json)
out_dir="target/gungraun-ab"
rm -rf "$out_dir"
mkdir -p "$out_dir"

now_ms() {
  date +%s%3N
}

echo "## Environment"
echo "- Host: $(uname -srm) · CPUs: $(nproc)"
echo "- Valgrind: $(valgrind --version)"
echo "- Gungraun runner: $(gungraun-runner --version)"
echo "- Languages: ${langs[*]}"
echo

echo "## 1. Cold release build time (CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1, MBX_DISABLE=1)"
t0=$(now_ms)
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_TARGET_DIR="$out_dir/target-a" \
  cargo build --quiet --release --locked --package nishiki-examples \
  --features textmate --features json --example lex --example memory
t1=$(now_ms)
build_a_ms=$((t1 - t0))

t0=$(now_ms)
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_TARGET_DIR="$out_dir/target-b" \
  cargo bench --quiet --no-run --locked --manifest-path bench/gungraun/Cargo.toml \
  --bench oracle_callgrind --bench oracle_dhat
t1=$(now_ms)
build_b_ms=$((t1 - t0))

awk -v a="$build_a_ms" -v b="$build_b_ms" 'BEGIN {
  printf "| Approach | Cold 1-CGU build (s) |\n|:--|--:|\n| A: callgrind.sh (`examples/lex` + `memory`) | %.2f |\n| B: Gungraun v0.20.1 (`oracle_callgrind` + `oracle_dhat`) | %.2f |\n", a/1000, b/1000
}'
echo

echo "## 2. Approach A: nishiki callgrind.sh (6 languages, 3 repeatability rounds)"
a_times=()
for round in 1 2 3; do
  rdir="$out_dir/a-round-$round"
  mkdir -p "$rdir"
  t0=$(now_ms)
  for lang in "${langs[@]}"; do
    printf '%s\n' "$lang"
  done | xargs -P "$(nproc)" -I{} bash -euo pipefail -c '
    lang="$1"
    rdir="$2"
    bin="$3"
    valgrind --tool=callgrind --callgrind-out-file="$rdir/$lang.out" --collect-atstart=no \
      --toggle-collect="*lex::first_pass*" --toggle-collect="*lex::measured*" \
      --toggle-collect="*lex::colour_pass*" \
      "$bin" tests/oracle "$lang" >"$rdir/$lang.log" 2>&1
    callgrind_annotate --inclusive=yes --threshold=100 "$rdir/$lang.out" >"$rdir/$lang.txt"
    for pass in lex colour; do
      fn=$([ "$pass" = lex ] && echo measured || echo colour_pass)
      sed -n "s/^ *\([0-9,]*\) .*:lex::$fn \[.*/\1/p" "$rdir/$lang.txt" | tr -d , >"$rdir/$lang.$pass"
    done
  ' _ {} "$rdir" "$out_dir/target-a/release/examples/lex"
  t1=$(now_ms)
  a_times+=("$((t1 - t0))")
done

t0=$(now_ms)
for lang in "${langs[@]}"; do
  "$out_dir/target-a/release/examples/memory" tests/oracle "$lang" >"$out_dir/a-mem-$lang.txt"
done
t1=$(now_ms)
a_mem_ms=$((t1 - t0))

echo "Approach A wall times (ms): rounds=${a_times[*]}, memory=${a_mem_ms}"
echo

echo "## 3. Approach B: Gungraun v0.20.1 (6 languages, GUNGRAUN_PARALLEL=$(nproc), 3 repeatability rounds + DHAT)"
export GUNGRAUN_PARALLEL="$(nproc)"
b_times=()
for round in 1 2 3; do
  t0=$(now_ms)
  if [ "$round" -eq 1 ]; then
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_TARGET_DIR="$out_dir/target-b" \
      cargo bench --quiet --locked --manifest-path bench/gungraun/Cargo.toml \
      --bench oracle_callgrind -- --save-baseline=base --output-format=json \
      >"$out_dir/b-round-1.jsonl" 2>"$out_dir/b-round-1.err"
  else
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_TARGET_DIR="$out_dir/target-b" \
      cargo bench --quiet --locked --manifest-path bench/gungraun/Cargo.toml \
      --bench oracle_callgrind -- --baseline=base "--save-baseline=round$round" \
      --callgrind-limits=ir=0.5% --output-format=json \
      >"$out_dir/b-round-$round.jsonl" 2>"$out_dir/b-round-$round.err"
  fi
  t1=$(now_ms)
  b_times+=("$((t1 - t0))")
done

t0=$(now_ms)
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_TARGET_DIR="$out_dir/target-b" \
  cargo bench --quiet --locked --manifest-path bench/gungraun/Cargo.toml \
  --bench oracle_callgrind -- --callgrind-args=--cache-sim=no \
  --save-baseline=nocache --output-format=json \
  >"$out_dir/b-nocache.jsonl" 2>"$out_dir/b-nocache.err"
t1=$(now_ms)
b_nocache_ms=$((t1 - t0))

t0=$(now_ms)
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_TARGET_DIR="$out_dir/target-b" \
  cargo bench --quiet --locked --manifest-path bench/gungraun/Cargo.toml \
  --bench oracle_dhat -- --save-baseline=dhat --output-format=json \
  >"$out_dir/b-dhat.jsonl" 2>"$out_dir/b-dhat.err"
t1=$(now_ms)
b_dhat_ms=$((t1 - t0))

echo "Approach B wall times (ms): callgrind rounds=${b_times[*]}, cache-sim=no=${b_nocache_ms}, dhat=${b_dhat_ms}"
echo

echo "## 4. Side-by-side Wall Time & Repeatability"
awk -v a1="${a_times[0]}" -v a2="${a_times[1]}" -v a3="${a_times[2]}" -v am="$a_mem_ms" \
    -v b1="${b_times[0]}" -v b2="${b_times[1]}" -v b3="${b_times[2]}" \
    -v bnc="$b_nocache_ms" -v bd="$b_dhat_ms" 'BEGIN {
  printf "| Metric | Approach A (callgrind.sh + memory.rs) | Approach B (Gungraun v0.20.1) |\n"
  printf "|:--|--:|--:|\n"
  printf "| Callgrind run 1 (s) | %.2f (--cache-sim=no) | %.2f (--cache-sim=yes) |\n", a1/1000, b1/1000
  printf "| Callgrind run 2 (s) | %.2f (--cache-sim=no) | %.2f (--cache-sim=yes) |\n", a2/1000, b2/1000
  printf "| Callgrind run 3 (s) | %.2f (--cache-sim=no) | %.2f (--cache-sim=yes) |\n", a3/1000, b3/1000
  printf "| Callgrind --cache-sim=no (s) | %.2f (6 procs) | %.2f (12 procs) |\n", a1/1000, bnc/1000
  printf "| Heap/Memory pass (s) | %.2f (counting alloc) | %.2f (Valgrind DHAT) |\n", am/1000, bd/1000
}'
echo

echo "## 5. Side-by-side Instructions (Ir) & 3-Run Spread"
echo "| Language | Pass | A mean (M Ir) | A spread (%) | B mean (M Ir) | B spread (%) | B / A |"
echo "|:--|:--|--:|--:|--:|--:|--:|"
for pass in lex colour; do
  group=$([ "$pass" = lex ] && echo oracle_lex || echo oracle_colour)
  for lang in "${langs[@]}"; do
    a1=$(cat "$out_dir/a-round-1/$lang.$pass")
    a2=$(cat "$out_dir/a-round-2/$lang.$pass")
    a3=$(cat "$out_dir/a-round-3/$lang.$pass")
    b1=$(jq -sr --arg id "$lang" --arg fn "$pass" '
      .[] | select(.id == $id and .function_name == $fn)
      | .profiles[0].data.total.metrics.Ir.values.new
    ' "$out_dir/b-round-1.jsonl" | head -n 1)
    b2=$(jq -sr --arg id "$lang" --arg fn "$pass" '
      .[] | select(.id == $id and .function_name == $fn)
      | .profiles[0].data.total.metrics.Ir.values.new
    ' "$out_dir/b-round-2.jsonl" | head -n 1)
    b3=$(jq -sr --arg id "$lang" --arg fn "$pass" '
      .[] | select(.id == $id and .function_name == $fn)
      | .profiles[0].data.total.metrics.Ir.values.new
    ' "$out_dir/b-round-3.jsonl" | head -n 1)
    awk -v l="$lang" -v p="$pass" \
        -v a1="${a1:-0}" -v a2="${a2:-0}" -v a3="${a3:-0}" \
        -v b1="${b1:-0}" -v b2="${b2:-0}" -v b3="${b3:-0}" 'BEGIN {
      am = (a1 + a2 + a3) / 3
      amin = a1; if (a2 < amin) amin = a2; if (a3 < amin) amin = a3
      amax = a1; if (a2 > amax) amax = a2; if (a3 > amax) amax = a3
      aspr = (am > 0) ? (amax - amin) / am * 100 : 0
      bm = (b1 + b2 + b3) / 3
      bmin = b1; if (b2 < bmin) bmin = b2; if (b3 < bmin) bmin = b3
      bmax = b1; if (b2 > bmax) bmax = b2; if (b3 > bmax) bmax = b3
      bspr = (bm > 0) ? (bmax - bmin) / bm * 100 : 0
      ratio = (am > 0) ? bm / am : 0
      printf "| %s | %s | %.2f | %.4f%% | %.2f | %.4f%% | %.4f |\n",
        l, p, am/1e6, aspr, bm/1e6, bspr, ratio
    }'
  done
done
echo

echo "## 6. Heap Comparison: examples/memory.rs vs Gungraun DHAT"
echo "| Language | A allocs | A KiB | A peak KiB | B DHAT blocks | B DHAT KiB | B DHAT reads KiB | B DHAT writes KiB |"
echo "|:--|--:|--:|--:|--:|--:|--:|--:|"
for lang in "${langs[@]}"; do
  read -r allocs bytes peak <"$out_dir/a-mem-$lang.txt"
  read -r d_blocks d_bytes d_reads d_writes < <(jq -sr --arg id "$lang" '
    .[] | select(.id == $id)
    | .profiles[0].data.total.metrics
    | "\(.TotalBlocks.values.new) \(.TotalBytes.values.new) \(.ReadsBytes.values.new) \(.WritesBytes.values.new)"
  ' "$out_dir/b-dhat.jsonl" | head -n 1)
  awk -v l="$lang" -v a="$allocs" -v b="$bytes" -v p="$peak" \
      -v db="${d_blocks:-0}" -v dby="${d_bytes:-0}" -v dr="${d_reads:-0}" -v dw="${d_writes:-0}" 'BEGIN {
    printf "| %s | %d | %.1f | %.1f | %d | %.1f | %.1f | %.1f |\n",
      l, a, b/1024, p/1024, db, dby/1024, dr/1024, dw/1024
  }'
done
echo

echo "## 7. Extra Callgrind Cache & Cycle Metrics Only Gungraun Provides (Run 1, lex)"
echo "| Language | Instructions (M) | Est. Cycles (M) | L1 Hit % | LL Hits | RAM Hits |"
echo "|:--|--:|--:|--:|--:|--:|"
for lang in "${langs[@]}"; do
  read -r ir cyc l1 ll ram < <(jq -sr --arg id "$lang" '
    .[] | select(.id == $id and .function_name == "lex")
    | .profiles[0].data.total.metrics
    | "\(.Ir.values.new) \(.EstimatedCycles.values.new) \(.L1HitRate.values.new) \(.LLhits.values.new) \(.RamHits.values.new)"
  ' "$out_dir/b-round-1.jsonl" | head -n 1)
  awk -v l="$lang" -v ir="${ir:-0}" -v cyc="${cyc:-0}" -v l1="${l1:-0}" -v ll="${ll:-0}" -v ram="${ram:-0}" 'BEGIN {
    printf "| %s | %.2f | %.2f | %.2f%% | %d | %d |\n", l, ir/1e6, cyc/1e6, l1, ll, ram
  }'
done
