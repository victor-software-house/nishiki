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
   `vite.config.ts` hashes `public/nishiki.wasm` into `__WASM_HASH__` and injects a `<link rel="preload">` hint so deployments never serve stale cached binaries.

## Tasks

Run tasks through mise monorepo addressing from the repository root:

- `mise run //apps/web:dev`: start Vite dev server with live reload.
- `mise run //apps/web:wasm`: compile `wasm/` into `public/nishiki.wasm`.
- `mise run //apps/web:verify`: typecheck, lint, smoke-test `nishiki.wasm`, and build `dist/`.
