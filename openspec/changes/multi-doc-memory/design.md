# Design

## Context

Each live `Document<S>` owns a `Highlighter<S>` (with its `Arena` and `Scratch`), a `Theme`, line
`Entry` metadata, and a token buffer.
When an application renders 50 streamed code blocks in one conversation, idle per-document
overhead multiplies by 50.

## 1. Measurement Scenarios

A benchmark binary in `bench/` measures live bytes, total allocations, and peak memory using
`nishiki-alloc-count`:

1. **50 concurrent streamed code blocks:** 50 `Document` instances across mixed languages (Rust,
   TypeScript, Python, Go, JSON, Markdown), each streamed to completion and styled with
   `nishiki-render`.
2. **100,000-line single file:** one large `Document` lexed and edited in place, tracking `Entry`
   array bytes, `tokens` bytes, garbage compaction cycles, and `Arena` growth.

## 2. Candidate Layout Cuts (Applied Only If Measured)

- Share `Theme` cheaply (`Arc` or lightweight handle) across multiple `Document` instances so 50
  documents do not clone 50 theme tries.
- Shrink unused `Scratch` buffers or lazily allocate language-specific scratch only for active
  languages (building on `crates/nishiki-core/`'s `HandOffScratch` pattern).
- Verify `Entry` and `Token` byte widths with `-Zprint-type-sizes` and keep `const` size pins.
