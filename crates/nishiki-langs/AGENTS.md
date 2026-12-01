# crates/nishiki-langs

Compiled language lexers and the shared rule engine for `nishiki`.

## Scope

- Owns `Language`, all 73 compiled language lexers, the shared `rules` engine, and `HandOff` implementations for `Language`.
- Depends on `nishiki-core` and `memchr` alone in `[dependencies]`.
- Must stay free of `nishiki-textmate`, `serde`, `serde_json`, and `regex-automata` in normal dependencies (`mise run check:tree`).

## Rules

- Keep every language behind its own `lang-*` Cargo feature and verify single-language builds through `mise run check:features`.
- Never write `../` relative paths in tests; resolve repository fixtures through `crate::workspace_root()`.
- Keep generated files (`*/grammar.rs`, `*/words.rs`, `rules/blank_runs.rs`, `cpp/types.rs`, `html_words.rs`) under `codegen/` control; never edit them by hand.
