---
nishiki: patch
---

Speed up HTML rendering by removing duplicate per-run `StackCache` lookups and skipping hook attribute splicing when no hooks are attached.
Add a clean-span fast path to `escape_html_text_into` and reuse cached highlighter styles on cold renderer misses.
