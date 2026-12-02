# Proposal

## Motivation

`nishiki` is at `0.1.0` on crates.io, and several public types cannot grow without breaking callers.
`Limits`, `Limit`, `Language`, `RuleScope`, `ThemeRule`, `ThemeSource`, `Style`, `Work`, and `Budget` lack `#[non_exhaustive]`.
Per-language and TextMate recursion bounds sit in private module constants instead of `Limits`.

`Document` is hardcoded to `Highlighter<Language>`, blocking custom TextMate grammars and `RuleSyntax<G>` from streaming and incremental editing.
Several signatures also depart from the Rust API Guidelines:

- `Document::replace` takes `Range<usize>` instead of `impl RangeBounds<usize>`.
- Two public methods return `impl Iterator` instead of named iterator types.
- `FontStyle` lacks standard bitflag traits, `Theme` drops non-hex CSS colors, and public types lack compile-time `Send + Sync` assertions.

Every planned breaking API change ships once under `0.2.0-rc.*` release candidates (`verctl` `prerelease: rc`).
Downstream Rust consumers (such as `rawr`) can adopt early while stable `0.2.0` waits for the core Rust library overhaul to settle.

## Changes

- Mark growable public enums and option structs `#[non_exhaustive]`.
- Add `Limits::builder()` and `Limits::new()`, and move all per-language and TextMate bound constants into `Limits` and `Limit`.
- Sort `Language` variants alphabetically in `nishiki-langs`.
- Generalize `Document<S: Syntax = Language>` so any `Syntax` streams and edits incrementally.
- Accept `impl RangeBounds<usize>` in `Document::replace`, return named iterator types (`StyledTokens<'a>`, `ReachedLimits`), implement `FromStr` and `Display` on `Language` and `Color`, add full flag traits on `FontStyle`, add an opt-in `serde` feature, and add compile-time `Send + Sync` checks for every public type.
- Extend `Theme` to preserve non-hex CSS color values (`var(--...)`, Display P3) beside parsed hex `Color` values.
- Cut `0.2.0-rc.1` once this change and [shiki-exact-gaps][gaps] land.

## Capabilities

### New Capabilities

- `public-api`: ergonomic, `#[non_exhaustive]`, `Send + Sync` public library types, generic streaming `Document<S>`, and opt-in `serde` support.

### Modified Capabilities

- `line-limits`: `Limits` becomes `#[non_exhaustive]` with a builder and absorbs all per-language and TextMate engine bounds.
- `theme-colouring`: `Theme` preserves non-hex CSS color strings alongside parsed sRGB hex colors.

## Impact

- Public API in `nishiki-core`, `nishiki-langs`, `nishiki-textmate`, and `nishiki`.
- Breaking changes ride on `0.2.0-rc.*` candidates via `.ctl/ver.yaml` `prerelease: rc`.
- Lexing scopes and hex theme colors stay unchanged.

[gaps]: ../archive/2026-12-01-shiki-exact-gaps/proposal.md
