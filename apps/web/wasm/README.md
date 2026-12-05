# nishiki-wasm

Standalone `wasm32-unknown-unknown` bridge powering the static browser workbench under `apps/web/`.

## Build

```sh
mise run //apps/web:wasm
```

This crate is excluded from the root Cargo workspace so published `nishiki-*` crates stay free of WebAssembly glue and `serde_json` runtime dependencies.
