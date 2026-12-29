# nishiki web workbench

Pure client-side browser workbench for `nishiki`, powered by `nishiki_wasm.wasm`, `@victor-software-house/ghostty-wasm`, and `unkernel`.
Built with Bun and Vite+ (`vp`), deployed as Cloudflare Workers static assets at `https://nishiki.vsh.dev`.

## The stage

The site opens on one glass window over four photographic scenes, streaming code through `nishiki_wasm.wasm`.

- **Stream**: live streaming highlight playback with sparks and Web Audio instrument/tune accompaniment (`src/tabs/stream.ts`, `src/sound/`).
- **Playground**: interactive code editor and live scope inspector (`src/tabs/playground.ts`).
- **Sandbox**: opt-in browser Linux terminal running the `nishiki` CLI over Ghostty canvas (`src/tabs/sandbox.ts`, `src/linux/`).

`public/fonts/` and `public/scenes/` contain the bundled fonts and scenes with their licences.

## Run locally

All highlighting, streaming playback, scope inspection, and sandbox execution run client-side in WebAssembly.

```sh
mise run //apps/web:wasm
mise run //apps/web:dev
```

## Quality checks

```sh
mise run //apps/web:verify
```

- **Zero backend, zero UI framework**: direct TypeScript, plain CSS, WebGL scenery, and canvas rendering.
- **Zero relative imports**: enforced by `vp check` and `@limegrass/eslint-plugin-import-alias` using `@/*` path aliases.
- **Native mise monorepo integration**: `[deps.bun]` keeps dependencies synchronized while `//apps/web:wasm` and `//apps/web:build` track exact `sources` and `outputs`.
