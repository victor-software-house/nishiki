# Design

## Context

`nishiki` currently compiles 73 languages (~700,000 lines of Rust tables and matchers), the arena, themes, streaming documents, and the TextMate engine inside one root package.
CI has to cap `CARGO_BUILD_JOBS` to 1 and 2 to stay within an 8 GiB runner, and editing a theme or document file recompiles every language.

The workspace rules in [coding standards][standards] and the [ctl-core][ctl-core] virtual workspace set the target shape.
Each crate covers one domain noun, lives in a top-level folder matching its package name, inherits `[workspace.lints]`, and publishes at one shared workspace version.

## 1. Crate graph

```text
                     nishiki-core
             (types, Arena, Theme, Limits,
              Syntax, HandOff, Highlighter,
              Document, shared rules engine)
                │              │
       ┌────────┘              └────────┐
       ▼                                ▼
 nishiki-langs                   nishiki-textmate
 (73 compiled lexers,            (TextMate compiler,
  lang-* features,                regex VM, Grammar,
  Markdown fences)                Grammars, ToTokens)
       │                                │
       └──────────────┬─────────────────┘
                      ▼
                   nishiki
        (facade crate, feature tiers)
```

Later phases attach `nishiki-render`, `nishiki-themes`, `nishiki-detect`, `nishiki-grammars`, and `nishiki-cli` onto this same graph without modifying `nishiki-core` or recompiling `nishiki-langs`.

## 2. Acyclic hand-off boundary

Today `Grammars::hand_off` takes `Language` directly, which couples the TextMate engine to the compiled lexers.
Splitting `nishiki-textmate` from `nishiki-langs` removes that edge:

1. `nishiki-core` defines a sealed `HandOff` trait exposing the scope name, `start_embedded`, and halting `lex_until` hooks.
2. `nishiki-langs` implements `Syntax` and `HandOff` for `Language`.
3. `nishiki-textmate` accepts any `HandOff` target in `Grammars`, with zero dependency on `nishiki-langs`.
4. The `nishiki` facade re-exports `Language`, `Grammar`, `Grammars`, `Highlighter`, and `Document` so callers see one coherent API.

## 3. Keeping compiled lexers fast

Cross-language embeds inside the 73 compiled lexers can be cyclic: HAML embeds Markdown and Markdown fences embed HAML, PHP, Ruby, and HTML.
Keeping all 73 compiled lexers inside `nishiki-langs` preserves static dispatch, avoids crate cycles, and keeps LLVM cross-module inlining intact for Callgrind parity.

Each language stays behind its own `lang-*` feature so downstream crates compile only the languages they enable.
Callers who want only custom TextMate grammars (or later `nishiki-grammars`) can depend on `nishiki-textmate` or `nishiki` with `default-features = false, features = ["textmate"]` and never compile `nishiki-langs`.

## 4. Workspace manifests, lints, and tooling

- Root `Cargo.toml` becomes a virtual manifest (`layout: workspace` in `.copier-answers.yml`) with `[workspace]`, `[workspace.package]`, `[workspace.dependencies]`, `[workspace.lints.*]`, and `[workspace.metadata.size]` placed contiguously before `[profile.dev]`.
- `[workspace.lints.rustdoc]` denies `invalid_rust_codeblocks`, `bare_urls`, and `missing_crate_level_docs`.
- `[workspace.lints.clippy]` restores `absolute_paths = "deny"` and adds `panic = "deny"` (with `allow-panic-in-tests = true` in `clippy.toml`).
- `nishiki-alloc-count` drops its duplicated lint tables and sets `[lints] workspace = true`, using item-level `#[expect(unsafe_code, reason = "...")]`.
- Excluded tooling workspaces (`codegen/`, `bench/`, `bench/compare/`) replace `unsafe_code = "forbid"` with `"deny"` and add `[lints.cargo]` and `[lints.rustdoc]`.
- Every published crate gets an `AGENTS.md` naming what it owns and forbids, and a `README.md` with Purpose, What it provides, Example, Features, Documentation, and License sections tested by `ReadmeDoctests`.
- `mise.toml` gains `check:tree` (asserting `nishiki-core` stays free of `regex-automata` and `nishiki-langs`, and `nishiki-langs` stays free of `serde` and `regex-automata`), `doc:default-features`, and `doc:no-default-features`.
- `.ctl/ver.yaml` sets `prerelease: rc`, lists the workspace root, and adds `patterns` and `pins` rewriting every internal `version = "={version}"` entry on each Version PR.

## 5. File-size splits before crate extraction

Before moving files across crates, pure-move pull requests split oversized hand-written modules (`src/rules/lexer.rs`, `src/textmate/tokenizer.rs`, `src/document.rs`, `src/rules.rs`, `src/markdown/lexer.rs`, `src/html/engine.rs`, `src/textmate/compile/link.rs`, `src/textmate/regex/ast.rs`, `src/textmate/regex/parse.rs`) below 500 to 800 lines by concern.
Each split leaves output unchanged and verifies Callgrind parity at one codegen unit.

## 6. Risks and migration order

- Moving `src/` into `nishiki-core/`, `nishiki-langs/`, `nishiki-textmate/`, and `nishiki/` touches many paths.
  Stack 53 and the template update land first so no long-lived branch conflicts with the move.
- Splitting across crate boundaries can shift inlining between `nishiki-core` (`rules::Lexer`) and `nishiki-langs`.
  Every hot generic method on `nishiki-core::rules` keeps `#[inline]`, and Callgrind verifies both 1-CGU and 16-CGU counts against the pre-split base.
- `check:size` budgets are re-baselined only if a measured difference is explained and justified.

[ctl-core]: https://github.com/victor-software-house/ctl-core
[standards]: ../../../CODING_STANDARDS.md
