---
nishiki: minor
---

Mark growable public types `#[non_exhaustive]`, add builder and constructor helpers, and sort `Language` variants alphabetically:

- Mark `Limits`, `Limit`, `RuleScope`, `ThemeRule`, `ThemeSource`, `Style`, `Work`, and `Budget` `#[non_exhaustive]` alongside `Language`.
- Add `Limits::new`, `Limits::builder`, `Limits::to_builder`, `LimitsBuilder`, `Work::new`, `Budget::new` (`with_*`), `ThemeRule::new` (`with_*`), `ThemeSource::new` (`with_*`), and `Style::new`.
- Move TextMate and per-language recursion bounds (`max_end_patterns`, `max_regex_instructions`, `max_regex_calls`, `max_type_depth`, `max_qualified_segments`, and `max_loop_iterations`) into `Limits` and `Limit`.
- Accept `impl RangeBounds<usize>` in `Document::replace` and return named iterators `StyledTokens`, `StyleDeltas`, and `ReachedLimits`.
- Implement `FromStr` and `Display` on `Language` and `Color`, complete `FontStyle` bitflag traits, add `ThemeErrorKind` and `GrammarErrorKind`, and add an opt-in `serde` feature.
- Preserve non-hex CSS colour strings (`var(--...)`, `color(display-p3 ...)`) in `Theme` (`Theme::foreground_css`, `Theme::background_css`, `Style::has_css_foreground`, `Style::has_css_background`) while keeping hex themes allocation-free.
- Sort `Language` variants and `Language::ALL` alphabetically to match `README.md` and `Cargo.toml`.
