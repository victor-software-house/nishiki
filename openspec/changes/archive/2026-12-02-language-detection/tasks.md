# Tasks

## 1. Crate scaffold and deterministic signals

- [x] 1.1 Create `crates/nishiki-detect/` depending only on `nishiki-core` (`SyntaxIdentity`),
  with `AGENTS.md`, `README.md`, `wasm32-unknown-unknown` check, and `check:tree` assertion that
  no compiled lexer or regex crate enters its dependency tree.
  → verify: `verify`, `check:tree`, and `cargo check -p nishiki-detect --target wasm32-unknown-unknown` pass.
  - 2026-12-01 (UTC): merged in [PR #145][pr145] ([`1dba9ddc`][c-1dba9ddc]); scaffolded
    `crates/nishiki-detect/` depending only on `nishiki-core`, with `AGENTS.md`, `README.md` +
    `ReadmeDoctests`, licences, `check:tree`, `check:package`, `check:features`, and `check:wasm`.
- [x] 1.2 Implement exact filename, compound-extension, and Shiki alias resolution.
  → verify: every extension and filename in Shiki's language list resolves in a unit test with 0
  allocations.
  - 2026-12-01 (UTC): merged in [PR #145][pr145] ([`1dba9ddc`][c-1dba9ddc]); recorded all 242
    Shiki languages in `oracle/facts/shiki-languages.json`, generated
    `crates/nishiki-detect/src/shiki_table.rs` via `codegen/src/detect.rs`, and added exact
    filename, compound-extension, and extension lookup with 0-allocation unit tests.
- [x] 1.3 Implement shebang, editor modeline, and shell command / here-document filename
  extraction.
  → verify: unit tests cover `env -S`, Vim/Emacs/Kate modelines, and `cat >`/`tee`/`head` shell
  sessions.
  - 2026-12-01 (UTC): merged in [PR #145][pr145] ([`1dba9ddc`][c-1dba9ddc]); implemented
    `shebang.rs`, `modeline.rs`, and `shell.rs` with zero-allocation unit tests covering `env -S`,
    versioned interpreters, Vim/Emacs/Kate modelines, and shell redirections.

## 2. Zero-allocation content classifier and streaming prefix gating

- [x] 2.1 Implement the single-pass `<= 4 KiB` quantized `int8` FNV-1a linear classifier for
  content with comment-header skipping, scoped `detect_in`, and calibrated confidence + margin
  output.
  → verify: `nishiki-alloc-count` confirms 0 heap allocations per call, 4 KiB scoring stays under
  25 us, and comment-header prefixes of CSS, SQL, and Go do not misclassify with high margin.
  - 2026-12-01 (UTC): merged in [PR #146][pr146] ([`b3715fe5`][c-b3715fe5]); trained repo-disjoint
    quantized `int8` FNV-1a sparse model (`oracle/train-detect.ts` ->
    `oracle/facts/detect-model.json`, `73.6 KiB`, 72 languages + `plaintext`), generated
    `crates/nishiki-detect/src/model.rs` via `codegen/src/detect_model.rs`, and implemented
    `crates/nishiki-detect/src/content.rs` with comment-header skipping, `detect_content_in`, and
    0-allocation unit tests.
- [x] 2.2 Record held-out repo-disjoint accuracy (full, medium, short, plain, and untagged fence
  prefix lock-in) in `openspec/research/` and re-export behind the `detect` feature on
  `crates/nishiki/`.
  → verify: `verify`, `check:features`, and `check:size` pass.
  - 2026-12-01 (UTC): merged in [PR #148][pr148] ([`e18c0305`][c-e18c0305]); recorded held-out
    repo-disjoint metrics in [2026-12-01-language-detection.md][research], wired `nishiki-detect`
    behind the additive `detect` feature on `crates/nishiki/`, updated `Cargo.toml`,
    `.ctl/ver.yaml`, `check:features`, and added `.changeset/nishiki-detect.md`.

[c-1dba9ddc]: https://github.com/victor-software-house/nishiki/commit/1dba9ddc
[c-b3715fe5]: https://github.com/victor-software-house/nishiki/commit/b3715fe5
[c-e18c0305]: https://github.com/victor-software-house/nishiki/commit/e18c0305
[pr145]: https://github.com/victor-software-house/nishiki/pull/145
[pr146]: https://github.com/victor-software-house/nishiki/pull/146
[pr148]: https://github.com/victor-software-house/nishiki/pull/148
[research]: ../../../research/2026-12-01-language-detection.md
