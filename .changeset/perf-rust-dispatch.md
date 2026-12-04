---
nishiki: patch
---

Speed up the Rust lexer with single-pass identifier scanning and direct per-context word dispatch.
Rust lexing uses 29% fewer instructions with unchanged tokens and allocations.
