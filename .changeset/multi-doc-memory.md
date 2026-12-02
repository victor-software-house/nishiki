---
nishiki: patch
---

Add `Document::shrink_to_fit` and reduce multi-document and large-file resident memory:

- Pack `Entry` to 32 bytes and `Arena`'s child cache to 768 bytes.
- Box the remaining 16 rule-engine and shell scratch fields and make `shell::Scratch::pushes` lazy.
- Release transient scratch and trim buffers explicitly via `Document::shrink_to_fit`.
