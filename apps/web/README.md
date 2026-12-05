# nishiki web workbench

Pure client-side Effect UI (`@effect/ui`, `@effect/ui-kit`, Effect 4.2) browser workbench for `nishiki`, powered by `nishiki.wasm` and official `libghostty-vt 1.0.2` WebAssembly, built with Bun, Vite 8 (Rolldown + Oxc), Tailwind CSS v4, and `oxlint` + `tsrs`.

## Run locally

All highlighting, streaming playback, scope inspection, `.cast` export, and opt-in Linux sandbox execution run client-side in WebAssembly.
Vite provides instant local development with hot module replacement:

```sh
mise run //apps/web:wasm
mise run //apps/web:dev
```

## Quality checks

```sh
mise run //apps/web:verify
```

- **Zero React, zero backend:** pure Effect Elm Architecture (`Schema` Model, `UiSchema.TaggedEnum` Messages, `Subscription`, and `Mount` resources).
- **Zero relative imports:** enforced by `oxlint` + `tsrs` and `@limegrass/eslint-plugin-import-alias` using `@/*` path aliases.
- **Native mise monorepo integration:** `[deps.bun]` keeps dependencies synchronized automatically while `//apps/web:wasm` and `//apps/web:build` track exact `sources` and `outputs`.
