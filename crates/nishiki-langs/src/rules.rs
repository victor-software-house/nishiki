//! The rule engine that the languages written from a `TextMate` grammar share.
//! Python, Java, CSS, Make, Kotlin, Go, Ruby, Swift and C run on it.
//! Each language supplies a [`Grammar`]: the generated tables of its rules and
//! patterns, and the hand-written matchers that decide where each pattern
//! matches.
//!
//! The engine runs the grammar's rules the way a `TextMate` engine does, with
//! those matchers instead of regular expressions.
//! The per-line loop, `\G`, capture groups, `while` rules, the limits and the
//! frames that carry a rule from line to line are here, once.

#[cfg(feature = "_rule-tables")]
pub(crate) mod blank_runs;
#[cfg(feature = "_rule-tables")]
mod chars;
#[cfg(feature = "_embedding")]
mod embed;
#[cfg(any(feature = "lang-proto", feature = "lang-lua"))]
pub(crate) mod generated;
mod grammar;
#[cfg(feature = "_embedding")]
mod hand_over;
mod lexer;
#[cfg(any(feature = "lang-go", feature = "lang-ruby"))]
mod runs;
// `RuleSyntax`'s generic trait impl makes rustc export `Arena::child` and
// `Arena::push`, and each call in the crate then goes through the GOT.
// So the module exists only where it is used: with the cfg and in its test.
#[cfg(any(nishiki_unstable, all(test, feature = "lang-toml")))]
mod syntax;
#[cfg(any(nishiki_unstable, feature = "_rule-tables"))]
mod tabled;
#[cfg(feature = "_rule-tables")]
mod tables;

#[cfg(any(
    feature = "lang-cmake",
    feature = "lang-coffee",
    feature = "lang-python",
    feature = "lang-proto",
    feature = "lang-java",
    feature = "lang-css",
    feature = "lang-kotlin",
    feature = "lang-go",
    feature = "lang-ruby",
    feature = "lang-csharp",
    feature = "lang-dart",
    feature = "lang-sass",
    feature = "lang-scala",
    feature = "lang-bat",
    feature = "lang-haskell",
    feature = "lang-swift",
    feature = "lang-zig",
    feature = "lang-cpp",
    feature = "lang-lua",
    feature = "lang-nix",
    feature = "lang-less",
    feature = "lang-postcss",
    feature = "lang-powershell",
    feature = "lang-julia",
    feature = "lang-matlab",
    feature = "lang-mermaid",
    feature = "lang-objective-c",
    feature = "lang-objective-cpp",
    feature = "lang-pascal",
    feature = "lang-hlsl",
    feature = "lang-shaderlab",
    feature = "lang-svelte",
    feature = "lang-php",
    feature = "lang-perl",
    feature = "lang-elixir",
    feature = "lang-gdscript",
    feature = "lang-vb",
    feature = "lang-common-lisp",
    feature = "lang-r",
    feature = "lang-jinja",
    feature = "lang-asm",
    feature = "lang-tex",
    feature = "lang-haml",
    feature = "lang-astro"
))]
pub(crate) use chars::Chars;
#[cfg(feature = "lang-haml")]
pub(crate) use embed::EndText;
#[cfg(any(
    feature = "lang-astro",
    feature = "lang-coffee",
    feature = "lang-graphql",
    feature = "lang-hack",
    feature = "lang-haml",
    feature = "lang-julia",
    feature = "lang-latex",
    feature = "lang-perl",
    feature = "lang-php",
    feature = "lang-ruby",
    feature = "lang-shaderlab",
    feature = "lang-svelte",
    feature = "lang-tex"
))]
pub(crate) use embed::lex_embedding;
#[cfg(any(
    feature = "lang-coffee",
    feature = "lang-elixir",
    feature = "lang-graphql",
    feature = "lang-haml",
    feature = "lang-julia",
    feature = "lang-latex",
    feature = "lang-perl",
    feature = "lang-php"
))]
pub(crate) use embed::lex_embedding_until;
#[cfg(feature = "lang-blade")]
pub(crate) use embed::lex_embedding_until_resuming;
#[cfg(any(feature = "lang-elixir", feature = "lang-lua"))]
pub(crate) use embed::lex_on_demand;
#[cfg(feature = "_embedding")]
pub(crate) use embed::{Embedding, Embeds, FnHalt};
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub use grammar::{Act, Captures, CarriedState, Grammar, NameCase, ScopeName};
pub(crate) use grammar::{DynName, Span};
#[cfg(all(test, feature = "_embedding"))]
use hand_over::ParentTextEnd;
#[cfg(feature = "_embedding")]
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub use lexer::Deferrals;
use lexer::FIRST_LINE;
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub use lexer::Lexer;
pub(crate) use lexer::Scratch;
#[cfg(all(
    test,
    feature = "_textmate",
    any(feature = "lang-proto", feature = "lang-lua")
))]
pub(crate) use lexer::TextFrame;
#[cfg(feature = "_rule-tables")]
pub(crate) use lexer::WideSpaces;
#[cfg(any(feature = "lang-go", feature = "lang-ruby"))]
pub(crate) use runs::{CachedRuns, HasRuns, Runs};
#[cfg(nishiki_unstable)]
pub use syntax::RuleSyntax;
#[cfg(any(nishiki_unstable, feature = "_rule-tables"))]
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub use tabled::BlankRuns;
#[cfg(feature = "_rule-tables")]
pub(crate) use tabled::{PatternDefinition, RuleDefinition, Start, Tabled, WideSpaceLookbehind};
#[cfg(feature = "_rule-tables")]
pub(crate) use tables::{Place, PlaceSet, Tables, table_scan};

use crate::arena::{Arena, ROOT};
use crate::language::{Context, Halt, Line, Stopped};
use crate::limits::Finished;
use crate::scratch::Scratches;

/// The state at the start of a `G` document whose scopes sit on
/// the stack `base`: the root rule with [`Grammar::SOURCE`] on top of it.
pub(crate) fn start<G: Grammar>(arena: &mut Arena, base: u32) -> u32 {
    let stack = arena.child(base, G::SOURCE).unwrap_or(base);
    let carried = if G::MARKS_FIRST_LINE { FIRST_LINE } else { 0 };
    arena
        .push(ROOT, G::rule_code(G::ROOT), carried, stack)
        .unwrap_or(ROOT)
}

/// The start state of grammar `G`'s lines in a fenced code block.
///
/// The block's text sits on the stack `base` with no source scope of its own,
/// as in Shiki's embedding.
#[cfg(any(
    feature = "_start-embedded",
    feature = "lang-html",
    feature = "lang-java"
))]
pub(crate) fn start_embedded<G: Grammar>(arena: &mut Arena, base: u32) -> u32 {
    arena
        .push(ROOT, G::rule_code(G::ROOT), 0, base)
        .unwrap_or(ROOT)
}

/// Lexes `line` from `state` with grammar `G` and returns the state after it.
///
/// It follows the crate's one lexer contract
/// ([`Language::lex`](crate::Language)). It uses the buffers `scratch` picks
/// out of the highlighter's.
///
/// An empty line leaves the state as it is, because Shiki does not tokenize
/// empty lines.
#[inline]
pub(crate) fn lex<G: Grammar>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    scratch: fn(&mut Scratches) -> &mut Scratch<G>,
) -> Finished {
    if line.text.is_empty() {
        return Finished::unspent(state);
    }
    let text = Text {
        bytes: line.text.as_bytes(),
        start: line.start,
        anchored: line.embedded,
        anchored_at_root: line.anchored_at_root,
    };
    let (parts, buffers) = cx.parts();
    Lexer::new(parts, text, state, scratch(buffers)).run()
}

/// Lexes `line` like [`lex`], for grammar `G` that another grammar embeds up
/// to its end.
/// The line halts at the first place where `end` contains that the scan reaches
/// with only the root rule open.
/// It also halts where `after` applies there and no pattern matches (see
/// [`Halt`]).
///
/// The second value contains where the line halted.
/// It also contains where a pattern matched an empty text at the root without
/// advancing ([`StopReason::PopHost`](crate::language::StopReason::PopHost));
/// the grammar lexes the rest of the line.
/// Without one, the state resumes on the next line.
#[inline]
pub(crate) fn lex_until<G: Grammar>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    scratch: fn(&mut Scratches) -> &mut Scratch<G>,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    if line.text.len() <= line.start {
        return (Finished::unspent(state), None);
    }
    let text = Text {
        bytes: line.text.as_bytes(),
        start: line.start,
        anchored: line.embedded,
        anchored_at_root: line.anchored_at_root,
    };
    let halts = (end, after);
    let (parts, buffers) = cx.parts();
    let (finished, halt) = Lexer::new(parts, text, state, scratch(buffers))
        .halting(&halts)
        .run_halting();
    (finished, halt)
}

/// Like [`lex_until`], for grammars with `$base` slots whose end-of-line rules
/// may still close after a host root match reaches the end of a non-empty line.
#[cfg(any(feature = "lang-objective-c", feature = "lang-objective-cpp"))]
#[inline]
pub(crate) fn lex_until_base<G: Grammar>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    scratch: fn(&mut Scratches) -> &mut Scratch<G>,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    if line.text.is_empty()
        || line.text.len() < line.start
        || (line.text.len() == line.start && end.root().is_none())
    {
        return (Finished::unspent(state), None);
    }
    let text = Text {
        bytes: line.text.as_bytes(),
        start: line.start,
        anchored: line.embedded,
        anchored_at_root: line.anchored_at_root,
    };
    let halts = (end, after);
    let (parts, buffers) = cx.parts();
    let (finished, halt) = Lexer::new(parts, text, state, scratch(buffers))
        .halting(&halts)
        .run_halting();
    (finished, halt)
}

/// `embedded!(Variant, "lang-…")` is `Some(Language::Variant)` when the
/// language's feature is on. It is `None` otherwise.
/// The generated table of a rule that embeds a language uses it.
#[cfg(any(
    feature = "lang-ruby",
    feature = "lang-lua",
    feature = "lang-svelte",
    feature = "lang-php",
    feature = "lang-hack",
    feature = "lang-blade",
    feature = "lang-perl",
    feature = "lang-elixir",
    feature = "lang-tex",
    feature = "lang-latex",
    feature = "lang-haml",
    feature = "lang-astro",
    feature = "lang-shaderlab"
))]
macro_rules! embedded {
    ($variant:ident, $feature:literal) => {{
        #[cfg(feature = $feature)]
        let language = Some(crate::Language::$variant);
        #[cfg(not(feature = $feature))]
        let language = None;
        language
    }};
}
#[cfg(any(
    feature = "lang-ruby",
    feature = "lang-lua",
    feature = "lang-svelte",
    feature = "lang-php",
    feature = "lang-hack",
    feature = "lang-blade",
    feature = "lang-perl",
    feature = "lang-elixir",
    feature = "lang-tex",
    feature = "lang-latex",
    feature = "lang-haml",
    feature = "lang-astro",
    feature = "lang-shaderlab"
))]
pub(crate) use embedded;

/// A line and where lexing it starts.
///
/// Lexing starts at byte `start`, where a Markdown fence's text begins after
/// the indentation of the containers around it.
/// The bytes before it stay in the line, because the grammar looks at them.
/// `^` matches only at 0, so a decorator that follows indentation is not at
/// the start of the line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Text<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) start: usize,
    /// Whether `\G` matches at `start`: set for a Markdown fence line, whose
    /// `while` rule has matched the container prefix right before `start`, as
    /// it does in Shiki.
    pub(crate) anchored: bool,
    /// Whether `\G` matches at `start` while the root rule alone is open
    /// ([`crate::language::Line::anchored_at_root`]).
    pub(crate) anchored_at_root: bool,
}
