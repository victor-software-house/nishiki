# apps/web

Rules for working on the static `nishiki` browser workbench.

## Architecture

1. **Client-side only.**
   All highlighting, scope inspection, streaming replay, `.cast` export, and opt-in Linux sandbox execution run in the browser through `nishiki.wasm`.
   Never add runtime dev/prod branches (`localhost` checks, `/api/*` probes, or backend WebSockets) into production bundles.
   Vite handles local development and hot module replacement via `mise run //apps/web:dev`.

2. **Effect UI and zero virtual-DOM churn on hot paths.**
   Structural chrome lives in Effect UI (`@effect/ui`, `@effect/ui-kit`, Effect 4.2).
   60fps playback telemetry, playhead scrubber updates, Ghostty canvas writes, and sparkline repaints run through imperative DOM refs in `src/stream/` without triggering full-tree re-renders.

3. **Zero relative imports.**
   Every internal import uses `@/*` path aliases, enforced by `oxlint` and `tsrs`.

4. **Content-hashed WebAssembly loading.**
   The app loads `nishiki_wasm.wasm` with `new URL(…, import.meta.url)` and imports `@victor-software-house/ghostty-wasm/ghostty-vt-small.wasm?url`.
   Vite hashes and emits both files, so deployments never serve stale cached binaries.
   `vite.config.ts` adds a `<link rel="preload">` hint for each emitted wasm file.
   The build keeps both files out of `public/`.

## Tests

1. Unit and property tests sit next to their module, as `<module>.test.ts`.
   Property tests use `it.prop` from `@effect/vitest`, with Schema inputs.
2. Effect UI tests follow `@effect/ui/testing`, next to the component:
   - `<component>.story.test.ts` drives `update` with a `Story`;
   - `<component>.scene.test.ts` drives the view with an `HtmlScene`;
   - `<component>.play.test.ts` runs the runtime on `TestHost`.
3. Browser tests in `e2e/` cover what happy-dom cannot run: mounts, CSS animations, scrolling and the canvas viewport.
   They run with Playwright against the built bundle.
4. A bug fix adds a test that fails without the fix.
5. No test file or `@effect/ui/testing` import reaches the production bundle.

## Tasks

Run tasks through mise monorepo addressing from the repository root:

- `mise run //apps/web:dev`: start Vite dev server with live reload.
- `mise run //apps/web:wasm`: compile `wasm/` into `wasm/target/wasm32-unknown-unknown/wasm-release/nishiki_wasm.wasm`.
- `mise run //apps/web:test`: run the Vitest tests under `src/`.
- `mise run //apps/web:e2e`: build `.cloudflare/output` and run the Playwright tests in `e2e/` against the Cloudflare preview server.
  `mise run //apps/web:e2e:browsers` installs Chromium first.
- `mise run //apps/web:verify`: check formatting (`oxfmt`), lint (`oxlint`), typecheck (`tsrs`), check dependencies (`knip`), run the Vitest tests, smoke-test `nishiki_wasm.wasm`, and build `.cloudflare/output` via `cf build --mode production`.
- `mise run //apps/web:deploy`: deploy the prebuilt `.cloudflare/output` static assets to Cloudflare Workers on `nishiki.vsh.dev`.
