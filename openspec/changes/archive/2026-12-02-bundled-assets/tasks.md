# Tasks

Each slice builds on [sans-io-renderers][render] and [language-detection][detect].

## 1. Pre-baked themes (`nishiki-themes`)

- [x] 1.1 Extend `codegen/` to bake 65+ audited permissive Shiki themes into static Rust tables
  under `crates/nishiki-themes/` with zero runtime `serde_json` dependency.
  → verify: `check:tree` confirms no `serde_json` dependency, every theme matches `Theme::from_json`
  color-for-color, and `THIRD-PARTY-NOTICES.md` lists every license.
  - 2026-12-02 (UTC): audited all 65 Shiki themes in `oracle/theme-licences.ts` (64 permissive: 59
    MIT and 5 Apache-2.0; GPL-3.0 `aurora-x` excluded per Invariant 2).
    Generated `oracle/facts/shiki-themes.json` and baked static `.rodata` trie tables via
    `codegen/src/themes.rs` into `crates/nishiki-themes/` with zero `serde_json` dependency.
    Added all 27 theme origin notices to `THIRD-PARTY-NOTICES.md` and parity tests in
    `tests/it/themes.rs`.
- [x] 1.2 Add `nishiki_themes::by_name`, named constants, and the additive `themes` feature on
  `crates/nishiki/`.
  → verify: `verify`, `check:features`, and `check:size` pass.
  - 2026-12-02 (UTC): exposed 64 named `pub static` theme handles, `NAMES`, and zero-allocation
    `by_name` in `nishiki-themes`, re-exported as `nishiki::themes` behind `themes`.
    Wired `check:tree`, `check:package`, `check:layout`, `check:wasm`, `check:features`, and
    `.ctl/ver.yaml`.

## 2. Compressed long-tail grammars (`nishiki-grammars`)

- [x] 2.1 Add `crates/nishiki-grammars/` bundling ~170 license-audited long-tail TextMate
  grammars behind additive features, verified at 100% Shiki fidelity.
  → verify: license audit passes, fidelity tests report 0 diffs across all bundled grammars, and
  `check:size` stays within budget.
  - 2026-12-02 (UTC): audited all 169 long-tail Shiki languages in `oracle/long-tail-licences.ts`
    (153 permissive bundled; 8 copyleft and 7 unlicensed excluded per Invariant 2).
    Generated `oracle/facts/shiki-grammars.bin` and compiled 213 unique grammars via
    `codegen/src/grammars.rs` into feature-grouped LZ-compressed bundles under
    `crates/nishiki-grammars/src/data/`.
    Added 134 new origin notices to `THIRD-PARTY-NOTICES.md`, re-exported as `nishiki::grammars`,
    and verified 100% Shiki fidelity in `tests/it/grammars.rs`.

## 3. Multi-crate release candidate `0.2.0-rc.1`

- [x] 3.1 Confirm sparse-index idempotent retry behavior for multi-crate publishing and cut
  `0.2.0-rc.1`.
  → verify: clean downstream consumers compile against `0.2.0-rc.1` across all published crates.
  - 2026-12-02 (UTC): merged [PR #151][pr151], [PR #152][pr152], [PR #154][pr154], and
    Version [PR #120][pr120] ([`d78d09ee`][c-d78d09ee]).
    Verified sparse-index idempotent resume across 3 `verctl release bootstrap` passes under
    crates.io's 5-crate `publish-new` burst limit, registered trusted publishing (`release.yml`) on
    all 8 crates, published [v0.2.0-rc.1][rel-rc1], confirmed `docs.rs` `doc_status: true` on 8/8
    crates, and verified a clean consumer compiling with `all`, `html`, `ansi`, `detect`, `themes`,
    and `grammars`.

[c-d78d09ee]: https://github.com/victor-software-house/nishiki/commit/d78d09ee
[detect]: ../2026-12-02-language-detection/proposal.md
[pr120]: https://github.com/victor-software-house/nishiki/pull/120
[pr151]: https://github.com/victor-software-house/nishiki/pull/151
[pr152]: https://github.com/victor-software-house/nishiki/pull/152
[pr154]: https://github.com/victor-software-house/nishiki/pull/154
[rel-rc1]: https://github.com/victor-software-house/nishiki/releases/tag/v0.2.0-rc.1
[render]: ../2026-12-01-sans-io-renderers/proposal.md
