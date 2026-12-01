# nishiki-langs

Compiled language lexers and shared rule engine for `nishiki`.

## Contents

- `Language`: enum of all 73 compiled languages with `from_name`, `id`, and `ALL`.
- `Document` and `Highlighter`: aliases over `nishiki_core::Document` and `nishiki_core::Highlighter` defaulting to `Language`.
- Shared compiled rule engine (`rules`) and per-language lexers, each behind a `lang-*` Cargo feature.

## Example

```rust
use nishiki_core::{State, Token};
use nishiki_langs::{Highlighter, Language};

let mut highlighter = Highlighter::new(Language::Rust);
let mut state = State::default();
let mut tokens: Vec<Token> = Vec::new();
highlighter.line("let answer = 42;", &mut state, &mut tokens);
assert!(!tokens.is_empty());
```

## Features

- `default`: enables `all`.
- `all`: enables all 73 compiled languages.
- `config`, `docs`, `systems`, `web`: overlapping language tiers.
- `lang-*`: individual language features (one per supported language).

## Documentation

Read the API documentation on [docs.rs](https://docs.rs/nishiki-langs).

## License

Dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).
