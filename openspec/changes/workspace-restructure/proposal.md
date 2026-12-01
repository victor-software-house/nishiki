# Proposal

## Motivation

All 73 compiled languages, the core types, the streaming document layer, and the TextMate engine live in one root crate.
That monolithic crate takes about 2 GiB of RAM per compile.
It also forces a full rebuild of every language on any change to core types, themes, or the TextMate engine.

This layout blocks shipping opt-in renderers, bundled themes, long-tail grammars, and a CLI without pulling unrelated dependencies into one crate.

`nishiki` adopts a pure virtual Cargo workspace under `crates/` with one-way crate boundaries, per-crate guides, and `verctl` release-candidate pins before breaking the public API for `0.2.0-rc.1`.

## Changes

- Split oversized hand-written core files (`src/rules/lexer.rs`, `src/textmate/tokenizer.rs`, `src/document.rs`, `src/rules.rs`, `src/markdown/lexer.rs`, `src/html/engine.rs`, `src/textmate/compile/link.rs`, `src/textmate/regex/ast.rs`, `src/textmate/regex/parse.rs`) below 600 lines in pure-move pull requests.
- Convert the root `Cargo.toml` to a pure virtual Cargo workspace (`layout: workspace` in Copier answers) with no root `src/` and contiguous `[workspace.*]` tables before `[profile.dev]`.
- Extract workspace crates under `crates/` in one dependency direction (operator, 2026-11-30):
  - `crates/nishiki-core/`: core types, `Arena`, `Limits`, `Theme`, `Syntax`, `HandOff`, `Highlighter<S>`, `Document<S>`, and character primitives (`memchr` plus optional `serde_json` only).
  - `crates/nishiki-langs/`: all 73 compiled lexers and the shared `rules` engine behind `lang-*` features and tiers, implementing `Syntax` and `HandOff`.
  - `crates/nishiki-textmate/`: pure-Rust TextMate compiler, regex VM, `Grammar`, `Grammars`, and optional `codegen` and `format` features, depending only on `nishiki-core`.
  - `crates/nishiki/`: facade crate re-exporting leaves behind additive features (`langs`, `textmate`, and later `html`, `ansi`, `themes`, `grammars`, `detect`).
  - `crates/nishiki-alloc-count/`: unpublished allocation counter inheriting `[lints] workspace = true`.
- Keep support workspaces and suites at the repository root (`tests/`, `examples/`, `bench/`, `codegen/`, `oracle/`) and reserve `packages/` for future JS/TS bindings (operator, 2026-11-30).
- Give each published crate its own `AGENTS.md` and standardized `README.md` with `ReadmeDoctests`.
- Enforce crate boundaries with `deny.toml` `wrappers`, `check:tree`, `doc:default-features`, and `doc:no-default-features`.
- Configure `.ctl/ver.yaml` with `prerelease: rc` and version-pin patterns so all workspace crates publish together as `0.2.0-rc.*` until the overhaul completes.

## Capabilities

### New Capabilities

- `workspace-layout`: a virtual Cargo workspace under `crates/` with acyclic crate boundaries, per-crate documentation, and dependency-tree checks.

### Modified Capabilities

None.

## Impact

- Root `Cargo.toml`, `.copier-answers.yml`, `.ctl/ver.yaml`, `deny.toml`, and `mise.toml`.
- Root `src/` removed; new crate directories under `crates/`: `crates/nishiki-core/`, `crates/nishiki-langs/`, `crates/nishiki-textmate/`, `crates/nishiki/`, and `crates/nishiki-alloc-count/`.
- Support directories (`tests/`, `examples/`, `bench/`, `codegen/`, `oracle/`) remain at the repository root and update their path dependencies.
- Lexing output and warm instruction counts stay unchanged.
