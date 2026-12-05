# nishiki web playground and Ghostty stream lab

Pure client-side Effect UI (`@effect/ui`, `@effect/ui-kit`, Effect 4.2) and Fluid Functionalism browser workbench for `nishiki`, powered by `nishiki.wasm` and built with Bun, Vite 8 (Rolldown + Oxc), Tailwind CSS v4, `oxlint` + `tsrs`, and `ghostty-web 0.4.0`.

## Run locally with live reload

Everything in the Stream Lab, Playground, Scope Inspector, and opt-in Linux 7.x Sandbox runs client-side in WebAssembly with no backend server required.

```sh
cd web
bun install --frozen-lockfile
bun run dev
```

For optional local PTY attachment (such as inspecting a local `rawr` binary alongside the workbench), `web/serve.ts` provides a local-only WebSocket PTY bridge:

```sh
bun web/serve.ts --pty-label rawr --pty /path/to/rawr
```

## Quality checks

```sh
cd web
bun install --frozen-lockfile
bun run typecheck
bun run lint
bun run build
```

- **Zero React, zero virtual DOM:** pure Effect Elm Architecture (`Schema` Model, `UiSchema.TaggedEnum` Messages, `Subscription`, and `Mount` resources).
- **Zero relative imports:** enforced by `oxlint` + `tsrs` (Cloudflare / VoidZero Rust TypeScript backend) and `@limegrass/eslint-plugin-import-alias` using `@/*` path aliases.
- **Optimistic preloading:** `nishiki.wasm` (content-hashed), `ghostty-web`, Playground, and the `unkernel/web` module preload in parallel and on browser idle so switching tabs feels instant.
