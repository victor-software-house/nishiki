# Ghostty streaming simulator

Live browser simulator that pairs `nishiki`'s `stream-sim` engine with `ghostty-web 0.4.0`.

## Run locally

```sh
mise run bench:ghostty-sim
```

The task builds `stream-sim` in release mode and serves the interactive UI at `http://127.0.0.1:47834`.

## Features

- **Lockstep Stream Lab**: drives `Stability::Fast` and `Stability::ZeroFlicker` from one synchronized chunk stream with a single unified scrubber, step controls (`Left`/`Right`), and clickable per-line flicker diagnostics.
- **Permissive long corpus scenarios**: streams audited files directly from `bench/corpus/` (`agent-uv-docker`, `agent-deno-ffi`, `agent-hono-workers`, `rust-regex-dfa`, `ts-nest-injector`, `diff-cmake-patch`) plus targeted micro-probes (`polyglot-md`, `recolor-stress`, `rust-deep`, `burst-json`).
- **LLM cadence and loop**: realistic subword-token bursts with configurable stream duration (`8s` to `90s` or uncapped firehose) and continuous loop playback.
- **Live PTY tab**: attach any real terminal app (such as `rawr`) with native SGR 1006 mouse forwarding, alt-screen selection locking, and no unsolicited clipboard writes:

```sh
bun bench/ghostty-sim/serve.ts --pty-label rawr --pty /path/to/rawr
```

## Headless benchmark and `.cast` export

```sh
mise run bench:stream-sim -- --mode bench --passes 3 all
mise run bench:stream-sim -- --mode cast --scenario agent-uv-docker --stability zero-flicker > trace.cast
```
