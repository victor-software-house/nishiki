# Ghostty streaming lab

Interactive Effect UI + Fluid Functionalism browser workbench that pairs `nishiki`'s `stream-sim` engine with `ghostty-web 0.4.0`.

## Run locally

```sh
mise run bench:ghostty-sim
```

The task builds `stream-sim` in release mode, builds the Effect UI bundle in `web/` with Vite 8 (Rolldown), and serves the workbench at `http://127.0.0.1:47834`.

## Architecture

- **Effect UI + Fluid Functionalism (`web/`)**: pure `@effect/ui` and `@effect/ui-kit` Elm Architecture over Effect 4.2 (zero React, zero virtual DOM), with Tailwind CSS v4 tokens, gliding fluid hover, spring transitions, and top-layer dialogs.
- **Imperative terminal and telemetry islands**: `ghostty-web 0.4.0` WebAssembly terminals and the 60 fps p99 latency sparkline mount as Effect `Mount` resources with structured cleanup.
- **Lockstep streaming and true pause**: one `/ws/compare` stream drives `Stability::Fast` and `Stability::ZeroFlicker` over identical chunks with `SIGSTOP`/`SIGCONT` server pause, buffered replay, clickable flicker inspection, `Cmd+K` command palette, shareable URL state, and `.cast` export.
- **Live PTY tab**: attach any interactive terminal program (such as `rawr`) with SGR 1006 mouse tracking, alternate-screen selection locking, and no unsolicited clipboard writes:

```sh
bun bench/ghostty-sim/serve.ts --pty-label rawr --pty /path/to/rawr
```
