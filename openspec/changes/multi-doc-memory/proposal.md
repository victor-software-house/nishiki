# Proposal

## Motivation

Chat applications and code editors often keep 50 to 100 highlighted `Document` instances live at
once, or load single files past 100,000 lines.
Current memory checks count allocations on one warm pass over small oracle fixtures.
They do not yet measure resident memory across many concurrent documents, large line tables, or
per-stack renderer caches.

## Changes

- Add a multi-document and large-file memory benchmark measuring live bytes and peak allocations
  for 50 concurrent streamed `Document` instances and a 100,000-line file.
- Audit and tighten per-line `Entry`, `Arena`, `DocumentBody`, and `nishiki-render` cache
  footprints where measurement shows avoidable overhead.
- Record concrete resident-memory budgets and baseline measurements in `openspec/research/`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `benchmarks`: adds multi-document and large-file resident memory measurement.

## Impact

- New memory harness under `bench/` using `nishiki-alloc-count`.
- Targeted layout refinements in `crates/nishiki-core/` and `crates/nishiki-render/` if profiling
  justifies them, keeping `unsafe_code = "deny"` and Callgrind at or below 1.000.
