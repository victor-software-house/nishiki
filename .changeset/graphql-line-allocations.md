---
nishiki: patch
---

The GraphQL lexer allocates nothing per line: it reuses the buffer that contains the open rules from the line before.
