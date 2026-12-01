# Design

## Context

This change executes the breaking public API overhaul planned in [AGENTS.md][agents] ("Limits") and audited against the `rust-projects` and `beautiful-rust` checklists.
It builds on top of [workspace-restructure][workspace] and ships as `0.2.0-rc.1` under `verctl` `prerelease: rc`.
Stable `0.2.0` stays held until the full overhaul finishes.

## 1. Extensible types and `Limits` builder

Public structs and enums that will gain fields or variants become `#[non_exhaustive]`:
`Limits`, `Limit`, `Language`, `RuleScope`, `ThemeRule`, `ThemeSource`, `Style`, `Work`, and `Budget`.
Closed value types whose fields are fixed by definition (`Color`, `Token`, `Stack`, `State`, `ColorScheme`) stay exhaustive, with their rustdoc stating why.

`Limits` gains `Limits::new()` (matching `Limits::default()`) and `Limits::builder() -> LimitsBuilder` with infallible field setters (`line_bytes`, `work`, `depth`, `nodes`, `max_end_patterns`, `max_regex_instructions`, `max_regex_calls`, `max_type_depth`, `max_qualified_segments`, `max_loop_iterations`) and `build() -> Limits`.
Every per-language constant (`src/cpp/limits.rs`, `src/csharp/limits.rs`, `src/typescript/limits.rs`, `src/markdown/limits.rs`) and TextMate constant (`MAX_END`, `MAX_INSTRUCTIONS`, `MAX_CALLS`) becomes a configurable default inside `Limits` with an override and a disable path (`None`).

## 2. Generic streaming `Document<S>`

`Document<S: Syntax = Language>` replaces the concrete `Document` struct so `Document::new(Language::Rust, theme)` keeps working while callers can also write `Document::for_syntax(highlighter, theme)` for a loaded TextMate `Grammar` or `RuleSyntax<G>`.
`Document::replace` takes `impl RangeBounds<usize>` instead of `Range<usize>` (`M-IMPL-RANGEBOUNDS`).

## 3. Standard traits, iterators, and `Send + Sync`

- **Named iterators (`C-NEWTYPE-HIDE`):** `DocumentLine::styled` returns `StyledTokens<'a>` and `LineReport::limits` returns `ReachedLimits`, matching `Highlighter::scopes` returning `Scopes<'_>`.
- **Parsing and formatting:** `Language` and `Color` implement `FromStr` (with typed error types) and `Display`, paired with `Language::from_name` and `Color::from_hex`.
- **Flag ergonomics (`C-NUM-FMT`):** `FontStyle` implements `Default`, `is_empty`, `BitOrAssign`, `BitAnd`, `BitAndAssign`, `LowerHex`, `UpperHex`, `Octal`, and `Binary`.
- **Opt-in serialization (`C-SERDE`):** A `serde` feature derives `Serialize` and `Deserialize` on passive data types (`Color`, `FontStyle`, `ColorScheme`, `Style`, `RuleScope`, `ThemeRule`, `ThemeSource`, `Limits`, `Work`, `Limit`, `Language`, `Token`, `Changes`, `Freshness`, `Tail`, `Until`).
- **Concurrency pins (`C-SEND-SYNC`):** Compile-time assertions verify `Send` (and `Sync` where applicable) for `Highlighter<Language>`, `Highlighter<Grammar>`, `Document<Language>`, `Document<Grammar>`, `Theme`, `Grammar`, `Grammars`, `Limits`, `Token`, `Stack`, `State`, and every public error type.
- **Alphabetical `Language`:** Sort the `languages!` table rows alphabetically so `Language` discriminants and `Language::ALL` match `README.md` and `Cargo.toml`.

## 4. Non-hex CSS colors in `Theme`

VS Code and Shiki themes can specify CSS variables (`var(--shiki-token-keyword)`) or `color(display-p3 ...)` values.
Today `Theme` drops non-hex strings to `None`.

`Theme` preserves raw non-hex color strings in a compact interned table alongside parsed sRGB `Color` values, exposing an optional CSS color accessor on `Style` while keeping `Color` copyable and hex-fast on the hot path.
Exact sRGB hex behavior stays identical to Shiki.

## 5. Risks

- Moving language constants into `Limits` passes them down hot lexers.
  Each hot loop reads `Copy` values from `Limits` with no extra allocation; Callgrind verifies parity at 1 CGU and 16 CGU.
- Preserving non-hex CSS strings must not bloat `Style` on the hot path.
  `Style` stays small and `Copy`, storing an optional interned handle or keeping hex styles allocation-free.

[agents]: ../../../AGENTS.md
[workspace]: ../archive/2026-12-01-workspace-restructure/proposal.md
