## Purpose

Extends `benchmarks` with resident-memory measurement for concurrent streamed documents and
large files.

## ADDED Requirements

### Requirement: Benchmarks measure concurrent-document and large-file memory

The benchmark workspace SHALL measure live and peak allocated bytes for 50 concurrent streamed
`Document` instances and for a 100,000-line file using `nishiki-alloc-count`.

#### Scenario: Running the multi-document memory probe

- **WHEN** the memory probe streams 50 mixed-language documents and styles them
- **THEN** it reports exact live bytes, peak bytes, and allocation counts per document
