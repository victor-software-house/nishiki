#!/usr/bin/env bash
#MISE extends="ci:sharded"
#MISE description="Each advertised feature set compiles alone"
#MISE env={CARGO_TARGET_DIR = "target/features", RUSTFLAGS = "-D warnings -A dead_code -A unused_macro_rules"}
# verify depends on check:features, and CI shards it with --shard / SHARD.
# Clippy runs on empty sets, tiers, json, textmate, codegen, and format.
#
# Each of the 75 individual languages compiles with cargo check (full clippy
# runs in lint with --all-features --all-targets).
# Dead code stays allowed on single languages: a language built without the
# ones that embed it leaves some of their helpers unused.
#
# An unused import or an unreachable pattern is a bug.
# The empty set has no language, so `Language` has no variants.
# The code only languages use sits behind the private `_language` feature,
# so the empty set warns of nothing, dead code included.
#
# So does `json`, which enables JSON theme file loading.
# So does `textmate`, the engine alone: code only the hand-written lexers use
# carries an expectation under `not(feature = "_hand-lexers")`.
set -euo pipefail
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target/features}"
export RUSTFLAGS="${RUSTFLAGS:--D warnings -A dead_code -A unused_macro_rules}"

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
step_idx=0
run_shard() {
  step_idx=$((step_idx + 1))
  if ((shard_total > 0 && (step_idx - 1) % shard_total + 1 != shard_index)); then
    return 0
  fi
  if [[ " $* " == *" clippy "* ]] && [[ " $* " == *" --tests "* || " $* " == *" --all-targets "* ]]; then
    "$@" -- \
      -A clippy::indexing_slicing \
      -A clippy::string_slice \
      -A clippy::exit \
      -A clippy::mem_forget \
      -A unused_macro_rules \
      -A unfulfilled_lint_expectations
  elif [[ " $* " == *" clippy "* ]]; then
    "$@" -- -A unused_macro_rules -A unfulfilled_lint_expectations
  else
    "$@"
  fi
}

run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-core \
  --tests --no-default-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-core \
  --tests --all-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-detect \
  --tests --no-default-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-detect \
  --tests --all-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-diff \
  --tests --no-default-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-diff \
  --tests --all-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features diff
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-render \
  --tests --no-default-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-render \
  --tests --no-default-features --features html
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-render \
  --tests --no-default-features --features ansi
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-render \
  --tests --all-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features html
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features ansi
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features html,ansi
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features detect
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features detect,lang-rust
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-themes \
  --tests --no-default-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features themes
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-grammars \
  --tests --no-default-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-grammars \
  --tests --no-default-features --features web
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-grammars \
  --tests --all-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features grammars
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-textmate \
  --tests --no-default-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-textmate \
  --tests --all-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-langs \
  --tests --no-default-features
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features
# Markdown alone: its own tests, which need no other language.
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features json
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features serde
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features serde,lang-rust
run_shard cargo clippy --locked -p nishiki --tests --no-default-features --features config
run_shard cargo clippy --locked -p nishiki --tests --no-default-features --features docs
# Two libraries warn of nothing, dead code included: the engine with C and
# the unstable module, as codegen builds them, and Vue with Markdown.
unstable="--cfg nishiki_unstable -D warnings"
run_shard env RUSTFLAGS="$unstable" cargo clippy --locked -p nishiki \
  --no-default-features --features textmate,lang-c
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki-langs \
  --no-default-features --features lang-vue,lang-markdown
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-asm
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-astro
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-bat
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-blade
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-c
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-cmake
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-coffee
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-common-lisp
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-cpp
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-csharp
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-css
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-csv
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-cue
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-dart
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-diff
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-dockerfile
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-dotenv
# Elixir alone, with HTML off: its `~H` and `~L` sigils embed nothing.
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-elixir
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-erb
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-gdscript
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-git-commit
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-git-rebase
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-go
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-graphql
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-hack
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-haml
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-haskell
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-hcl
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-hlsl
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-html
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-html-derivative
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-ini
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-java
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-javascript
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-jinja
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-json
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-json5
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-jsx
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-julia
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-kdl
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-kotlin
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-latex
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-less
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-log
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-lua
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-make
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-markdown
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-matlab
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-mermaid
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-nix
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-nushell
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-objective-c
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-objective-cpp
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-pascal
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-perl
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-php
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-postcss
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-powershell
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-proto
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-python
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-r
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-ruby
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-rust
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-sass
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-scala
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-scss
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-shaderlab
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-shell
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-sql
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-ssh-config
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-svelte
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-swift
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-systemd
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-tex
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-toml
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-tsv
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-tsx
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features \
  --features lang-typescript
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-vb
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-vue
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-xml
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-yaml
run_shard cargo check --locked -p nishiki-langs --tests --no-default-features --features lang-zig
run_shard cargo clippy --locked -p nishiki --tests --no-default-features --features systems
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --no-default-features --features textmate
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features textmate
# The build-script features, each alone: tokens, then the formatted file.
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features codegen
run_shard env RUSTFLAGS="-D warnings" cargo clippy --locked -p nishiki \
  --tests --no-default-features --features format
run_shard cargo clippy --locked -p nishiki --tests --no-default-features --features web
# CoffeeScript with the engine and without Svelte's lexer: a loaded Svelte
# grammar still gives the CoffeeScript it hands off Svelte's `$` prefixes.
run_shard cargo test --locked -p nishiki --lib --no-default-features \
  --features lang-coffee --features textmate \
  grammar::tests::coffeescript_in_a_loaded_svelte_grammar
# HTML with the engine for loaded grammars and without the Markdown and
# Svelte lexers: a loaded Markdown grammar still embeds HTML in Shiki's
# Markdown order, and a loaded Svelte grammar in Svelte's.
run_shard cargo test --locked -p nishiki-langs --lib --no-default-features \
  --features lang-html --features _textmate \
  html::tests::html_in_a_loaded_
# JavaScript with the engine and without Svelte's lexer: a loaded Svelte
# grammar still gives the JavaScript it hands off Svelte's `$` prefixes.
run_shard cargo test --locked -p nishiki --lib --no-default-features \
  --features lang-javascript --features textmate \
  grammar::tests::javascript_in_a_loaded_svelte_grammar
run_shard cargo test --locked -p nishiki-langs --lib --no-default-features \
  --features lang-markdown
