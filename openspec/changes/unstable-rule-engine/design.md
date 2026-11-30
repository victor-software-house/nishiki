# Design

This change makes the rule engine public under `--cfg nishiki_unstable`, so a caller can run a grammar of their own on it.
[The proposal][proposal] links the four changes split from `rust-codegen` with it.

## 1. `nishiki::unstable`

The rule engine becomes public under a cfg, as tokio does with `tokio_unstable`:

- Cargo features unify across a dependency graph, so a cfg is the opt-in.
  In [tokio's docs][tokio-unstable-docs], the flag is how a caller opts in to APIs that may break semver.
- `nishiki::unstable` compiles only with `--cfg nishiki_unstable`.
  It contains the rule engine's `Grammar` trait and every type its signatures name, such as `Act`, `CarriedState` and `Lexer`.
  `RuleSyntax<G>` runs such a grammar in a `Highlighter` (section 2).
  `unstable::codegen` is part of `rule-table-codegen` task 1.1, not of this change.
- Its module docs state that it is exempt from semver and may change in any patch release.
  `AGENTS.md` "Releases" gains the rule: items under `nishiki::unstable` never force a minor.
- `[workspace.lints.rust] unexpected_cfgs = { level = "deny", check-cfg = ["cfg(nishiki_unstable)"] }`, as in [tokio's workspace manifest][tokio-check-cfg].
  tokio warns; nishiki denies every lint it sets.
- `[package.metadata.docs.rs]` adds `rustc-args = ["--cfg", "nishiki_unstable"]` and the same cfg to `rustdoc-args`, as in [tokio's manifest][tokio-docs-rs].
  Unlike tokio's, the rustdoc args leave out `--cfg docsrs`, because docs.rs sets it.
  They keep `--cap-lints warn`, which `check:docs` requires.
- The module's own `#[cfg(nishiki_unstable)]` gives docs.rs the badge.
  The crate root turns on `doc_cfg` under `docsrs`, which shows each item's cfg.
  tokio writes `#[cfg_attr(docsrs, doc(cfg(tokio_unstable)))]` on each item, in its [`cfg_unstable_metrics!`][tokio-cfg-macro].
- The semver check runs without the cfg, as [tokio's semver job][tokio-semver] does.
- `check:unstable`, in `verify`, lints every target with the cfg and runs the module's doctests.
  It builds in `target/unstable`, so the cfg's builds do not replace those of `lint`.
  The full suite runs once, in `test`, without the cfg.

The rule engine's items stay in `src/rules.rs`, `src/arena.rs` and `src/scope.rs`, and `src/unstable.rs` re-exports them.
A `pub(crate)` item cannot be re-exported as `pub`.
So each item is `pub`, with an expectation for the lint that fires without the cfg:

```rust
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub trait Grammar: Sized + Copy + Debug + 'static {
```

A declarative macro could switch each item between `pub` and `pub(crate)` instead.
rustfmt does not format inside a macro's body, and the `Grammar` trait alone is about 300 lines.

Making `Lexer` public has two more effects under the cfg:

- An inherent `impl` block on `Lexer` bounded by a crate-private trait, such as CSS's `CssLike`, trips `private_bounds`.
  Each of the 18 such blocks carries `#[cfg_attr(nishiki_unstable, expect(private_bounds, reason = "…"))]`.
  The bound and the methods stay crate-private.
- A public item's docs may not link to a crate-private item (`rustdoc::private_intra_doc_links`).
  The docs of the exported items name such items in plain code spans instead.

## 2. `RuleSyntax<G>`

`RuleSyntax<G>` is the `Syntax` of a highlighter that runs grammar `G` on the rule engine.
`Highlighter::<RuleSyntax<G>>::for_rules` makes one.

The rule engine keeps per-line buffers, `rules::Scratch<G>`, for each grammar.
A language finds its buffers in a field of the highlighter's scratch, through a function that picks the field.
A caller's grammar has no field there, so its buffers need another home:

- `Sealed` gains an associated type, `Buffers`, and `Highlighter<S>` contains one beside its store.
  - `RuleSyntax<G>` sets it to `rules::Scratch<G>`.
  - `Language` and `Grammar` set it to `()`, so their highlighters keep their size.
- `lex_line` hands the buffers to the syntax's lexer, beside the context.
- `rules::lex_with` takes the buffers directly, and leaves `rules::lex` and the hand lexers' path unchanged.

Two other homes were rejected:

- A `Box<dyn Any>` slot in the scratch needs a downcast on every line.
  A failed downcast needs a fallback that the crate's no-panic rule leaves no good form for.
- A store generic over the syntax would compile its methods once per syntax.
  The store's methods stay compiled once.

`RuleSyntax<G>`'s lexer is generic over `G`, so it compiles in the caller's crate.
That fits a grammar the caller brings.
A `Language`'s lexer stays compiled in nishiki.

A crate outside nishiki cannot write a `Grammar` yet, because it cannot make a `Scope`.
`unstable::codegen`, in `rule-table-codegen` task 1.1, brings that with the tables a grammar needs.
Until then, the crate's own test defines a grammar and runs it through `RuleSyntax`.

### 2.1 The cost of the generic impl

`impl<G: Grammar> Sealed for RuleSyntax<G>` is a generic trait impl.
rustc counts each item of a trait impl as reachable and walks its generic body.
So it exports what that body reaches, `Arena::child` and `Arena::push` among them.
An exported function in a library is not local to it, so every call in the crate loads its address from the GOT.

Measured at one codegen unit, with valgrind 3.27.1:

| Build | Direct calls to `child` | Direct calls to `push` | GOT calls |
|:--|--:|--:|--:|
| Before `RuleSyntax` | 550 | 196 | 25,257 |
| With `RuleSyntax` compiled | 0 | 0 | 26,450 |

The lexing pass rose 0.4–0.65% in JSON, JSONC, JSON Lines and HCL, which lex many short lines.
The rise sat in functions the change did not touch, around their calls to the arena:

| Language | Function | Before | After |
|:--|:--|--:|--:|
| JSON | `json::Lexer::begin` | 1,359,032 | 1,401,176 |
| JSON | `Language as Sealed::line` | 333,697 | 345,831 |
| HCL | `hcl::Lexer::tok_at` | 558,124 | 585,469 |
| HCL | `hcl::Lexer::tok` | 413,406 | 437,724 |

`rules::syntax` and `rules::lex_with` therefore compile only with the cfg and in their test ([#727][pr727]).
The build without the cfg, which Callgrind gates, makes the same calls as before.

A build with the cfg still pays the GOT calls in every language: up to 0.65% in the lexing pass, as measured on [#724][pr724].
nishiki accepts that cost.
Only a caller who opts in to the semver-exempt cfg builds it.

No code shape on stable rustc removes it without moving the build without the cfg ([research note][exports-note]).
rustc emits a plain `R_X86_64_GOTPCREL` for each call to an exported function, and the linker cannot make that call direct.
Two nightly flags fix it, `-Zrelax-elf-relocations=yes` and `-Zdefault-visibility=hidden`.
Task 1.3 waits for stable rustc to do either by default.

[exports-note]: ../../research/2026-11-10-rule-syntax-exports.md
[pr724]: https://github.com/victor-software-house/nishiki-archive/pull/724
[pr727]: https://github.com/victor-software-house/nishiki-archive/pull/727
[proposal]: proposal.md
[tokio-cfg-macro]: https://github.com/tokio-rs/tokio/blob/d6102c7e0a97b939c23d056122490faf777d2875/tokio/src/macros/cfg.rs#L278-L286
[tokio-check-cfg]: https://github.com/tokio-rs/tokio/blob/d6102c7e0a97b939c23d056122490faf777d2875/Cargo.toml#L28-L38
[tokio-docs-rs]: https://github.com/tokio-rs/tokio/blob/d6102c7e0a97b939c23d056122490faf777d2875/tokio/Cargo.toml#L179-L185
[tokio-semver]: https://github.com/tokio-rs/tokio/blob/d6102c7e0a97b939c23d056122490faf777d2875/.github/workflows/ci.yml#L504-L518
[tokio-unstable-docs]: https://github.com/tokio-rs/tokio/blob/d6102c7e0a97b939c23d056122490faf777d2875/tokio/src/lib.rs#L352-L374
