# nishiki-core

Core types, arena, limits, themes, streaming documents, and shared lexer primitives for nishiki.
This guide covers this crate only.
The repository's root [`AGENTS.md`](../../AGENTS.md) contains the workspace rules, and they apply here too.

## Scope

- Value types: `Token`, `Stack`, `State`, `Scopes`, and `Arena`.
- Line budgets and reports: `Limits`, `Limit`, `LineReport`, `Budget`, and `Work`.
- TextMate themes and style resolution: `Theme`, `ThemeRule`, `ThemeSource`, `RuleScope`, `Style`, `Color`, `ColorScheme`, `FontStyle`, and `ThemeError` (behind `json`).
- Generic highlighting and streaming: `Syntax`, `Highlighter<S>`, `Document<S>`, `DocumentLine`, `Freshness`, `Changes`, `EditError`, `Tail`, and `Until`.
- Shared lexer building blocks in `#[doc(hidden)] pub mod __internal`: byte comparisons, UTF-8 decoding, case folding, Shiki character class tables, FNV hashing, `Context`, `Line`, `Halt`, and `HandOffTarget`.
- Unstable core primitives (`Arena`, `is_space`, `is_word`, `Scope`, `Keyed`, `Scopes`) under `unstable` (`--cfg nishiki_unstable`).

It depends only on `memchr`, plus optional `serde_json` behind the `json` feature.

## Boundaries

- Compiled language lexers, the shared rule engine (`rules`), and the `Language` enum belong in `nishiki-langs`.
- The TextMate grammar compiler, regex VM, and `Grammar` / `Grammars` types belong in `nishiki-textmate`.
- Terminal ANSI and HTML renderers belong in `nishiki-render`.
- Bundled themes, bundled grammars, and file detection belong in `nishiki-themes`, `nishiki-grammars`, and `nishiki-detect`.

No regex crate (`regex-automata`, `regex-syntax`) or lexer crate enters `nishiki-core`'s dependency tree.

## Public API

- Every public item carries a doc comment describing its purpose, units, invariants, or return value.
- Items under `__internal` are `#[doc(hidden)]` for sibling workspace crates only and carry no semver promise.
- Items under `unstable` compile only with `--cfg nishiki_unstable` and carry no semver promise.
- `README.md` is the crates.io page; its example runs as a doctest through `ReadmeDoctests` in `src/lib.rs`.
