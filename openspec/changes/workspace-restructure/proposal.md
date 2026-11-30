# Proposal

## Motivation

All 73 compiled languages, the core types, the streaming document layer, and the TextMate engine live in one root crate.
That monolithic crate takes about 2 GiB of RAM per compile.
It also forces a full rebuild of every language on any change to core types, themes, or the TextMate engine.

This layout blocks shipping opt-in renderers, bundled themes, long-tail grammars, and a CLI without pulling unrelated dependencies into one crate.

The [ctl-core][ctl-core] repository solved the same coupling by moving to a virtual Cargo workspace with one-way crate boundaries, per-crate guides, and `verctl` release-candidate pins.
`nishiki` adopts that layout before breaking the public API for `0.2.0-rc.1`.

## Changes

- Split oversized hand-written core files (`src/rules/lexer.rs`, `src/textmate/tokenizer.rs`, `src/document.rs`, `src/rules.rs`, `src/markdown/lexer.rs`, `src/html/engine.rs`, `src/textmate/compile/link.rs`, `src/textmate/regex/ast.rs`, `src/textmate/regex/parse.rs`) below 500 to 800 lines in pure-move pull requests.
- Convert the root `Cargo.toml` to a virtual Cargo workspace (`layout: workspace` in Copier answers) with contiguous `[workspace.*]` tables before `[profile.dev]`.
- Extract five crates in one dependency direction:
  - `nishiki-core`: core types, `Arena`, `Limits`, `Theme`, `Syntax`, `HandOff`, `Highlighter<S>`, `Document<S>`, the shared `rules` engine, and character primitives.
  - `nishiki-langs`: all 73 compiled lexers behind `lang-*` features and tiers, implementing `Syntax` and `HandOff`.
  - `nishiki-textmate`: pure-Rust TextMate compiler, regex VM, `Grammar`, `Grammars`, and optional `codegen` and `format` features, depending only on `nishiki-core`.
  - `nishiki`: facade crate re-exporting leaves behind additive features (`langs`, `textmate`, and later `html`, `ansi`, `themes`, `grammars`, `detect`).
  - Unpublished workspace members: `nishiki-alloc-count` (inheriting `[lints] workspace = true`), `nishiki-tests`, and `nishiki-examples`.
- Give each published crate its own `AGENTS.md` and standardized `README.md` with `ReadmeDoctests`.
- Enforce crate boundaries with `deny.toml` `wrappers`, `check:tree`, `doc:default-features`, and `doc:no-default-features`.
- Configure `.ctl/ver.yaml` with `prerelease: rc` and version-pin patterns so all workspace crates publish together as `0.2.0-rc.*` until the overhaul completes.

## Capabilities

### New Capabilities

- `workspace-layout`: a virtual Cargo workspace with acyclic crate boundaries, per-crate documentation, and dependency-tree checks.

### Modified Capabilities

None.

## Impact

- Root `Cargo.toml`, `.copier-answers.yml`, `.ctl/ver.yaml`, `deny.toml`, and `mise.toml`.
- New top-level crate directories: `nishiki-core/`, `nishiki-langs/`, `nishiki-textmate/`, `nishiki/`, `nishiki-tests/`, and `nishiki-examples/`.
- Excluded tooling workspaces (`codegen/`, `bench/`, `bench/compare/`) update their path dependencies and adopt `unsafe_code = "deny"` with `[lints.cargo]` and `[lints.rustdoc]`.
- Lexing output and warm instruction counts stay unchanged.

[ctl-core]: https://github.com/victor-software-house/ctl-core
