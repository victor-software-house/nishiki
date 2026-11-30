# Tasks

Each slice is one pull request in a `gh stack` and leaves lexing output unchanged.

## 1. Split oversized hand-written modules

- [ ] 1.1 Split `src/rules/lexer.rs` and `src/rules.rs` into focused submodules under 500 to 800 lines.
  → verify: `Identity` shows no change, `verify` passes, and `Callgrind` at one codegen unit reads at or below 1.000.
- [ ] 1.2 Split `src/textmate/tokenizer.rs`, `src/textmate/compile/link.rs`, `src/textmate/regex/ast.rs`, and `src/textmate/regex/parse.rs` under 500 to 800 lines.
  → verify: `Identity` and `Shiki fidelity` pass, and `Callgrind` reads at or below 1.000.
- [ ] 1.3 Split `src/document.rs`, `src/markdown/lexer.rs`, and `src/html/engine.rs` under 500 to 800 lines.
  → verify: `Identity` shows no change, `verify` passes, and `Callgrind` reads at or below 1.000.

## 2. Virtual workspace extraction

- [ ] 2.1 Switch the root manifest to a virtual Cargo workspace (`layout: workspace`) and move core types, `Arena`, `Theme`, `Limits`, `Syntax`, `HandOff`, `Highlighter`, `Document`, and `rules` into `nishiki-core/`.
  → verify: `verify`, `check:features`, `doc:default-features`, and `doc:no-default-features` pass.
- [ ] 2.2 Extract the 73 compiled lexers into `nishiki-langs/` with all `lang-*` features and tiers, implementing `Syntax` and `HandOff`.
  → verify: `Identity`, `Shiki fidelity`, `check:features`, and `Callgrind` at one codegen unit read at or below 1.000.
- [ ] 2.3 Extract the TextMate engine into `nishiki-textmate/`, depending only on `nishiki-core`, and re-export all crates from the `nishiki/` facade.
  → verify: `verify`, `check:features`, `check:size`, and `Shiki fidelity` pass.
- [ ] 2.4 Move unpublished integration tests and examples into `nishiki-tests/` and `nishiki-examples/`, update `codegen/` and `bench/` manifests, and add per-crate `AGENTS.md` and `README.md` with `ReadmeDoctests`.
  → verify: `verify`, `codegen:test`, `bench:check`, and `check:layout` pass.

## 3. Boundary checks and release configuration

- [ ] 3.1 Add `check:tree`, `doc:default-features`, `doc:no-default-features`, and `deny.toml` `wrappers` enforcing the one-way crate graph.
  → verify: `verify` passes and a planted forbidden edge fails `check:tree`.
- [ ] 3.2 Configure `.ctl/ver.yaml` with `prerelease: rc`, internal `={version}` pin patterns, and workspace lock updates.
  → verify: `mise run ver check` and `cargo package --workspace --locked` pass.
