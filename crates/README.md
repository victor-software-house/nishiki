# crates

Workspace crates of nishiki.

- [`nishiki/`](nishiki/README.md): public facade crate re-exporting core types, compiled languages, and optional TextMate grammar APIs.
- [`nishiki-core/`](nishiki-core/README.md): core types, arena, themes, limits, streaming documents, and lexer primitives.
- [`nishiki-detect/`](nishiki-detect/README.md): zero-allocation language detection from filenames, shebangs, modelines, shell commands, and content.
- [`nishiki-diff/`](nishiki-diff/README.md): line and intraline diff engine and unified patch parser.
- [`nishiki-grammars/`](nishiki-grammars/README.md): 153 bundled permissive long-tail `TextMate` grammars in compact compressed form.
- [`nishiki-langs/`](nishiki-langs/README.md): all 73 compiled language lexers and the shared rule engine.
- [`nishiki-render/`](nishiki-render/README.md): sans-IO HTML and ANSI renderers built on `nishiki-core` and `memchr`.
- [`nishiki-sdk-wasm/`](nishiki-sdk-wasm/README.md): lean zero-copy WebAssembly SDK bridge with flat `u32` buffers.
- [`nishiki-textmate/`](nishiki-textmate/README.md): standalone `TextMate` grammar compiler, regex engine, linker, and tokenizer.
- [`nishiki-themes/`](nishiki-themes/README.md): pre-baked permissive Shiki themes with zero runtime JSON parsing.
- [`nishiki-alloc-count/`](nishiki-alloc-count/): unpublished thread-local allocation counter used by tests and benchmarks.
