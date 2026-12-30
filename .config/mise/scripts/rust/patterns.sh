#!/usr/bin/env bash
# Runs every Rust ast-grep practice rule configured in sgconfig.yml.
set -euo pipefail

if [ ! -f sgconfig.yml ] || ! compgen -G '.ast-grep/rules/*.yml' >/dev/null; then
  exit 0
fi

has_generated_header() {
  local file="$1"
  local count=0
  local line
  while IFS= read -r line || [ -n "$line" ]; do
    case "$line" in
      "// @generated"*) return 0 ;;
      "//"*) ;;
      *) return 1 ;;
    esac
    count=$((count + 1))
    if [ "$count" -ge 12 ]; then
      return 1
    fi
  done <"$file"
  return 1
}

escape_glob() {
  local s="$1"
  local close="}"
  s="${s//\\/\\\\}"
  s="${s//\*/\\*}"
  s="${s//\?/\\?}"
  s="${s//\[/\\[}"
  s="${s//\]/\\]}"
  s="${s//\{/\\{}"
  s="${s//$close/\\$close}"
  printf '%s' "$s"
}

collect_generated_globs() {
  local file escaped
  if ! git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    return 0
  fi
  while IFS= read -r -d '' file; do
    if [ -f "$file" ] && has_generated_header "$file"; then
      escaped=$(escape_glob "$file")
      generated_globs+=(--globs "!$escaped")
    fi
  done < <(if git grep -z --untracked -l '^// @generated' -- '*.rs' 2>/dev/null; then :; fi)
}

want_format=1
run_paths=1
path_args=()
scan_args=()
saw_path_arg=0
after_double_dash=0
for arg in "$@"; do
  if [ "$after_double_dash" -eq 1 ]; then
    saw_path_arg=1
    if [ -f "$arg" ] && has_generated_header "$arg"; then
      continue
    fi
    path_args+=("$arg")
    scan_args+=("$arg")
    continue
  fi
  case $arg in
    --)
      after_double_dash=1
      path_args+=("$arg")
      scan_args+=("$arg")
      ;;
    -U | --update-all | -i | --interactive | --format | --format=* | --json | --json=*)
      want_format=0
      run_paths=0
      scan_args+=("$arg")
      ;;
    -f | --filter | --filter=* | -r | --rule | --rule=*)
      run_paths=0
      scan_args+=("$arg")
      ;;
    --inline-rules | --inline-rules=* | -c | --config | --config=*)
      run_paths=0
      scan_args+=("$arg")
      ;;
    --error | --error=* | --warning | --warning=* | --info | --info=*)
      scan_args+=("$arg")
      ;;
    --hint | --hint=* | --off | --off=*)
      scan_args+=("$arg")
      ;;
    *)
      saw_path_arg=1
      if [ -f "$arg" ] && has_generated_header "$arg"; then
        continue
      fi
      path_args+=("$arg")
      scan_args+=("$arg")
      ;;
  esac
done
if [ "$saw_path_arg" -eq 1 ]; then
  has_non_dash_path=0
  for p in ${path_args[@]+"${path_args[@]}"}; do
    if [ "$p" != "--" ]; then
      has_non_dash_path=1
      break
    fi
  done
  if [ "$has_non_dash_path" -eq 0 ]; then
    exit 0
  fi
fi
format_args=()
if [ "$want_format" -eq 1 ] && [ "${GITHUB_ACTIONS:-}" = "true" ]; then
  format_args=(--format github)
fi
generated_globs=()
collect_generated_globs

status=0
ast-grep scan --globs '*.rs' \
  ${generated_globs[@]+"${generated_globs[@]}"} \
  ${format_args[@]+"${format_args[@]}"} \
  --error=unused-suppression --error=no-suppress-all ${scan_args[@]+"${scan_args[@]}"} || status=1
if [ "$run_paths" -eq 1 ] && [ -f .config/mise/scripts/rust/check-paths.py ]; then
  python3 .config/mise/scripts/rust/check-paths.py \
    ${generated_globs[@]+"${generated_globs[@]}"} \
    ${path_args[@]+"${path_args[@]}"} || status=1
fi
if [ "${#path_args[@]}" -eq 0 ]; then
  if compgen -G '.ast-grep/tests/*.yml' >/dev/null ||
    compgen -G '.ast-grep/tests/*.yaml' >/dev/null; then
    ast-grep test --skip-snapshot-tests || status=1
  fi
fi
exit "$status"
