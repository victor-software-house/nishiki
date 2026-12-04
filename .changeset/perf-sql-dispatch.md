---
nishiki: patch
---

Speed up SQL lexing by dispatching root patterns on the current byte and sharing one lowercased word scan across keyword, type, and function matchers.
