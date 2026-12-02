# nishiki-themes

Pre-baked permissive Shiki themes for [nishiki](https://github.com/victor-software-house/nishiki).

`nishiki-themes` bundles 64 permissively licensed Shiki themes compiled at codegen time into static trie tables.
Loading a theme requires no JSON parsing, no `serde_json` dependency, and zero heap allocations.
Every theme matches `Theme::from_json` color-for-color and builds cleanly for `wasm32-unknown-unknown`.

## Example

```rust
use nishiki_themes::{GITHUB_DARK, NAMES, by_name};

assert_eq!(NAMES.len(), 64);

let theme = by_name("github-dark").unwrap();
assert_eq!(theme.name(), GITHUB_DARK.name());

let style = GITHUB_DARK.style(["string.quoted.double.rust", "source.rust"]);
assert_eq!(style, theme.style(["string.quoted.double.rust", "source.rust"]));
```

## Documentation

The API reference is on [docs.rs](https://docs.rs/nishiki-themes).

## License

Dual-licensed under Apache-2.0 or MIT.
See [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md) for the bundled theme notices.
