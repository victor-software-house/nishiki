# Design

## Context

`nishiki` compiles 73 languages (~700,000 lines of Rust tables and matchers), the arena, themes, streaming documents, and the TextMate engine inside one root package.
CI has to cap `CARGO_BUILD_JOBS` to 1 and 2 to fit inside an 8 GiB runner.
Editing a theme or document file recompiles every language.

The workspace rules in [coding standards][standards] and multi-crate Rust and JS/TS monorepos set the target shape (operator, 2026-11-30).
Root `Cargo.toml` becomes a pure virtual workspace manifest with no root `src/`.

Each crate is under `crates/<name>/`, inherits `[workspace.lints]`, and publishes at one shared workspace version.
Support directories (`tests/`, `examples/`, `bench/`, `codegen/`, `oracle/`) remain at the repository root, leaving room for `packages/` in Phase 7.

## 1. Crate graph

```text
                     crates/nishiki-core
             (types, Arena, Theme, Limits,
              Syntax, HandOff, Highlighter,
              Document, character primitives)
                │              │
       ┌────────┘              └────────┐
       ▼                                ▼
crates/nishiki-langs            crates/nishiki-textmate
(shared rules engine,           (TextMate compiler,
 73 compiled lexers,             regex VM, Grammar,
 lang-* features,                Grammars, ToTokens)
 Markdown fences)
       │                                │
       └──────────────┬─────────────────┘
                      ▼
                crates/nishiki
        (facade crate, feature tiers)
```

Later phases attach `crates/nishiki-render`, `crates/nishiki-themes`, `crates/nishiki-detect`, `crates/nishiki-grammars`, and `crates/nishiki-cli` onto this same graph without modifying `nishiki-core` or recompiling `nishiki-langs`.

## 2. Acyclic hand-off boundary

Today `Grammars::hand_off` takes `Language` directly, which couples the TextMate engine to the compiled lexers.
Splitting `nishiki-textmate` from `nishiki-langs` removes that edge:

1. `nishiki-core` defines `HandOff` and `HandOffTarget` exposing the grammar scope, halt flags, static scope tables, `start_embedded`, and `lex_handed` hooks.
2. `nishiki-langs` implements `Syntax` and `HandOff` for `Language`.
3. `nishiki-textmate` accepts any `HandOff` target in `Grammars`, with zero dependency on `nishiki-langs`.
4. The `nishiki` facade re-exports `Language`, `Grammar`, `Grammars`, `Highlighter`, and `Document` so callers see one coherent API.

## 3. Keeping compiled lexers and the rule engine fast

Cross-language embeds inside the 73 compiled lexers can be cyclic.
HAML embeds Markdown, and Markdown fences embed HAML, PHP, Ruby, and HTML.
Over 50 compiled lexers also define inherent `impl Lexer<'_, Lang>` matcher methods on the rule engine's `Lexer`.

Keeping all 73 compiled lexers and the shared `rules` engine together inside `crates/nishiki-langs/` avoids Rust orphan-rule conflicts.
It also preserves static dispatch, keeps LLVM cross-module inlining intact for Callgrind parity, and keeps `crates/nishiki-core/` minimal.

Each language stays behind its own `lang-*` feature so downstream crates compile only the languages they enable.
Callers who want only custom TextMate grammars (or later `nishiki-grammars`) can depend on `nishiki-textmate` or `nishiki` with `default-features = false, features = ["textmate"]` and never compile `nishiki-langs`.

## 4. Workspace manifests, lints, and tooling

- Root `Cargo.toml` becomes a virtual manifest (`layout: workspace` in `.copier-answers.yml`) with `[workspace]`, `[workspace.package]`, `[workspace.dependencies]`, `[workspace.lints.*]`, and `[workspace.metadata.size]` placed contiguously before `[profile.dev]`.
- `[workspace.lints.rustdoc]` denies `invalid_rust_codeblocks`, `bare_urls`, and `missing_crate_level_docs`.
- `[workspace.lints.clippy]` denies `absolute_paths` and `panic` (with `allow-panic-in-tests = true` in `clippy.toml`).
- `crates/nishiki-alloc-count` inherits `[lints] workspace = true` and uses item-level `#[expect(unsafe_code, reason = "...")]`.
- Excluded tooling workspaces (`codegen/`, `bench/`, `bench/compare/`) use `unsafe_code = "deny"` with `[lints.cargo]` and `[lints.rustdoc]`.
- Every published crate gets an `AGENTS.md` naming its scope and boundaries, and a `README.md` with Contents, Example, Features, Documentation, and License sections tested by `ReadmeDoctests`.
- `mise.toml` gains `check:tree`, `doc:default-features`, and `doc:no-default-features`.
  `check:tree` asserts that `nishiki-core` stays free of `regex-automata` and `nishiki-langs`, and `nishiki-langs` stays free of `serde` and `regex-automata`.
- `.ctl/ver.yaml` sets `prerelease: rc`, lists the published workspace crates, and adds `patterns` and `pins` rewriting every internal `version = "={version}"` entry on each Version PR.

## 5. File-size splits before crate extraction

Pure-move pull requests split oversized hand-written modules below 600 lines before moving files across crates.
Each split leaves output unchanged and verifies Callgrind parity at one codegen unit.

## 6. Risks and migration order

- Extracting crates incrementally (`crates/nishiki-core/` first, then `crates/nishiki-textmate/`, then `crates/nishiki-langs/` plus `crates/nishiki/` and virtual root `Cargo.toml`) proves Identity, Shiki fidelity, and Callgrind parity at each boundary.
- Splitting across crate boundaries can shift inlining between `nishiki-core` and `nishiki-langs`.
  Hot methods keep `#[inline]`, and Callgrind verifies both 1-CGU and 16-CGU counts against the pre-split base.
- `check:size` budgets are re-baselined only if a measured difference is explained and justified.

[standards]: ../../../../CODING_STANDARDS.md
