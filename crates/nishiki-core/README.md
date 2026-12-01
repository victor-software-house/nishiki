# nishiki-core

Core types, arena, themes, limits, streaming documents, and lexer primitives for [nishiki](https://github.com/victor-software-house/nishiki).

Most callers depend on `nishiki` directly, which re-exports these types alongside compiled lexers and the TextMate engine.
Depend on `nishiki-core` when building a renderer, custom syntax integration, or tooling crate without pulling in language lexers or regex dependencies.

## Contents

- `Token`, `Stack`, `State`, and `Scopes`: compact, interned token and scope-stack handles.
- `Limits`, `Limit`, `LineReport`, `Budget`, and `Work`: deterministic per-line byte, step, depth, and node bounds.
- `Theme`, `ThemeSource`, `ThemeRule`, `RuleScope`, `Style`, `Color`, `ColorScheme`, and `FontStyle`: TextMate theme resolution matching Shiki and VS Code.
- `Syntax`, `Highlighter<S>`, `Document<S>`, `DocumentLine`, `Freshness`, `Changes`, `Tail`, and `Until`: incremental line-by-line and streaming highlighting.

## Example

```rust
use nishiki_core::{Color, Limits, RuleScope, Theme, ThemeRule, ThemeSource};

let theme = Theme::new(ThemeSource {
    rules: vec![ThemeRule {
        scope: RuleScope::Selectors("keyword.control".into()),
        foreground: Some("#f97583".into()),
        ..ThemeRule::default()
    }],
    ..ThemeSource::default()
});

let style = theme.style(["keyword.control.rust", "source.rust"]);
assert_eq!(style.foreground, Color::from_hex("#f97583").unwrap());
assert!(Limits::default().depth.is_some());
```

## Features

- `json`: enables `Theme::from_json` and `ThemeError` via `serde_json`.
  Off by default.

Without `json`, `nishiki-core` depends only on `memchr`.

## Documentation

The API reference is on [docs.rs](https://docs.rs/nishiki-core).

## License

Dual-licensed under MIT or Apache-2.0.
