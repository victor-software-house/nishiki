# nishiki-render

Sans-IO HTML and ANSI syntax highlight renderers for [nishiki](https://github.com/victor-software-house/nishiki).

`nishiki-render` builds on `nishiki-core`'s interned scope stacks and resolved `Style` values so warm rendering performs zero heap allocations on reused buffers.
It performs no IO, denies unsafe code, depends only on `nishiki-core` and `memchr`, and compiles for `wasm32-unknown-unknown`.

## Example

```rust
use nishiki_core::{Color, FontStyle, Stack, Style, Token};
use nishiki_render::{StyleKey, coalesce_runs};

let kw = Style::new(
    Color::from_hex("#f97583").unwrap(),
    Color::from_hex("#1e1e1e").unwrap(),
    FontStyle::BOLD,
);
let key = StyleKey::from_style(kw);
let tokens = [
    Token::from_parts(3, Stack::from_raw(1)),
    Token::from_parts(7, Stack::from_raw(1)),
];

let runs: Vec<_> = coalesce_runs("let foo", &tokens, |_| key).collect();
assert_eq!(runs.len(), 1);
assert_eq!(runs[0].text, "let foo");
```

## Documentation

The API reference is on [docs.rs](https://docs.rs/nishiki-render).

## License

Dual-licensed under MIT or Apache-2.0.
