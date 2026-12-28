# apps/web

Rules for working on the static `nishiki` browser workbench.

## Architecture

1. **Client-side only.**
   All highlighting, scope inspection, streaming playback, audio synthesis, and opt-in Linux sandbox execution run in the browser through `nishiki_wasm.wasm`.
   Never add runtime dev/prod branches (`localhost` checks, `/api/*` probes, or backend WebSockets) into production bundles.
   Vite+ handles local development and hot module replacement via `mise run //apps/web:dev`.

2. **Direct DOM and canvas rendering.**
   The workbench uses direct TypeScript, plain CSS (`src/styles/`), WebGL scenery (`src/stage/scenery.ts`), and Ghostty canvas rendering (`src/terminal/`) with zero UI framework overhead.
   All visual polish, typography (`public/fonts/`), photographic scenes (`public/scenes/`), sparks, and Web Audio music/instrument synthesis (`src/sound/`) are regression-tested in `e2e/shore.spec.ts`.

3. **Zero relative imports.**
   Every internal import uses `@/*` (or `@wasm/*`) path aliases, enforced by `vp check` and `@limegrass/eslint-plugin-import-alias`.

4. **Content-hashed WebAssembly loading.**
   The app imports `nishiki_wasm.wasm` via `@wasm/target/wasm32-unknown-unknown/wasm-release/nishiki_wasm.wasm?url` and `@victor-software-house/ghostty-wasm/ghostty-vt-small.wasm?url`.
   Vite+ hashes and emits both files, so deployments never serve stale cached binaries.
   `vite.config.ts` adds a `<link rel="preload">` hint for each emitted wasm file.
   The build keeps both binaries out of `public/`.

5. **Vite+ single config.**
   Formatting, linting, type-checking, Vitest, and bundling live in `vite.config.ts`.
   Never add `.oxfmtrc.json`, `oxlint.config.ts`, `vitest.config.ts`, or standalone `oxlint`, `oxfmt`, `tsrs`, or `vitest` packages.

## Tests

1. Unit tests sit next to their module, as `<module>.test.ts`, and run with `vp test --run`.
2. Browser tests in `e2e/` verify fonts, scenes, audio/music controls, tabs, and mobile layout against the built bundle with Playwright.
3. A bug fix adds a test that fails without the fix.
4. No test file reaches the production bundle.

## Tasks

Run tasks through mise monorepo addressing from the repository root:

- `mise run //apps/web:dev`: start Vite+ dev server (`vp dev`) with live reload.
- `mise run //apps/web:wasm`: compile `wasm/` into `wasm/target/wasm32-unknown-unknown/wasm-release/nishiki_wasm.wasm`.
- `mise run //apps/web:test`: run unit tests (`vp test --run`).
- `mise run //apps/web:e2e`: build `dist/` and run Playwright browser tests in `e2e/`.
  `mise run //apps/web:e2e:browsers` installs Chromium first.
- `mise run //apps/web:verify`: run `vp check` (format, lint, typecheck), `knip`, unit tests, wasm smoke test, and `cf:build` for Cloudflare Workers.
