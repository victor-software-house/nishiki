//! HTML, with the scopes of the `html` grammar that Shiki bundles, which
//! comes from VS Code.
//!
//! The lexer runs the grammar's begin/end rules with hand-written matchers
//! over bytes (see the `engine` module).
//! The rules left open at the end of a line are frames of the highlighter's
//! interned state.
//! Such a rule is a tag with its attributes, a comment, a quoted value, an
//! `svg` element or the CSS of a `<style>` element.
//!
//! The tag and attribute names that the grammar copies into scope names are
//! made at run time.
//!
//! It reproduces Shiki's output, quirks included:
//!
//! - The grammar's injection flags a `<` that no rule claims, even inside a
//!   quoted value.
//! - An attribute name is a word of the grammar's lists or any other run of
//!   characters.
//! - The `svg` and `math` elements have rules of their own. They read the
//!   attributes of a start tag that the line contains whole on that text alone.
//! - The CSS and JavaScript of `<style>` and `<script>` elements run on the CSS
//!   and TypeScript lexers, which halt at the end tag.
//!
//! An empty line leaves the state as it is, because Shiki does not tokenize
//! empty lines.

mod blade;
mod engine;
mod erb;
mod matchers;
mod rules;
mod scope;
mod state;
#[cfg(feature = "lang-vue")]
mod vue;
#[rustfmt::skip]
mod words;

#[cfg(test)]
#[cfg(all(feature = "json", feature = "lang-blade"))]
pub(crate) use blade::probe as blade_probe;
#[cfg(feature = "lang-html-derivative")]
pub(crate) use engine::GiveBack;
#[cfg(not(feature = "lang-html-derivative"))]
use engine::GiveBack;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;
use scope::S;
#[cfg(any(feature = "lang-svelte", feature = "_textmate"))]
use state::ROOT_SVELTE;
use state::{ROOT_DERIVATIVE_FIRST, ROOT_EMBEDDED, Rule};

use crate::arena::{Arena, ROOT};
use crate::language::{Context, Halt, Line, Stopped};
use crate::limits::Finished;

/// The state at the start of an HTML document whose scopes sit on the stack
/// `base`: one rule with `text.html.basic` on top of it.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    let stack = arena.child(base, S::TextHtmlBasic.scope()).unwrap_or(base);
    arena
        .push(ROOT, Rule::Root.code(), 0, stack)
        .unwrap_or(ROOT)
}

/// The state at the start of the HTML lines of a fenced code block.
/// Their text sits on the stack `base` with no `text.html.basic` of its own,
/// as in Shiki's embedding.
/// The grammar's injection does not apply there, as it does not when another
/// grammar embeds this one.
///
/// The outermost scope of `base` names the document's grammar.
/// When it is one of [`DERIVATIVE_FIRST`], the root frame records it with
/// [`ROOT_DERIVATIVE_FIRST`], or with [`ROOT_SVELTE`] for Svelte.
/// The scopes are compared by name.
///
/// A grammar loaded at run time has scopes the arena made, and its
/// `text.html.markdown` counts as Markdown's, and its `source.svelte` as
/// Svelte's.
/// The scopes are read once each time another grammar opens HTML.
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    let outermost = arena.outermost(base).map(|root| arena.scope_name(root));
    let carried = match outermost {
        #[cfg(any(feature = "lang-svelte", feature = "_textmate"))]
        Some("source.svelte") => ROOT_SVELTE,
        Some(root) if DERIVATIVE_FIRST.contains(&root) => ROOT_DERIVATIVE_FIRST,
        Some(_) | None => ROOT_EMBEDDED,
    };
    arena
        .push(ROOT, Rule::Root.code(), carried, base)
        .unwrap_or(ROOT)
}

/// The root scopes of the documents whose grammar Shiki compiles
/// html-derivative's rules in before HTML's own.
/// They are Markdown's, and Svelte's, whose `@component` comment embeds
/// Markdown.
/// HAML embeds Markdown too, but compiles HTML first.
///
/// They are names, because a grammar loaded at run time can embed HTML too.
/// So each is listed when its language's lexer is on, or the engine for
/// loaded grammars is.
/// [`start_embedded`] gives Svelte its own carried value before it reads this
/// list. Svelte stays listed, as one of these documents.
const DERIVATIVE_FIRST: &[&str] = &[
    #[cfg(any(feature = "lang-markdown", feature = "_textmate"))]
    "text.html.markdown",
    #[cfg(any(feature = "lang-svelte", feature = "_textmate"))]
    "source.svelte",
];

/// Lexes `line` from `state`, under the crate's one lexer contract
/// ([`Language::lex`](crate::Language)), and returns the state after it.
/// Token ends count from the start of the whole line.
///
/// An empty line leaves the state as it is: Shiki does not tokenize empty
/// lines.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    if line.text.len() <= line.start {
        return Finished::unspent(state);
    }
    engine::Lexer::new(cx, line, state, engine::Document::Html).run()
}

/// Lexes `line` like [`lex`], for HTML that another language embeds from
/// [`start_embedded`].
/// While no rule of HTML is open, the line halts at the first of these
/// places:
/// - where `end` applies before the root's patterns;
/// - where `after` applies and none of them matches.
///
/// The second value is where.
#[inline]
pub(crate) fn lex_until(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    if line.text.len() <= line.start {
        return (Finished::unspent(state), None);
    }
    let halts = (end, after);
    let mut lexer = engine::Lexer::new(cx, line, state, engine::Document::Html);
    lexer.give_back = Some(GiveBack::Halts(&halts));
    let (finished, halt) = lexer.run_until();
    (finished, halt.map(Stopped::halt))
}

/// The state at the start of an html-derivative document whose scopes sit on
/// the stack `base`: the HTML root rule with `text.html.derivative` on top of
/// it.
#[cfg(feature = "lang-html-derivative")]
pub(crate) fn start_derivative(arena: &mut Arena, base: u32) -> u32 {
    let stack = arena
        .child(base, S::TextHtmlDerivative.scope())
        .unwrap_or(base);
    arena
        .push(ROOT, Rule::Root.code(), 0, stack)
        .unwrap_or(ROOT)
}

/// Lexes a line of an html-derivative document like [`lex`], with the
/// grammar's own rule for the tags no other rule takes.
#[cfg(feature = "lang-html-derivative")]
pub(crate) fn lex_derivative(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    if line.text.len() <= line.start {
        return Finished::unspent(state);
    }
    engine::Lexer::new(cx, line, state, engine::Document::Derivative).run()
}

/// Whether a line feed follows the text that html-derivative is given.
#[cfg(feature = "lang-html-derivative")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Span {
    /// A line, which a line feed ends.
    Line,
    /// A capture group, which `TextMate` lexes again on its text alone.
    #[cfg(feature = "lang-markdown")]
    Capture,
}

/// Lexes html-derivative in a rule of another grammar that includes the
/// grammar's root patterns or hands it a capture group.
/// It lexes from `line.start` and `state` up to where `give_back` returns
/// the line, or to the end of the text.
/// It returns the state there and, when the line went back to the including
/// grammar, where.
#[cfg(feature = "lang-html-derivative")]
pub(crate) fn lex_derivative_until(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    span: Span,
    give_back: Option<GiveBack<'_>>,
) -> (Finished, Option<usize>) {
    if line.text.len() <= line.start {
        return (Finished::unspent(state), None);
    }
    let mut lexer = engine::Lexer::new(cx, line, state, engine::Document::Derivative);
    lexer.lf = span == Span::Line;
    lexer.give_back = give_back;
    lexer.run_until()
}

/// Whether one of html-derivative's root patterns matches at `line.start`,
/// with the steps the test spent. It tests as it would from `state`, an
/// embedded start. It lexes nothing.
#[cfg(all(feature = "lang-html-derivative", feature = "lang-markdown"))]
pub(crate) fn derivative_opens_at(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    span: Span,
) -> (bool, u64) {
    let start = line.start;
    let mut lexer = engine::Lexer::new(cx, line, state, engine::Document::Derivative);
    lexer.lf = span == Span::Line;
    lexer.opens_at(start)
}

/// The state at the start of an ERB document whose scopes sit on the stack
/// `base`: the HTML root rule with `text.html.erb` on top of it.
#[cfg(feature = "lang-erb")]
pub(crate) fn start_erb(arena: &mut Arena, base: u32) -> u32 {
    let stack = arena.child(base, S::TextHtmlErb.scope()).unwrap_or(base);
    arena
        .push(ROOT, Rule::Root.code(), 0, stack)
        .unwrap_or(ROOT)
}

/// Lexes a line of an ERB document like [`lex`], with ERB's injection
/// instead of the grammar's.
#[cfg(feature = "lang-erb")]
pub(crate) fn lex_erb(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    if line.text.len() <= line.start {
        return Finished::unspent(state);
    }
    engine::Lexer::new(cx, line, state, engine::Document::Erb).run()
}

/// The state at the start of a Blade document whose scopes sit on the stack
/// `base`: the HTML root rule with `text.html.php.blade` on top of it.
#[cfg(feature = "lang-blade")]
pub(crate) fn start_blade(arena: &mut Arena, base: u32) -> u32 {
    let stack = arena
        .child(base, S::TextHtmlPhpBlade.scope())
        .unwrap_or(base);
    arena
        .push(ROOT, Rule::Root.code(), 0, stack)
        .unwrap_or(ROOT)
}

/// The start state of a Blade heredoc's HTML in Blade's PHP,
/// whose text sits on `base` (see [`state::ROOT_BLADE_HEREDOC`]).
#[cfg(feature = "lang-blade")]
pub(crate) fn start_blade_heredoc(arena: &mut Arena, base: u32) -> u32 {
    let sealed = arena
        .scopes(base)
        .any(|name| matches!(name, "meta.embedded.block.blade" | "comment.block.blade"));
    let carried = if sealed {
        state::ROOT_BLADE_HEREDOC_SEALED
    } else {
        state::ROOT_BLADE_HEREDOC
    };
    arena
        .push(ROOT, Rule::Root.code(), carried, base)
        .unwrap_or(ROOT)
}

/// Lexes the HTML of a Blade heredoc like [`lex_blade`], up to where `end`
/// or `after` takes the line back at the root (see [`Halt`]).
#[cfg(feature = "lang-blade")]
pub(crate) fn lex_blade_until(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    if line.text.len() <= line.start {
        return (Finished::unspent(state), None);
    }
    let halts = (end, after);
    let mut lexer = engine::Lexer::new(cx, line, state, engine::Document::Blade);
    lexer.give_back = Some(GiveBack::Halts(&halts));
    let (finished, halt) = lexer.run_until();
    (finished, halt.map(Stopped::halt))
}

/// Lexes a line of a Blade document like [`lex`], with Blade's injection
/// instead of the grammar's.
#[cfg(feature = "lang-blade")]
pub(crate) fn lex_blade(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    if line.text.len() <= line.start {
        return Finished::unspent(state);
    }
    engine::Lexer::new(cx, line, state, engine::Document::Blade).run()
}

/// The state at the start of a Vue component whose scopes sit on the stack
/// `base`: the HTML root rule with `text.html.vue` on top of it.
#[cfg(feature = "lang-vue")]
pub(crate) fn start_vue(arena: &mut Arena, base: u32) -> u32 {
    let stack = arena.child(base, S::TextHtmlVue.scope()).unwrap_or(base);
    arena
        .push(ROOT, Rule::Root.code(), 0, stack)
        .unwrap_or(ROOT)
}

/// Whether `state` is outside every rule.
#[cfg(all(feature = "lang-vue", feature = "lang-markdown"))]
pub(crate) fn at_root(arena: &Arena, state: u32) -> bool {
    arena.frame(state).rule == Rule::Root.code()
}

/// The `while`-bearing rule on top of a Vue state beneath a nested Markdown
/// container (such as a `vue` fence opened inside Vue).
#[cfg(all(feature = "lang-vue", feature = "lang-markdown"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VueWhile {
    /// No open rule in Vue has a `while` pattern.
    None,
    /// A multi-line `<script>` body with `^(?!\s*</script[>\s])`.
    Script,
    /// An embedded Markdown body (`lang="md"`) whose inner Markdown state
    /// carries its own container `while` rules.
    Markdown(u32),
}

/// Classifies the `while`-bearing rule on top of a Vue `state`, if any.
#[cfg(all(feature = "lang-vue", feature = "lang-markdown"))]
pub(crate) fn vue_while_state(arena: &Arena, state: u32) -> VueWhile {
    let frame = arena.frame(state);
    let rule = Rule::from_code(frame.rule);
    if rule == Rule::VueBodyWhile {
        return VueWhile::Script;
    }
    if rule == Rule::VueBody && frame.carried != 0 && frame.parent != ROOT {
        let parent = arena.frame(frame.parent);
        let lang = vue::body_lang(Rule::from_code(parent.rule), parent.carried);
        if lang == Some(vue::Lang::Md) {
            return VueWhile::Markdown(frame.carried);
        }
    }
    VueWhile::None
}

/// Whether the `while` rule of a Vue `<script>` body (`^(?!\s*</script[>\s])`)
/// matches at `p` of `s`.
#[cfg(all(feature = "lang-vue", feature = "lang-markdown"))]
pub(crate) fn vue_script_while_holds(s: &[u8], p: usize) -> bool {
    p == 0 && !vue::script_end(s, vue::blanks_end(s, 0))
}

/// The scope stack of the innermost text in `state`.
/// Where the innermost rule embeds another language, that language's state
/// contains it.
#[cfg(all(feature = "lang-vue", feature = "lang-markdown"))]
pub(crate) fn innermost_stack(arena: &Arena, state: u32) -> u32 {
    let frame = arena.frame(state);
    let embeds = matches!(
        Rule::from_code(frame.rule),
        Rule::BodyCss | Rule::BodyJs | Rule::VueBody | Rule::VueBodyWhile | Rule::VueExpression
    );
    if embeds && frame.carried != 0 {
        arena.frame(frame.carried).stack
    } else {
        frame.stack
    }
}

/// Lexes a line of a Vue component like [`lex`], with Vue's rules at the
/// root.
#[cfg(feature = "lang-vue")]
pub(crate) fn lex_vue(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    if line.text.is_empty() || line.text.len() < line.start {
        return Finished::unspent(state);
    }
    engine::Lexer::new(cx, line, state, engine::Document::Vue).run()
}

#[cfg(test)]
mod tests;
