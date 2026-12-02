# Proposal

## Motivation

Core `nishiki` bundles no themes or long-tail grammars so callers keep dependencies minimal.
Many applications still want ready-to-use themes and the full long tail of languages out of the
box, without shipping JSON parsers or parsing theme files on every startup.

## Changes

- Add `crates/nishiki-themes/` bundling 65+ permissive Shiki themes pre-baked at codegen time as
  static Rust tables, requiring zero runtime JSON parsing and zero `serde_json` dependency.
- Add `crates/nishiki-grammars/` bundling ~170 permissive long-tail TextMate grammars in compact
  compressed form loaded through `nishiki-textmate`.
- Expose both crates behind additive `themes` and `grammars` features on `crates/nishiki/`.
- Enforce sparse-index idempotence in multi-crate release publishing so partial `0.2.0-rc.*`
  releases resume cleanly after registry rate limits.

## Capabilities

### New Capabilities

- `bundled-themes`: zero-parse pre-baked permissive themes matching Shiki color resolution.
- `bundled-grammars`: opt-in compressed permissive long-tail grammars for `nishiki-textmate`.

### Modified Capabilities

None.

## Impact

- New published crates `crates/nishiki-themes/` and `crates/nishiki-grammars/`.
- Every bundled asset carries an audited permissive license recorded in `THIRD-PARTY-NOTICES.md`.
- Ships with `0.2.0-rc.2`.
