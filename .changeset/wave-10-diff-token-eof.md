---
"nishiki": patch!
---

Split `DiffLine::missing_newline` into `old_missing_newline` and `new_missing_newline` so whitespace-insensitive comparisons preserve exact EOF newline state on both sides during hunk application and reversal, and add `#![no_std]` syntax-token-aware intraline highlighting (`compute_intraline_with_tokens`, `apply_intraline_with_tokens`).
