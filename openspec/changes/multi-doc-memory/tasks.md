# Tasks

Each slice builds on [sans-io-renderers][render], [gorgeous-streaming][stream], and
[throughput][throughput].

## 1. Memory measurement harness

- [ ] 1.1 Add a `bench/` memory probe measuring live bytes, peak bytes, and allocation counts for
  50 concurrent streamed `Document` instances and a 100,000-line file.
  → verify: the probe runs cleanly under `bench:check` and records exact figures in
  `openspec/research/`.

## 2. Footprint reductions

- [ ] 2.1 Audit `Theme` sharing, `Scratch` sizing, `Entry` layout, and renderer cache footprints
  from the recorded profile and land zero-regression memory cuts.
  → verify: 50-document resident memory drops measurably while `Identity`, `verify`, and
  Callgrind stay at or below 1.000.

[render]: ../sans-io-renderers/proposal.md
[stream]: ../gorgeous-streaming/proposal.md
[throughput]: ../throughput/proposal.md
