# crates/nishiki

Public facade crate for `nishiki`.

## Scope

- Re-exports core types from `nishiki-core`, compiled languages from `nishiki-langs`, and optional runtime TextMate grammar APIs from `nishiki-textmate`.
- Wraps `nishiki_textmate::Grammars` with `Language` default hand-offs so unresolved whole-grammar includes delegate to compiled lexers.
- Hosts `nishiki::unstable` (under `--cfg nishiki_unstable`) and cross-crate engine/hand-off integration tests (`textmate_tests`).

## Rules

- Every public re-export from sibling crates carries `#[doc(inline)]` and is covered by the facade re-export parity test in `src/lib.rs`.
- Keep `README.md`, `LICENSE-APACHE`, `LICENSE-MIT`, and `THIRD-PARTY-NOTICES.md` byte-identical to the repository root copies (`mise run check:local`).
- Keep `src/lib.rs`'s feature tier table synchronized with `Cargo.toml` and root `README.md` (`mise run check:tiers`).
