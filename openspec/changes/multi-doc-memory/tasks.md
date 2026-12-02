# Tasks

Each slice builds on [sans-io-renderers][render] and [gorgeous-streaming][stream].

## 1. Memory measurement harness

- [x] 1.1 Add a `bench/` memory probe measuring live bytes, peak bytes, and allocation counts for
  50 concurrent streamed `Document` instances and a 100,000-line file.
  → verify: the probe runs cleanly under `bench:check` and records exact figures in
  `openspec/research/`.
  - 2026-12-02 (UTC): added `bench/src/bin/memory-probe.rs` using `nishiki-alloc-count::live()` and
    `measure()`, wired it into `mise-tasks/bench/check.sh`, and recorded exact before-and-after
    measurements and budgets in [2026-12-02-multi-doc-memory.md][research].

## 2. Footprint reductions

- [x] 2.1 Audit `Theme` sharing, `Scratch` sizing, `Entry` layout, and renderer cache footprints
  from the recorded profile and land zero-regression memory cuts.
  → verify: 50-document resident memory drops measurably while `Identity`, `verify`, and
  Callgrind stay at or below 1.000.
  - 2026-12-02 (UTC): cut `Entry` (48 B to 32 B), `Arena` child cache (1,024 B to 768 B), and
    boxed `Highlighter::scratch` released on `finish()`.
    Live memory fell 54.7% (`944.6 KiB`) on 50 docs and `2.0 MiB` on 100k-line Rust
    ([research][research]).

[render]: ../archive/2026-12-01-sans-io-renderers/proposal.md
[research]: ../../research/2026-12-02-multi-doc-memory.md
[stream]: ../archive/2026-12-02-gorgeous-streaming/proposal.md
