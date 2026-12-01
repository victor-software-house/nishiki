---
nishiki: minor
---

Mark growable public types `#[non_exhaustive]`, add builder and constructor helpers, and sort `Language` variants alphabetically:

- Mark `Limits`, `Limit`, `RuleScope`, `ThemeRule`, `ThemeSource`, `Style`, `Work`, and `Budget` `#[non_exhaustive]` alongside `Language`.
- Add `Limits::new`, `Limits::builder`, `Limits::to_builder`, `LimitsBuilder`, `Work::new`, `Budget::new` (`with_*`), `ThemeRule::new` (`with_*`), `ThemeSource::new` (`with_*`), and `Style::new`.
- Sort `Language` variants and `Language::ALL` alphabetically to match `README.md` and `Cargo.toml`.
