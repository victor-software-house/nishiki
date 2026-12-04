# Ghostty Web Streaming Simulator

Interactive browser harness for validating `nishiki`'s full ANSI rendering and high-throughput streaming inside real `ghostty-web` (`0.4.0`) terminal panes.

## Features

- **Side-by-side Ghostty panes:** compares `Stability::Fast` and `Stability::ZeroFlicker` live on the same stream with `DEC 2026` synchronized updates, SGR delta minimization, and provisional tail dimming.
- **High-throughput firehose control:** sweeps from 50 tok/s up to 100,000 tok/s and uncapped firehose, with live telemetry (MiB/s, chunks/s, p99 delta latency, ANSI bytes per frame, and exact recolor flicker counts).
- **Theme and colour-depth toggles:** switches across bundled `nishiki-themes` (`github-dark`, `monokai`, `tokyo-night`, `catppuccin-mocha`, `rose-pine`, `dracula`, `nord`, `vitesse-dark`) and `truecolor`, `256`, and `16` colour depths.
- **Optional live PTY pane (`--pty`):** streams any interactive CLI or TUI binary into a live Ghostty pane beside the streaming panes.

## Usage

Run the headless stress benchmark and parity check:

```sh
mise run bench:stream-sim -- --mode bench --passes 3 all
```

Launch the live web Ghostty simulator:

```sh
mise run bench:ghostty-sim
```

Attach an interactive terminal command alongside the simulator:

```sh
mise run bench:ghostty-sim -- --port 47834 --pty my-tui-binary
```
