# nishiki-render

Sans-IO HTML and ANSI syntax highlight renderers for [nishiki](https://github.com/victor-software-house/nishiki).

`nishiki-render` builds on `nishiki-core`'s interned scope stacks and resolved `Style` values so warm rendering performs zero heap allocations on reused buffers.
It performs no IO, denies unsafe code, depends only on `nishiki-core` and `memchr`, and compiles for `wasm32-unknown-unknown`.

## Example

```rust
use nishiki_core::{Color, FontStyle, Stack, Style, Theme, ThemeSource, Token};
use nishiki_render::{StackCache, StyleKey, for_each_run};

let theme = Theme::new(ThemeSource::new());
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

let mut cache = StackCache::<StyleKey>::new();
cache.prepare(1, &theme, None);
let mut out = String::new();
for_each_run(
    "let foo",
    &tokens,
    &mut cache,
    |cache, stack| {
        cache
            .get_or_insert_with(stack, |_, buf| {
                buf.push_str("<span class=\"kw\">");
                key
            })
            .0
    },
    |cache, run| {
        out.push_str(cache.cached_slice(run.first_stack).unwrap_or_default());
        out.push_str(run.text);
        out.push_str("</span>");
    },
);
assert_eq!(out, "<span class=\"kw\">let foo</span>");
```

## Features

- `html` (default): enables `HtmlRenderer`, `HtmlOptions`, `HtmlWrapper`, `HtmlStyleMode`, `LineWrapper`, `LineNumbers`, `TokenBackgrounds`, `HtmlHooks`, and `NoHooks`.
- `ansi` (default): enables `AnsiRenderer`, `AnsiOptions`, `AnsiBackground`, `ColorDepth`, `SyncFrame`, `ProvisionalStyle`, `LineEndReset`, `SYNC_START`, `SYNC_END`, and `write_sync_frame_into`.

## Documentation

The API reference is on [docs.rs](https://docs.rs/nishiki-render).

## License

Dual-licensed under MIT or Apache-2.0.
