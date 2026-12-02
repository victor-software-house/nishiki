//! nishiki, a syntax highlighting engine written from scratch.
//!
//! nishiki splits each line of source into tokens.
//! Every token gets the scope stack Shiki gives it,
//! so a theme in Shiki's format colours the result as Shiki would.
//!
//! # Quick start
//!
//! ```sh
//! cargo add nishiki
//! ```
//!
//! A [`Highlighter`] lexes one [`Language`], one line at a time.
//! For each line, [`Highlighter::line`] gives:
//!
//! - [`Token`]s, each with the byte offset where it ends and its scope stack;
//! - a [`State`]: where the lexer stands after the line, which the next line
//!   starts from.
//!
//! Because the state passes from line to line:
//!
//! - an editor can re-highlight from any line;
//! - a streamed reply can be highlighted as it arrives.
//!
//! ```
//! use nishiki::{Highlighter, Language, State};
//!
//! let mut highlighter = Highlighter::new(Language::Rust);
//! let mut state = State::default();
//! let mut tokens = Vec::new();
//! let line = "let x = 42;";
//! let report = highlighter.line(line, &mut state, &mut tokens);
//! assert!(report.is_complete());
//!
//! let mut start = 0;
//! let mut innermost = Vec::new();
//! for token in &tokens {
//!     let scope = highlighter.scopes(token.stack()).next();
//!     innermost.push((&line[start..token.end()], scope.unwrap_or_default()));
//!     start = token.end();
//! }
//! assert_eq!(
//!     innermost,
//!     [
//!         ("let", "storage.type.rust"),
//!         (" ", "source.rust"),
//!         ("x", "variable.other.rust"),
//!         (" ", "source.rust"),
//!         ("=", "keyword.operator.assignment.equal.rust"),
//!         (" ", "source.rust"),
//!         ("42", "constant.numeric.decimal.rust"),
//!         (";", "punctuation.semi.rust"),
//!     ]
//! );
//! ```
//!
//! [`Highlighter::scopes`] lists a stack innermost first,
//! the order theme rules match it in.
//!
//! # Themes
//!
//! A [`Theme`] is a `TextMate` theme in Shiki's format.
//! [`Theme::style`] gives a scope stack the [`Style`] Shiki would:
//! its colours and font style.
//!
//! | Constructor | Feature | Takes |
//! |:--|:--|:--|
//! | [`Theme::from_json`] | `json` | A theme file, as `@shikijs/themes` ships it. |
//! | [`Theme::new`] | none | The rules as values, in a [`ThemeSource`]. |
//!
//! Without `json` and the `textmate` tier, nishiki depends on `memchr` alone.
//!
//! ```
//! use nishiki::{Highlighter, Language, RuleScope, State, Theme, ThemeRule, ThemeSource};
//!
//! let theme = Theme::new(ThemeSource::new().with_rules(vec![
//!     ThemeRule::new()
//!         .with_scope(RuleScope::Selectors("storage.type".into()))
//!         .with_foreground("#f97583"),
//! ]));
//! let mut highlighter = Highlighter::new(Language::Rust);
//! let mut tokens = Vec::new();
//! let _ = highlighter.line("let x = 42;", &mut State::default(), &mut tokens);
//! let style = highlighter.style(&theme, tokens[0].stack());
//! assert_eq!(style.foreground.to_string(), "#F97583");
//! ```
//!
//! A theme colour that is not hex, such as a CSS variable, sets no colour.
//! Shiki passes it through.
//!
//! # Streaming
//!
//! A [`Document`] highlights text as it arrives, such as a model's reply or a
//! file a tool writes.
//!
//! - [`Document::push`] and [`Document::push_str`] append a delta, which may
//!   end mid-line or inside a UTF-8 character.
//! - [`Document::lex`] lexes what changed, through a line or to the end.
//! - [`Document::take_changes`] gives the lines to draw again.
//! - [`DocumentLine::styled`] gives each token's end and style, under the
//!   document's theme. [`Document::set_theme`] switches the theme.
//! - A completed line is lexed once. Only the last line, still being written,
//!   is lexed again on each delta.
//!
//! A later line never changes an earlier one, so a completed line is final.
//! The last line is [`Freshness::Provisional`] until [`Document::finish`].
//! Its last token can still change, as `in` becomes `int`. Showing the bytes
//! from its `stable` offset in the default colour avoids most flicker.
//!
//! ```
//! use nishiki::{Document, Freshness, Language, Theme, ThemeSource, Until};
//!
//! let mut document = Document::new(Language::Rust, Theme::new(ThemeSource::default()));
//! let mut redrawn = Vec::new();
//! for delta in ["let x", " = 4", "2;\nfn m", "ain() {}"] {
//!     document.push_str(delta);
//!     document.lex(Until::End);
//!     if let Some(changes) = document.take_changes() {
//!         redrawn.extend(changes.start..changes.new_end);
//!     }
//! }
//! assert_eq!(redrawn, [0, 0, 0, 1, 1]);
//! assert_eq!(
//!     document.line(0).map(|line| line.freshness()),
//!     Some(Freshness::Exact)
//! );
//! assert!(matches!(
//!     document.line(1).map(|line| line.freshness()),
//!     Some(Freshness::Provisional { .. })
//! ));
//!
//! document.finish();
//! document.lex(Until::End);
//! assert_eq!(
//!     document.line(1).map(|line| line.freshness()),
//!     Some(Freshness::Exact)
//! );
//! if let Some(line) = document.line(1) {
//!     let ends: Vec<usize> = line.styled().map(|(end, _style)| end).collect();
//!     assert_eq!(ends.last(), Some(&"fn main() {}".len()));
//! }
//! ```
//!
//! # Any language
//!
//! With the `textmate` feature, nishiki highlights any `TextMate` grammar you
//! bring, on its own `TextMate` engine.
//! The crate bundles no grammar.
//!
//! - [`Grammar::from_json`] compiles a grammar in the JSON form Shiki and VS
//!   Code use, such as a file of Shiki's `tm-grammars` package.
//! - [`Grammars`] contains the grammars an include can name.
//! - [`Highlighter::for_grammar`] links a grammar with a set into a
//!   `Highlighter<Grammar>`. Its [`line`](Highlighter::line),
//!   [`scopes`](Highlighter::scopes) and [`style`](Highlighter::style) work as
//!   they do for a [`Language`].
//!
//! ```
//! # #[cfg(feature = "textmate")]
//! # fn main() -> Result<(), nishiki::GrammarError> {
//! use nishiki::{Grammar, Grammars, Highlighter, State};
//!
//! let grammar = Grammar::from_json(
//!     r#"{
//!         "scopeName": "source.demo",
//!         "patterns": [{ "match": "\\b(let|fn)\\b", "name": "keyword.demo" }]
//!     }"#,
//! )?;
//! let mut highlighter = Highlighter::for_grammar(grammar, &Grammars::new())?;
//! let mut tokens = Vec::new();
//! let _ = highlighter.line("let x", &mut State::default(), &mut tokens);
//! let scopes: Vec<&str> = highlighter.scopes(tokens[0].stack()).collect();
//! assert_eq!(scopes, ["keyword.demo", "source.demo"]);
//! # Ok(())
//! # }
//! # #[cfg(not(feature = "textmate"))]
//! # fn main() {}
//! ```
//!
//! An include of another whole grammar resolves when the highlighter is
//! built.
//! It goes to a language named with [`Grammars::hand_off`], to a grammar in
//! the set, or to a language nishiki lexes by hand.
//! [`Grammars`] gives the order.
//!
//! A build script can compile a grammar ahead of time, so the crate parses no
//! JSON at run time:
//!
//! 1. List nishiki with the `textmate` feature under `[build-dependencies]` as
//!    well as `[dependencies]`.
//! 2. In `build.rs`, write `Grammar::from_json(&json)?.to_bytes()` to a file in
//!    `OUT_DIR`, such as `demo.grammar`. Print `cargo::rerun-if-changed` for
//!    the JSON file.
//! 3. In the crate, load the file with [`Grammar::from_bytes`] and
//!    `include_bytes!(concat!(env!("OUT_DIR"), "/demo.grammar"))`.
//!
//! The bytes name their format version.
//! Bytes from another version fail to load with a [`GrammarError`], as do
//! bytes that are cut short or crafted.
//!
//! With the `format` feature, the build script can instead write
//! `Grammar::to_rust`, a Rust file that contains the grammar in a `static`.
//! The crate includes it in a module with `include!` and uses its `GRAMMAR`.
//! Loading it takes no work at run time.
//! A nishiki with another token format fails to compile the file.
//! [Cargo features](#cargo-features) lists what each feature adds.
//!
//! ```
//! # #[cfg(feature = "textmate")]
//! # fn main() -> Result<(), nishiki::GrammarError> {
//! use nishiki::Grammar;
//!
//! let json = r#"{ "scopeName": "source.demo", "patterns": [] }"#;
//! let bytes = Grammar::from_json(json)?.to_bytes();
//! let grammar = Grammar::from_bytes(&bytes)?;
//! assert_eq!(grammar.scope(), "source.demo");
//! assert!(Grammar::from_bytes(&bytes[..bytes.len() - 1]).is_err());
//! # Ok(())
//! # }
//! # #[cfg(not(feature = "textmate"))]
//! # fn main() {}
//! ```
//!
//! A grammar runs under the highlighter's [`Limits`], as every language does.
//! [`Highlighter::for_grammar_with_limits`] sets them.
//! The engine's fixed bounds are in the table under [Limits](#limits).
//!
//! Every distinct grammar, and every distinct link of a grammar with a set,
//! stays in memory until the process ends.
//! So a caller loads each grammar once and keeps the handle.
//! A service that loads grammars from untrusted input needs its own bound on
//! how many it loads.
//!
//! # Limits
//!
//! [`Limits`] bounds every line:
//!
//! - its length in bytes;
//! - the lexer steps it may take;
//! - the contexts open at once;
//! - the scope stacks and states a highlighter interns.
//!
//! How they behave:
//!
//! - Each limit can be set, raised, lowered or turned off.
//! - [`Limits::for_budget`] derives them from a memory budget and a per-line
//!   time budget.
//! - Limits count bytes and steps, never time. The same input and limits give
//!   the same tokens on every machine.
//! - Each line's [`LineReport`] names the limits it reached.
//!
//! ```
//! use nishiki::{Highlighter, Language, Limits};
//!
//! let limits = Limits::builder().depth(None).build();
//! let highlighter = Highlighter::new_with_limits(Language::Rust, limits);
//! assert_eq!(highlighter.limits().depth, None);
//! ```
//!
//! [`Limits`] also configures `TextMate` and per-language recursion bounds,
//! each overridable or disableable (`None`) through [`Limits::builder`]:
//!
//! | Field | Default | Bounds |
//! |:--|--:|:--|
//! | [`Limits::max_end_patterns`] | 32,767 | Dynamic back-referenced `end` and `while` patterns a `TextMate` highlighter interns. |
//! | [`Limits::max_regex_instructions`] | 40,000 | Bytecode instructions a `TextMate` pattern may compile to. |
//! | [`Limits::max_regex_calls`] | 256 | Subroutine calls nested in one `TextMate` match. |
//! | [`Limits::max_type_depth`] | 64 | Nested type, bracket, parenthesis, or retokenized-capture depth. |
//! | [`Limits::max_qualified_segments`] | 64 | Qualified-name, type-part, attribute-end, or comment-run segments. |
//! | [`Limits::max_loop_iterations`] | 64 | Matcher loop or zero-advance stall iterations. |
//!
//! # Cargo features
//!
//! Every language with a lexer of its own is on by default.
//! To build only some, turn off the default features
//! and name what you highlight:
//!
//! ```toml
//! [dependencies.nishiki]
//! version = "0.1"
//! default-features = false
//! features = ["lang-rust", "lang-markdown"]
//! ```
//!
//! - Each language is a `lang-*` feature, named on its [`Language`] variant.
//! - One module lexes TypeScript, JavaScript, JSX and TSX. Each of the four is
//!   its own feature, and a build pays for the copies it turns on.
//! - A language that embeds another turns it on:
//!   - `lang-graphql` turns on `lang-javascript`;
//!   - `lang-xml` turns on `lang-java`;
//!   - `lang-html` turns on `lang-css` and `lang-javascript`;
//!   - `lang-scss` turns on `lang-css`.
//! - [`Language::ALL`] and [`Language::from_name`] cover only the languages
//!   that are built.
//! - Nothing is downloaded at run time. Every language you turn on is in the
//!   binary. A grammar you bring through [`Grammar`] comes from your own JSON
//!   or bytes.
//! - `json` reads theme files with [`Theme::from_json`]. It is not the JSON
//!   language, which is `lang-json`.
//! - `html` adds the sans-IO HTML renderer (`HtmlRenderer`, `HtmlOptions`,
//!   `HtmlWrapper`, `HtmlStyleMode`, `HtmlHooks`, `NoHooks`).
//! - `ansi` adds the sans-IO ANSI terminal renderer (`AnsiRenderer`,
//!   `AnsiOptions`, `ColorDepth`, `SYNC_START`, `SYNC_END`).
//!
//! ## Tiers
//!
//! A tier turns on several languages at once.
//! Tiers overlap.
//!
//! | Feature | Languages |
//! |:--|:--|
//! | `all` (the default) | Every language |
//! | `config` | JSON, TOML, YAML, INI, Diff, Dockerfile, Makefile, XML |
//! | `web` | TypeScript, JavaScript, JSX, TSX, CSS, JSON, GraphQL, HTML, ERB, HTML (Derivative), SCSS, Less, PostCSS, Vue, Svelte, Astro, Blade |
//! | `systems` | Rust, C, C++, Objective-C, Objective-C++, Shell, Java, Kotlin, Go, Swift |
//! | `docs` | Markdown, LaTeX, TeX and `config` |
//!
//! The `textmate` feature builds nishiki's own `TextMate` engine and the
//! [grammar API](#any-language).
//! It turns on `json`.
//! No bundled language uses the engine now.
//! It is off by default and not in `all`.
//!
//! Two more features serve a build script that writes a grammar as Rust.
//! Both are off by default and not in `all`.
//!
//! | Feature | Gives | Turns on | Adds |
//! |:--|:--|:--|:--|
//! | `codegen` | `impl ToTokens for Grammar` | `textmate` | `proc-macro2`, `quote` |
//! | `format` | `Grammar::to_rust` | `codegen` | `prettyplease`, `syn` |
//!
//! A build script lists `format` under `[build-dependencies]` only.
//! The program that includes the Rust needs `textmate` alone.
//!
//! # Markdown fences
//!
//! [`Language::Markdown`] hands the code in its fences to the other lexers.
//!
//! - A fence is lexed as a supported language when its info string names it the
//!   way Shiki's Markdown grammar does.
//! - Any other fence is plain text, as in Shiki when only these languages are
//!   loaded. That includes `toml` and `kotlin`: Shiki's Markdown grammar has no
//!   rule that embeds them.
//! - A fence of a language whose feature is off is plain text, as in Shiki when
//!   that grammar is not loaded.
//! - YAML front matter is lexed as YAML.
//!
//! # Fidelity
//!
//! The scopes match Shiki's, quirks included.
//! Each [`Language`] variant lists the quirks of its language.

// docs.rs labels feature-gated items, such as `Theme::from_json`, with their
// feature.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(
    not(feature = "textmate"),
    doc = "",
    doc = "[`Grammar`]: crate#cargo-features",
    doc = "[`Grammar::from_json`]: crate#cargo-features",
    doc = "[`Grammar::from_bytes`]: crate#cargo-features",
    doc = "[`GrammarError`]: crate#cargo-features",
    doc = "[`Grammars`]: crate#cargo-features",
    doc = "[`Grammars::hand_off`]: crate#cargo-features",
    doc = "[`Highlighter::for_grammar`]: crate#cargo-features",
    doc = "[`Highlighter::for_grammar_with_limits`]: crate#cargo-features"
)]
#![cfg_attr(
    not(feature = "json"),
    doc = "",
    doc = "[`Theme::from_json`]: crate#cargo-features"
)]
#![cfg_attr(
    not(feature = "lang-markdown"),
    doc = "",
    doc = "[`Language::Markdown`]: crate#cargo-features"
)]

/// Counts allocations of library unit tests per thread.
#[cfg(test)]
#[global_allocator]
static ALLOCATOR: nishiki_alloc_count::CountingAllocator = nishiki_alloc_count::CountingAllocator;

#[cfg(all(test, feature = "_textmate", feature = "json"))]
use std::path::Path;

#[cfg(test)]
mod api_tests;
#[cfg(feature = "textmate")]
mod grammar;
#[cfg(all(feature = "_textmate", feature = "json"))]
#[cfg(test)]
mod textmate_tests;
#[cfg(all(nishiki_unstable, feature = "_rule-engine"))]
#[cfg_attr(docsrs, doc(cfg(nishiki_unstable)))]
pub mod unstable;

#[cfg(feature = "textmate")]
#[doc(inline)]
pub use grammar::{Grammar, GrammarError, GrammarErrorKind, Grammars};
#[doc(inline)]
pub use nishiki_core::{
    Budget, Changes, Color, ColorScheme, DocumentLine, EditError, FontStyle, Freshness, HandOff,
    HandOffTarget, Limit, Limits, LimitsBuilder, LineReport, ParseColorError, ReachedLimits,
    RuleScope, Scopes, Stability, Stack, State, Style, StyleDeltas, StyledTokens, Syntax,
    SyntaxIdentity, Tail, Theme, ThemeRule, ThemeSource, Token, Until, Work,
};
#[cfg(feature = "json")]
#[doc(inline)]
pub use nishiki_core::{ThemeError, ThemeErrorKind};
#[cfg(feature = "detect")]
#[cfg_attr(docsrs, doc(cfg(feature = "detect")))]
#[doc(inline)]
pub use nishiki_detect::{Detection, DetectionSource, Detector};
#[doc(inline)]
pub use nishiki_langs::{Document, Highlighter, Language, ParseLanguageError};
#[cfg(feature = "ansi")]
#[cfg_attr(docsrs, doc(cfg(feature = "ansi")))]
#[doc(inline)]
pub use nishiki_render::{
    AnsiBackground, AnsiOptions, AnsiOptionsBuilder, AnsiRenderer, ColorDepth, SYNC_END,
    SYNC_START, write_sync_frame_into,
};
#[cfg(any(feature = "html", feature = "ansi"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "html", feature = "ansi"))))]
#[doc(inline)]
pub use nishiki_render::{
    CoalescedRuns, DualStyleKey, Run, StackCache, StyleKey, coalesce_runs, for_each_run,
};
#[cfg(feature = "html")]
#[cfg_attr(docsrs, doc(cfg(feature = "html")))]
#[doc(inline)]
pub use nishiki_render::{
    HtmlHooks, HtmlOptions, HtmlOptionsBuilder, HtmlRenderer, HtmlStyleMode, HtmlWrapper, NoHooks,
};
/// The names that the tokens of `Grammar`'s `ToTokens` write.
#[cfg(feature = "textmate")]
#[doc(hidden)]
pub use nishiki_textmate::__private;

/// Repository root resolved from `NISHIKI_WORKSPACE_ROOT` (set by
/// `.cargo/config.toml`).
#[cfg(all(test, feature = "_textmate", feature = "json"))]
pub(crate) fn workspace_root() -> &'static Path {
    Path::new(option_env!("NISHIKI_WORKSPACE_ROOT").unwrap_or(env!("CARGO_MANIFEST_DIR")))
}

/// The README's example, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

/// Zero-dependency compile-fail checks verifying `#[non_exhaustive]` on
/// growable public structs and enums.
///
/// ```compile_fail
/// use nishiki::Limits;
/// let _ = Limits { line_bytes: None, ..Limits::new() };
/// ```
///
/// ```compile_fail
/// use nishiki::Work;
/// let _ = Work { per_byte: 1, base: 1 };
/// ```
///
/// ```compile_fail
/// use nishiki::Budget;
/// let _ = Budget { memory: None, ..Budget::new() };
/// ```
///
/// ```compile_fail
/// use nishiki::ThemeRule;
/// let _ = ThemeRule { name: None, ..ThemeRule::new() };
/// ```
///
/// ```compile_fail
/// use nishiki::ThemeSource;
/// let _ = ThemeSource { name: None, ..ThemeSource::new() };
/// ```
///
/// ```compile_fail
/// use nishiki::{Color, FontStyle, Style};
/// let c = Color { r: 0, g: 0, b: 0, a: 255 };
/// let _ = Style { foreground: c, background: c, font: FontStyle::NONE };
/// ```
///
/// ```compile_fail
/// use nishiki::Limit;
/// fn f(l: Limit) -> u8 {
///     match l {
///         Limit::LineBytes => 0,
///         Limit::Work => 1,
///         Limit::Depth => 2,
///         Limit::Nodes => 3,
///         Limit::EndPatterns => 4,
///         Limit::RegexInstructions => 5,
///         Limit::RegexCalls => 6,
///         Limit::TypeDepth => 7,
///         Limit::QualifiedSegments => 8,
///         Limit::LoopIterations => 9,
///     }
/// }
/// ```
///
/// ```compile_fail
/// use nishiki::RuleScope;
/// fn f(s: RuleScope) -> u8 {
///     match s {
///         RuleScope::Defaults => 0,
///         RuleScope::Selectors(_) => 1,
///         RuleScope::List(_) => 2,
///     }
/// }
/// ```
#[cfg(doctest)]
struct NonExhaustiveCompileFailDoctests;

#[cfg(test)]
mod facade_parity {
    use std::any::TypeId;

    fn same_type<A: 'static, B: 'static>() {
        assert_eq!(TypeId::of::<A>(), TypeId::of::<B>());
    }

    fn assert_syntax<T: crate::Syntax>() {}

    #[test]
    fn facade_reexports_match_underlying_crates() {
        same_type::<crate::Budget, nishiki_core::Budget>();
        same_type::<crate::Changes, nishiki_core::Changes>();
        same_type::<crate::Color, nishiki_core::Color>();
        same_type::<crate::ColorScheme, nishiki_core::ColorScheme>();
        same_type::<crate::DocumentLine<'static>, nishiki_core::DocumentLine<'static>>();
        same_type::<crate::EditError, nishiki_core::EditError>();
        same_type::<crate::FontStyle, nishiki_core::FontStyle>();
        same_type::<crate::Freshness, nishiki_core::Freshness>();
        same_type::<crate::HandOffTarget, nishiki_core::HandOffTarget>();
        same_type::<crate::Limit, nishiki_core::Limit>();
        same_type::<crate::Limits, nishiki_core::Limits>();
        same_type::<crate::LimitsBuilder, nishiki_core::LimitsBuilder>();
        same_type::<crate::LineReport, nishiki_core::LineReport>();
        same_type::<crate::ParseColorError, nishiki_core::ParseColorError>();
        same_type::<crate::ParseLanguageError, nishiki_langs::ParseLanguageError>();
        same_type::<crate::ReachedLimits, nishiki_core::ReachedLimits>();
        same_type::<crate::RuleScope, nishiki_core::RuleScope>();
        same_type::<crate::Scopes<'static>, nishiki_core::Scopes<'static>>();
        same_type::<crate::Stability, nishiki_core::Stability>();
        same_type::<crate::Stack, nishiki_core::Stack>();
        same_type::<crate::State, nishiki_core::State>();
        same_type::<crate::Style, nishiki_core::Style>();
        same_type::<crate::StyleDeltas<'static>, nishiki_core::StyleDeltas<'static>>();
        same_type::<crate::StyledTokens<'static>, nishiki_core::StyledTokens<'static>>();
        same_type::<crate::SyntaxIdentity, nishiki_core::SyntaxIdentity>();
        same_type::<crate::Tail, nishiki_core::Tail>();
        same_type::<crate::Theme, nishiki_core::Theme>();
        same_type::<crate::ThemeRule, nishiki_core::ThemeRule>();
        same_type::<crate::ThemeSource, nishiki_core::ThemeSource>();
        same_type::<crate::Token, nishiki_core::Token>();
        same_type::<crate::Until, nishiki_core::Until>();
        same_type::<crate::Work, nishiki_core::Work>();
        same_type::<crate::Language, nishiki_langs::Language>();
        same_type::<crate::Document, nishiki_core::Document<nishiki_langs::Language>>();
        same_type::<crate::Highlighter, nishiki_core::Highlighter<nishiki_langs::Language>>();
        assert_syntax::<crate::Language>();
        #[cfg(feature = "json")]
        {
            same_type::<crate::ThemeError, nishiki_core::ThemeError>();
            same_type::<crate::ThemeErrorKind, nishiki_core::ThemeErrorKind>();
        }
        #[cfg(feature = "textmate")]
        {
            same_type::<crate::Grammar, nishiki_textmate::Grammar>();
            same_type::<crate::GrammarError, nishiki_textmate::GrammarError>();
            same_type::<crate::GrammarErrorKind, nishiki_textmate::GrammarErrorKind>();
            assert_syntax::<crate::Grammar>();
        }
        #[cfg(feature = "html")]
        {
            same_type::<crate::HtmlRenderer, nishiki_render::HtmlRenderer>();
            same_type::<crate::HtmlOptions, nishiki_render::HtmlOptions>();
            same_type::<crate::HtmlWrapper, nishiki_render::HtmlWrapper>();
            same_type::<crate::HtmlStyleMode, nishiki_render::HtmlStyleMode>();
        }
        #[cfg(feature = "ansi")]
        {
            same_type::<crate::AnsiBackground, nishiki_render::AnsiBackground>();
            same_type::<crate::AnsiRenderer, nishiki_render::AnsiRenderer>();
            same_type::<crate::AnsiOptions, nishiki_render::AnsiOptions>();
            same_type::<crate::ColorDepth, nishiki_render::ColorDepth>();
        }
        #[cfg(feature = "detect")]
        {
            same_type::<crate::Detection, nishiki_detect::Detection>();
            same_type::<crate::DetectionSource, nishiki_detect::DetectionSource>();
            same_type::<crate::Detector, nishiki_detect::Detector>();
        }
    }

    #[test]
    fn language_variants_are_sorted_alphabetically() {
        let names: Vec<String> = crate::Language::ALL
            .iter()
            .map(|language| format!("{language:?}").to_ascii_lowercase())
            .collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
    }
}
