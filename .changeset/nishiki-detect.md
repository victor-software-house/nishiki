---
nishiki: minor
---

Add the `nishiki-detect` zero-allocation language detection crate behind the additive `detect` feature on `nishiki`.
It resolves all 242 Shiki languages from filenames, compound extensions, shebangs, editor modelines, shell commands, and a `<= 4 KiB` quantized `int8` content classifier.
