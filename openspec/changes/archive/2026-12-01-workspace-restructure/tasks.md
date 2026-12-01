# Tasks

Each slice is one pull request in a `gh stack` and leaves lexing output unchanged.

## 1. Split oversized hand-written modules

- [x] 1.1 Split `src/rules/lexer.rs` and `src/rules.rs` into focused submodules under 600 lines.
  → verify: `Identity` shows no change, `verify` passes, and `Callgrind` at one codegen unit reads at or below 1.000 ([core split 1][pr-96], [core split 2][pr-98]).
- [x] 1.2 Split `src/textmate/tokenizer.rs`, `src/textmate/compile/link.rs`, `src/textmate/regex/ast.rs`, and `src/textmate/regex/parse.rs` under 600 lines.
  → verify: `Identity` and `Shiki fidelity` pass, and `Callgrind` reads at or below 1.000 ([core split 1][pr-96], [core split 2][pr-98]).
- [x] 1.3 Split `src/document.rs`, `src/markdown/lexer.rs`, and `src/html/engine.rs` under 600 lines.
  → verify: `Identity` shows no change, `verify` passes, and `Callgrind` reads at or below 1.000 ([core split 1][pr-96], [core split 2][pr-98]).

## 2. Virtual workspace extraction under `crates/`

- [x] 2.1 Move `nishiki-alloc-count` into `crates/nishiki-alloc-count/` and extract core types into `crates/nishiki-core/`.
  De-monomorphize `Document<S>` via non-generic `DocumentBody`, gate test counters behind `_test-counts`, split `SyntaxIdentity` from `HandOffTarget`, add `const` size pins, and run Miri under strict provenance and tree borrows.
  → verify: `verify`, `check:features`, `doc`, `doc:default-features`, `doc:no-default-features`, `test:miri`, `Identity`, and `Callgrind` pass ([extract nishiki-core][pr-100]).
- [x] 2.2 Extract the TextMate engine into `crates/nishiki-textmate/`, depending only on `nishiki-core` through `HandOff`.
  → verify: `verify`, `check:features`, `Shiki fidelity`, `Identity`, and `Callgrind` pass ([extract nishiki-textmate][pr-104]).
- [x] 2.3 Extract the 73 compiled lexers and shared `rules` engine into `crates/nishiki-langs/` and move the facade into `crates/nishiki/`.
  Switch root `Cargo.toml` to a pure virtual workspace (`layout: workspace`) with no root `src/`.
  → verify: `verify`, `check:size`, `Identity`, `Shiki fidelity`, and `Callgrind` pass ([virtual workspace][pr-111]).
- [x] 2.4 Add `#[doc(inline)]` facade re-exports, a facade re-export parity test, updated `codegen/` and `bench/` manifests, and per-crate `AGENTS.md` and `README.md` with `ReadmeDoctests`.
  → verify: `verify`, `codegen:test`, `bench:check`, and `check:layout` pass ([virtual workspace][pr-111]).

## 3. Boundary checks and release configuration

- [x] 3.1 Add `check:tree`, `doc:default-features`, `doc:no-default-features`, pre-created `target/doc/<crate>` directories for parallel workspace docs, `wasm32-unknown-unknown` checks on `nishiki-core`, and `deny.toml` `wrappers`.
  → verify: `verify` passes and a forbidden dependency fails `check:tree` ([virtual workspace][pr-111]).
- [x] 3.2 Configure `.ctl/ver.yaml` with `prerelease: rc`, internal `={version}` pin patterns for all published crates under `crates/`, and workspace lock updates.
  → verify: `mise run ver check` and `cargo package --workspace --locked` pass ([virtual workspace][pr-111]).

[pr-96]: https://github.com/victor-software-house/nishiki/pull/96
[pr-98]: https://github.com/victor-software-house/nishiki/pull/98
[pr-100]: https://github.com/victor-software-house/nishiki/pull/100
[pr-104]: https://github.com/victor-software-house/nishiki/pull/104
[pr-111]: https://github.com/victor-software-house/nishiki/pull/111
