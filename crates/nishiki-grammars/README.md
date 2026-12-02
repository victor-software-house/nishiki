# nishiki-grammars

Bundled permissive long-tail `TextMate` grammars for [nishiki](https://github.com/victor-software-house/nishiki).

`nishiki-grammars` ships 153 permissively licensed long-tail Shiki grammars in compact LZ-compressed compiled form.
Each grammar decompresses lazily on first request and loads through `nishiki-textmate` with zero runtime JSON parsing.
Feature groups (`web`, `systems`, `config`, `data`, `docs`, `functional`, `scripting`, `hardware`, `misc`) let callers compile only the subsets they need.

## Example

```rust
use nishiki_core::{Highlighter, State};

let (grammar, grammars) = nishiki_grammars::load("clojure").unwrap();
let mut highlighter = Highlighter::for_grammar(grammar, &grammars).unwrap();
let mut state = State::default();
let mut tokens = Vec::new();
let _ = highlighter.line("(defn greet [name] (str \"hi \" name))", &mut state, &mut tokens);
assert!(!tokens.is_empty());
```

## Documentation

The API reference is on [docs.rs](https://docs.rs/nishiki-grammars).

## License

Dual-licensed under Apache-2.0 or MIT.
See [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md) for the bundled grammar notices.
