# Tasks

Each slice is one pull request in a `gh stack` on top of [workspace-restructure][workspace].

## 1. `Limits` and `#[non_exhaustive]`

- [x] 1.1 Mark growable public types `#[non_exhaustive]` (`Limits`, `Limit`, `Language`, `RuleScope`, `ThemeRule`, `ThemeSource`, `Style`, `Work`, `Budget`) and sort `Language` variants alphabetically.
  → verify: `verify`, `test:doc`, and `check:docs` pass, and a `minor` changeset fragment records the break.
  - 2026-12-01: marked `Limits`, `Limit`, `RuleScope`, `ThemeRule`, `ThemeSource`, `Style`, `Work`, and `Budget` `#[non_exhaustive]` (with `Language` already marked) and documented why `Color`, `Token`, `Stack`, `State`, and `ColorScheme` stay closed.
  - 2026-12-01: added `Limits::new`, `Limits::builder`, `Limits::to_builder`, `LimitsBuilder`, `Work::new`, `Budget::new`, `ThemeRule::new`, `ThemeSource::new`, and `Style::new`, sorted all 73 `Language` rows alphabetically matching `README.md`, and added `.changeset/v02-api-overhaul.md` (`nishiki: minor`).
- [x] 1.2 Add `const fn` `Limits::new()`, `Limits::builder()`, and `LimitsBuilder` setters, and move all per-language and TextMate bound constants into `Limits` and `Limit`.
  → verify: every bound has a unit test for the default, override, and disable paths; `Callgrind` reads at or below 1.000.
  - 2026-12-01: added `max_end_patterns`, `max_regex_instructions`, `max_regex_calls`, `max_type_depth`, `max_qualified_segments`, and `max_loop_iterations` to `Limits`, `LimitsBuilder`, and `Limit` (widening `LineReport` to `u16` while keeping `Entry <= 48` bytes).
  - 2026-12-01: wired TextMate (`search.rs`, `vm.rs`, `program.rs`, `captures.rs`) and hand lexers (`cpp`, `csharp`, `markdown`, `html`, `perl`, `objective_c`, `objective_cpp`, `matlab`, `latex`), with default/override/disable tests for all six bounds.

## 2. Generic `Document<S>` and Rust API Guidelines traits

- [x] 2.1 Accept `impl RangeBounds<usize>` in `Document::replace` and return named iterators `StyledTokens<'a>` and `ReachedLimits`.
  Add a fixed-header differential fuzz test verifying streaming invariance, edit invariance, and limit termination jointly.
  → verify: tests stream and edit a loaded TextMate `Grammar` through `Document<Grammar>` and match one-shot lexing.
  - 2026-12-01: generalized `Document::replace` to `impl RangeBounds<usize>`, replaced `impl Iterator` return types with `StyledTokens<'a>`, `StyleDeltas<'a>`, and `ReachedLimits` (all `ExactSizeIterator + DoubleEndedIterator + FusedIterator`), and re-exported them from `nishiki-core` and `nishiki`.
  - 2026-12-01: added `document_streams_and_edits_a_loaded_textmate_grammar` in `loaded.rs` and joint fixed-header differential fuzz tests in `tests/it/stream/differential.rs`.
- [x] 2.2 Implement `FromStr` and `Display` on `Language` and `Color`, complete `FontStyle` bitflag traits, add coarse error categories on growing error enums, add opt-in `serde` derives, and add `const` `Send + Sync` pins plus zero-dep `#[cfg(doctest)]` `compile_fail` tests.
  → verify: `verify`, `check:features` (with and without `serde`), and `test:doc` pass.
  - 2026-12-01: added `ParseColorError` / `FromStr` on `Color`, `ParseLanguageError` / `FromStr` / `Display` on `Language`, complete `FontStyle` bitflag and radix traits, `ThemeErrorKind` / `GrammarErrorKind`, and opt-in `serde` support across `nishiki-core`, `nishiki-langs`, and `nishiki`.
  - 2026-12-01: added compile-time `Send` / `Sync` pins and round-trip tests in `crates/nishiki/src/api_tests.rs`, `#[cfg(doctest)]` `compile_fail` checks in `crates/nishiki/src/lib.rs`, and `serde` checks in `mise-tasks/check/features.sh`.

## 3. Non-hex CSS colors in `Theme`

- [x] 3.1 Preserve non-hex CSS color values (`var(--...)`, Display P3) in `Theme` while keeping hex styling allocation-free and Shiki-exact.
  → verify: unit tests cover CSS-variable themes, oracle colour tests pass unchanged, and `Callgrind` colour rows stay at or below 1.000.
  - 2026-12-01: added interned non-hex CSS colour table to `Theme` (`Theme::foreground_css`, `Theme::background_css`) and compact `Option<NonZeroU16>` handles on `Style` (`Style::has_css_foreground`, `Style::has_css_background`, keeping `Style` `Copy` and `<= 16` bytes), with zero allocations and unchanged hot path for hex-only themes.
  - 2026-12-01: added unit tests covering CSS variables, Display P3, `oklch(...)`, parent-selector inheritance, hex/CSS override ordering, malformed `#...` rejection, and empty CSS table on hex-only themes.

## 4. Release candidate

- [ ] 4.1 Publish `0.2.0-rc.1` through the `verctl` Version PR once this change and [shiki-exact-gaps][gaps] land.
  → verify: `docs.rs` builds `0.2.0-rc.1` cleanly and a clean consumer crate compiles against `nishiki = "=0.2.0-rc.1"`.

[gaps]: ../archive/2026-12-01-shiki-exact-gaps/tasks.md
[workspace]: ../archive/2026-12-01-workspace-restructure/tasks.md
