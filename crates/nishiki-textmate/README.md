# nishiki-textmate

Standalone `TextMate` grammar compiler, regex engine, linker, and tokenizer for [nishiki](https://github.com/victor-software-house/nishiki).

Most callers depend on `nishiki` directly, which re-exports `Grammar`, `Grammars`, and `GrammarError` alongside compiled lexers.
Depend on `nishiki-textmate` with `nishiki-core` when you want custom `TextMate` grammars without compiling built-in language lexers.

## Contents

- `Grammar`: interned handle to a compiled `TextMate` grammar, loaded from Shiki/VS Code JSON or precompiled bytes.
- `Grammars`: grammar set for resolving includes, injections, and optional `HandOffTarget` delegations.
- `GrammarError`: structured compile, deserialization, and link errors.
- Build-script support: `ToTokens` (`codegen`) and `Grammar::to_rust` (`format`).

## Example

```rust
use nishiki_core::{Highlighter, State};
use nishiki_textmate::{Grammar, Grammars};

let json = r#"{
    "scopeName": "source.demo",
    "patterns": [{ "match": "\\b(let|fn)\\b", "name": "keyword.demo" }]
}"#;
let grammar = Grammar::from_json(json)?;
let mut highlighter = Highlighter::for_grammar(grammar, &Grammars::new())?;
let mut state = State::default();
let mut tokens = Vec::new();
let _ = highlighter.line("let x = 1;", &mut state, &mut tokens);
assert_eq!(
    highlighter.scopes(tokens[0].stack()).collect::<Vec<_>>(),
    vec!["keyword.demo", "source.demo"]
);
# Ok::<(), nishiki_textmate::GrammarError>(())
```

## Features

- `codegen`: implements `quote::ToTokens` for `Grammar` so build scripts can emit static grammars.
- `format`: enables `Grammar::to_rust` via `syn` and `prettyplease` (implies `codegen`).

## Documentation

The API reference is on [docs.rs](https://docs.rs/nishiki-textmate).

## License

Dual-licensed under MIT or Apache-2.0.
