---
nishiki: patch!
---

Add the diff engine, zero-copy WebAssembly SDK, and CUE lexer:

- Add `nishiki-diff` with Histogram, Patience, and Myers algorithms, git-compatible indent sliding, intraline spans, moved-block detection, and strict unified patch parsing.
- Add the zero-copy `nishiki-sdk-wasm` crate and the in-repository `@victor-software-house/nishiki` and `@victor-software-house/diffs` TypeScript packages.
- Add first-class compiled `Language::Cue` support (`lang-cue`) and `nishiki-detect` coverage for 19 daily and weekly languages.
