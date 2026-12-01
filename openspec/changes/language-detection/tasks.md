# Tasks

## 1. Crate scaffold and deterministic signals

- [ ] 1.1 Create `crates/nishiki-detect/` depending only on `nishiki-core` (`SyntaxIdentity`),
  with `AGENTS.md`, `README.md`, `wasm32-unknown-unknown` check, and `check:tree` assertion that
  no compiled lexer or regex crate enters its dependency tree.
  → verify: `verify`, `check:tree`, and `cargo check -p nishiki-detect --target wasm32-unknown-unknown` pass.
- [ ] 1.2 Implement exact filename, compound-extension, and Shiki alias resolution.
  → verify: every extension and filename in Shiki's language list resolves in a unit test with 0
  allocations.
- [ ] 1.3 Implement shebang, editor modeline, and shell command / here-document filename
  extraction.
  → verify: unit tests cover `env -S`, Vim/Emacs/Kate modelines, and `cat >`/`tee`/`head` shell
  sessions.

## 2. Zero-allocation content classifier and streaming prefix gating

- [ ] 2.1 Implement the single-pass `<= 4 KiB` quantized `int8` FNV-1a linear classifier for
  content with comment-header skipping, scoped `detect_in`, and calibrated confidence + margin
  output.
  → verify: `nishiki-alloc-count` confirms 0 heap allocations per call, 4 KiB scoring stays under
  25 us, and comment-header prefixes of CSS, SQL, and Go do not misclassify with high margin.
- [ ] 2.2 Record held-out repo-disjoint accuracy (full, medium, short, plain, and untagged fence
  prefix lock-in) in `openspec/research/` and re-export behind the `detect` feature on
  `crates/nishiki/`.
  → verify: `verify`, `check:features`, and `check:size` pass.
