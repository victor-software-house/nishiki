# Tasks

Each slice builds on [sans-io-renderers][render] and [language-detection][detect].

## 1. Pre-baked themes (`nishiki-themes`)

- [ ] 1.1 Extend `codegen/` to bake 65+ audited permissive Shiki themes into static Rust tables
  under `crates/nishiki-themes/` with zero runtime `serde_json` dependency.
  → verify: `check:tree` confirms no `serde_json` dependency, every theme matches `Theme::from_json`
  color-for-color, and `THIRD-PARTY-NOTICES.md` lists every license.
- [ ] 1.2 Add `nishiki_themes::by_name`, named constants, and the additive `themes` feature on
  `crates/nishiki/`.
  → verify: `verify`, `check:features`, and `check:size` pass.

## 2. Compressed long-tail grammars (`nishiki-grammars`)

- [ ] 2.1 Add `crates/nishiki-grammars/` bundling ~170 license-audited long-tail TextMate
  grammars behind additive features, verified at 100% Shiki fidelity.
  → verify: license audit passes, fidelity tests report 0 diffs across all bundled grammars, and
  `check:size` stays within budget.

## 3. Multi-crate release candidate `0.2.0-rc.2`

- [ ] 3.1 Confirm sparse-index idempotent retry behavior for multi-crate publishing and cut
  `0.2.0-rc.2`.
  → verify: clean downstream consumers compile against `0.2.0-rc.2` across all published crates.

[render]: ../archive/2026-12-01-sans-io-renderers/proposal.md
[detect]: ../archive/2026-12-02-language-detection/proposal.md
