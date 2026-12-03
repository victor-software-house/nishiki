---
nishiki: patch
---

Move all 48 rule-engine language table generators into `codegen/` in Rust and compact generated grammar tables:

- Generate every rule-engine `scope.rs`, `grammar.rs`, word table, and companion table in Rust from committed Shiki grammars and Oniguruma fact files.
- Compact generated rule and pattern tables while keeping 100% Shiki oracle parity across all 48 languages.
- Remove the legacy Bun rule-grammar scripts and JSON pattern/start snapshots.
