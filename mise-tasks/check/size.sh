#!/usr/bin/env bash
#MISE description="Fail when a size program's sections at a tier grow past its budgets"
#USAGE include file="../lib/shard.usage.kdl"
#USAGE use "shard"
# Builds one release program per tier listed in `[workspace.metadata.size]`
# of the root Cargo.toml.
# Each tier names a package and binary or builds nishiki-examples's `size`.
#
# Binutils' `size` measures `.text` as `text`, and `.rodata`, `.data.rel.ro`,
# and `.data` as `data`.
# A tier fails when either section exceeds its budget plus `tolerance-percent`.
# Non-linux-x64 hosts skip this check because the budgets are linux-x64 sizes.
# Contiguous sharding keeps tiers that share a crate on the same shard.
set -euo pipefail
platform="$(uname -s)-$(uname -m)"
if [[ "${platform}" != "Linux-x86_64" ]]; then
  echo "check:size: the budgets are linux-x64 numbers; skipped on ${platform}" >&2
  exit 0
fi

shard="${usage_shard:-}"
shard_index=0
shard_total=0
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
fi

config="$(cargo metadata --format-version 1 --no-deps --locked | jq -c '.metadata.size')"
tolerance="$(jq -r '.["tolerance-percent"]' <<<"${config}")"
tiers=()
while IFS= read -r row; do
  tiers+=("${row}")
done < <(
  jq -r '.tiers | to_entries[] | [
      .key,
      .value.package // "nishiki-examples",
      if .value.bin then "bin" else "example" end,
      .value.bin // "size",
      .value.text,
      .value.data,
      .value.features // ""
    ] | @tsv' <<<"${config}"
)
total="${#tiers[@]}"
start=0
end="${total}"
if ((shard_total > 0)); then
  start=$(((shard_index - 1) * total / shard_total))
  end=$((shard_index * total / shard_total))
fi
status=0
for ((idx = start; idx < end; idx++)); do
  IFS=$'\t' read -r tier package kind name text_budget data_budget features <<<"${tiers[idx]}"
  build=(cargo build --locked --release --package "${package}" "--${kind}" "${name}")
  build+=(--no-default-features)
  if [[ -n "${features}" ]]; then
    build+=(--features "${features}")
  fi
  binary="$("${build[@]}" --message-format json-render-diagnostics |
    jq -r --arg name "${name}" \
      'select(.reason == "compiler-artifact" and .target.name == $name) | .executable')"
  read -r text data < <(size -A "${binary}" | awk '
    $1 == ".text" { text = $2 }
    $1 == ".rodata" || $1 == ".data.rel.ro" || $1 == ".data" { data += $2 }
    END { print text + 0, data + 0 }')
  if ((text == 0 || data == 0)); then
    echo "check:size: ${tier}: size -A found no .text or data sections in ${binary}" >&2
    status=1
    continue
  fi
  for section in text data; do
    if [[ ${section} == text ]]; then
      bytes=${text} budget=${text_budget}
    else
      bytes=${data} budget=${data_budget}
    fi
    limit=$((budget + budget * tolerance / 100))
    echo "check:size: ${tier} (${package} ${name}${features:+ ${features}}):" \
      "${section} ${bytes} bytes, budget ${budget}, limit ${limit}"
    if ((bytes > limit)); then
      echo "check:size: ${tier} ${section} is ${bytes} bytes, over its limit of ${limit}" >&2
      status=1
    fi
  done
done
exit "${status}"
