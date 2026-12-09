# nishiki web workbench

Pure client-side Effect UI (`@effect/ui`, `@effect/ui-kit`, Effect 4.2) browser workbench for `nishiki`, powered by `nishiki.wasm` and `@victor-software-house/ghostty-wasm`, built with Bun, Vite 8 (Rolldown + Oxc), Tailwind CSS v4, and `oxlint` + `tsrs`.

## The stage

The site opens on the stage: one glass window over a photograph, streaming code through `nishiki.wasm` at 150 tokens per second.

- Token colours are lifted at run time until they read on the photograph behind the glass (`src/stage/look.ts`).
- Sparks follow the writing position, in the theme's accent (`src/stage/sparks.ts`).
- The page comes into focus once its fonts load (`src/stage/boot.ts`).
- **Options** under the window, or the **O** key, opens the photograph, layout, sparks, speed and highlight controls.
- Playground and Sandbox sit on the same glass.
- The Playground highlights code as you type, beside a token inspector you can resize or hide, and replays it as a stream at a chosen speed (`src/playground/`).

`src/assets/` contains the fonts and photographs, with their licences.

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
