# nishiki web playground and Ghostty stream lab

First-class Effect UI (`@effect/ui`, `@effect/ui-kit`, Effect 4.2) and Fluid Functionalism browser workbench for `nishiki`, built with Bun, Vite 8 (Rolldown + Oxc), Tailwind CSS v4, `oxlint` + `tsrs`, and `ghostty-web 0.4.0`.

## Run locally

```sh
mise run bench:ghostty-sim
```

The command builds `stream-sim` in release mode, rebuilds `web/dist/` whenever sources change, and serves the workbench at `http://127.0.0.1:47834`.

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
- **Live PTY tab:** attach any terminal application (such as `rawr`) with SGR 1006 mouse tracking, alternate-screen selection locking, and no unsolicited clipboard writes:

```sh
bun web/serve.ts --pty-label rawr --pty /path/to/rawr
```
