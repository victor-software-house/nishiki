# nishiki-textmate

Standalone `TextMate` grammar compiler, Oniguruma regex engine, linker, and tokenizer for nishiki.
This guide covers this crate only.
The repository's root [`AGENTS.md`](../../AGENTS.md) contains the workspace rules, and they apply here too.

## Scope

- Public grammar API: `Grammar`, `Grammars`, `GrammarError`, `ToTokens` (behind `codegen`), and `Grammar::to_rust` (behind `format`).
- JSON grammar parser and compact binary serialization (`from_json`, `from_bytes`, `to_bytes`).
- Acyclic hand-off linking through `nishiki_core::HandOff` and `nishiki_core::HandOffTarget`.
- Oniguruma regex parser, hybrid DFA/NFA scanner, backtracking VM, scope selector evaluator, and line tokenizer.
- Unstable parser and grammar model exports under `unstable` (`--cfg nishiki_unstable`).

It depends only on `nishiki-core`, `memchr`, `regex-automata`, `regex-syntax`, `serde`, and `serde_json`, plus optional code-generation crates behind `codegen` and `format`.

## Boundaries

- Compiled language lexers and the `Language` enum belong in `nishiki-langs`.
- `nishiki-textmate` never depends on `nishiki-langs` or embeds language-specific rules such as Svelte script prefixes; those run through `HandOffTarget`.
- Bundled third-party grammars belong in `nishiki-grammars`.

## Public API

- Every public item carries a doc comment describing its purpose, invariants, or error conditions.
- Items under `__private` and `__internal` are `#[doc(hidden)]` and carry no semver promise.
- Items under `unstable` compile only with `--cfg nishiki_unstable` and carry no semver promise.
- `README.md` is the crates.io page; its example runs as a doctest through `ReadmeDoctests` in `src/lib.rs`.
