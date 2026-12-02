# Tasks

Each slice is one pull request in a `gh stack` on top of [workspace-restructure][workspace].

## 1. `Limits` and `#[non_exhaustive]`

- [x] 1.1 Mark growable public types `#[non_exhaustive]` (`Limits`, `Limit`, `Language`, `RuleScope`, `ThemeRule`, `ThemeSource`, `Style`, `Work`, `Budget`) and sort `Language` variants alphabetically.
  → verify: `verify`, `test:doc`, and `check:docs` pass, and a `minor` changeset fragment records the break.
  - 2026-12-01 (UTC): merged in [PR #130][pr130] ([`4ddc5988`][c-4ddc5988]); marked `Limits`, `Limit`, `RuleScope`, `ThemeRule`, `ThemeSource`, `Style`, `Work`, and `Budget` `#[non_exhaustive]` (with `Language` already marked), sorted all 73 `Language` rows alphabetically, and added `.changeset/v02-api-overhaul.md` (`nishiki: minor`).
- [x] 1.2 Add `const fn` `Limits::new()`, `Limits::builder()`, and `LimitsBuilder` setters, and move all per-language and TextMate bound constants into `Limits` and `Limit`.
  → verify: every bound has a unit test for the default, override, and disable paths; `Callgrind` reads at or below 1.000.
  - 2026-12-01 (UTC): merged in [PR #132][pr132] ([`84ff40b2`][c-84ff40b2]); moved all six TextMate and hand-lexer bounds into `Limits`, `LimitsBuilder`, and `Limit` with default/override/disable tests and Callgrind green.

## 2. Generic `Document<S>` and Rust API Guidelines traits

- [x] 2.1 Accept `impl RangeBounds<usize>` in `Document::replace` and return named iterators `StyledTokens<'a>` and `ReachedLimits`.
  Add a fixed-header differential fuzz test verifying streaming invariance, edit invariance, and limit termination jointly.
  → verify: tests stream and edit a loaded TextMate `Grammar` through `Document<Grammar>` and match one-shot lexing.
  - 2026-12-01 (UTC): merged in [PR #133][pr133] ([`09da2391`][c-09da2391]); generalized `Document::replace` to `impl RangeBounds<usize>`, replaced `impl Iterator` returns with `StyledTokens<'a>`, `StyleDeltas<'a>`, and `ReachedLimits`, and added `Document<Grammar>` streaming/editing and joint differential fuzz tests.
- [x] 2.2 Implement `FromStr` and `Display` on `Language` and `Color`, complete `FontStyle` bitflag traits, add coarse error categories on growing error enums, add opt-in `serde` derives, and add `const` `Send + Sync` pins plus zero-dep `#[cfg(doctest)]` `compile_fail` tests.
  → verify: `verify`, `check:features` (with and without `serde`), and `test:doc` pass.
  - 2026-12-01 (UTC): merged in [PR #134][pr134] ([`57e2fc26`][c-57e2fc26]); added `FromStr`/`Display`, `FontStyle` bitflag/radix traits, `ThemeErrorKind`/`GrammarErrorKind`, opt-in `serde`, `Send`/`Sync` pins, and `compile_fail` doctests.

## 3. Non-hex CSS colors in `Theme`

- [x] 3.1 Preserve non-hex CSS color values (`var(--...)`, Display P3) in `Theme` while keeping hex styling allocation-free and Shiki-exact.
  → verify: unit tests cover CSS-variable themes, oracle colour tests pass unchanged, and `Callgrind` colour rows stay at or below 1.000.
  - 2026-12-01 (UTC): merged in [PR #135][pr135] ([`5e6b37bf`][c-5e6b37bf]) and [PR #137][pr137] ([`cc5ef210`][c-cc5ef210]); added interned non-hex CSS colour table (`Theme::foreground_css`, `Theme::background_css`), 12-byte `Option<Style>` niche, 40-byte `Rule`, CSS variable / Display P3 / `oklch` tests, and Callgrind 73/73 green.

## 4. Release candidate

- [x] 4.1 Publish `0.2.0-rc.1` through the `verctl` Version PR once this change and [shiki-exact-gaps][gaps] land.
  → verify: `docs.rs` builds `0.2.0-rc.1` cleanly and a clean consumer crate compiles against `nishiki = "=0.2.0-rc.1"`.
  - 2026-12-02 (UTC): merged Version [PR #120][pr120] ([`d78d09ee`][c-d78d09ee]), bootstrapped all 8 workspace crates to crates.io at `0.2.0-rc.1` with trusted publishing (`release.yml`) registered on 8/8 crates, published [v0.2.0-rc.1][rel-rc1], confirmed `docs.rs` `doc_status: true` on 8/8 crates, and verified a clean consumer compiled and ran against `nishiki = "=0.2.0-rc.1"`.

[c-09da2391]: https://github.com/victor-software-house/nishiki/commit/09da2391
[c-4ddc5988]: https://github.com/victor-software-house/nishiki/commit/4ddc5988
[c-57e2fc26]: https://github.com/victor-software-house/nishiki/commit/57e2fc26
[c-5e6b37bf]: https://github.com/victor-software-house/nishiki/commit/5e6b37bf
[c-84ff40b2]: https://github.com/victor-software-house/nishiki/commit/84ff40b2
[c-cc5ef210]: https://github.com/victor-software-house/nishiki/commit/cc5ef210
[c-d78d09ee]: https://github.com/victor-software-house/nishiki/commit/d78d09ee
[gaps]: ../2026-12-01-shiki-exact-gaps/tasks.md
[pr120]: https://github.com/victor-software-house/nishiki/pull/120
[pr130]: https://github.com/victor-software-house/nishiki/pull/130
[pr132]: https://github.com/victor-software-house/nishiki/pull/132
[pr133]: https://github.com/victor-software-house/nishiki/pull/133
[pr134]: https://github.com/victor-software-house/nishiki/pull/134
[pr135]: https://github.com/victor-software-house/nishiki/pull/135
[pr137]: https://github.com/victor-software-house/nishiki/pull/137
[rel-rc1]: https://github.com/victor-software-house/nishiki/releases/tag/v0.2.0-rc.1
[workspace]: ../2026-12-01-workspace-restructure/tasks.md
