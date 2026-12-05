# nishiki-wasm

Standalone `wasm32-unknown-unknown` bridge that powers the static browser playground, TextMate scope inspector, client-side Ghostty Stream Lab, and browser Linux sandbox command under `web/`.

It is excluded from the root Cargo workspace so published crates carry no WebAssembly glue or extra dependencies.

## Build

```sh
cargo build --manifest-path web/wasm/Cargo.toml --target wasm32-unknown-unknown --release
cp web/wasm/target/wasm32-unknown-unknown/release/nishiki_wasm.wasm web/public/nishiki.wasm
```

## Exports

The module exposes a zero-dependency C ABI over linear memory (`nk_alloc`, `nk_dealloc`, `nk_result_ptr`, `nk_result_len`, `nk_meta`, `nk_detect`, `nk_highlight`, `nk_stream_replay`, `nk_ansi`, `nk_register_theme`, `nk_register_grammar`) with UTF-8 JSON payloads validated on the TypeScript boundary.
