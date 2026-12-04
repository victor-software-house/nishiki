//! The highlighter: what it lexes, its interned stacks and states, and its
//! limits.

use std::borrow::Borrow;
use std::fmt::Debug;
use std::mem;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::arena::{Arena, Frame, ROOT, Scopes};
use crate::context::{Context, HasCoreScratch, Line};
use crate::limits::{Limit, Limits, LineReport};
use crate::{Stack, State, Style, Theme, Token};

/// What a [`Highlighter`] lexes, such as a compiled language or `TextMate`
/// grammar.
///
/// The trait is sealed: only nishiki crates implement it.
pub trait Syntax: SealedSyntax {}

/// Internal contract implemented by sibling nishiki crates for each
/// [`Syntax`].
#[doc(hidden)]
pub trait SealedSyntax: Sized {
    /// What the highlighter keeps to lex a line.
    type Lexer: Copy + Debug;

    /// Per-highlighter reusable buffers owned by this syntax.
    type Scratch: Debug + Default + HasCoreScratch;

    /// Static scope-name tables needed to resolve static
    /// [`Scope`](crate::scope::Scope) identifiers produced by this syntax.
    fn scope_tables(lexer: Self::Lexer) -> &'static [&'static [&'static str]];

    /// The state at the start of a document whose scopes sit on `base`.
    fn start(lexer: Self::Lexer, arena: &mut Arena, base: u32) -> u32;

    /// [`Highlighter::line`] for this syntax.
    fn line(
        highlighter: &mut Highlighter<Self>,
        line: &str,
        state: &mut State,
        out: &mut Vec<Token>,
    ) -> LineReport
    where
        Self: Syntax;
}

/// Internal contract for a [`Syntax`] constructed directly without linking
/// (such as a compiled language enum).
#[doc(hidden)]
pub trait DirectSyntax: Syntax {
    /// Converts this syntax value into its compact lexer handle.
    fn into_lexer(self) -> Self::Lexer;

    /// Recovers the syntax value from its compact lexer handle.
    fn from_lexer(lexer: Self::Lexer) -> Self;
}

/// Internal contract for a compiled language syntax exposing
/// [`Highlighter::language`].
#[doc(hidden)]
pub trait LanguageSyntax: DirectSyntax {}

/// Internal contract for a zero-argument [`Syntax`] (such as `RuleSyntax<G>`).
#[doc(hidden)]
pub trait DefaultSyntax: Syntax {
    /// Returns the compact lexer handle for this syntax.
    fn default_lexer() -> Self::Lexer;
}

impl<S: DefaultSyntax> Highlighter<S> {
    /// A highlighter for grammar `S` with [`Limits::default`].
    #[must_use]
    pub fn for_rules() -> Self {
        Self::for_rules_with_limits(Limits::default())
    }

    /// A highlighter for grammar `S` with `limits`.
    #[must_use]
    pub fn for_rules_with_limits(limits: Limits) -> Self {
        Self::with_lexer(S::default_lexer(), limits)
    }
}

/// Internal contract for a [`Syntax`] that links against a grammar set
/// (such as `nishiki_textmate::Grammar`).
#[doc(hidden)]
pub trait LinkableSyntax: Syntax {
    /// The grammar set passed to [`Highlighter::for_grammar`].
    type Set: ?Sized;
    /// Error returned when linking fails.
    type Error;

    /// Links this grammar against `set` into a compact lexer handle.
    ///
    /// # Errors
    ///
    /// Returns [`Self::Error`] when linking fails.
    fn link(self, set: &Self::Set) -> Result<Self::Lexer, Self::Error>;

    /// Recovers the grammar handle from its linked lexer handle.
    fn from_linked(lexer: Self::Lexer) -> Self;
}

/// Highlights text in one [`Syntax`], `S`, a line at a time.
///
/// It owns the scope stacks and states its tokens and [`State`]s name.
/// Both therefore belong to the highlighter that made them.
/// Lines are lexed in order from [`State::default`], and the state after one
/// line is the input of the next.
#[derive(Debug)]
pub struct Highlighter<S: Syntax> {
    /// What the highlighter lexes with.
    lexer: S::Lexer,
    /// Per-syntax reusable buffers, cleared when
    /// [`Document::shrink_to_fit`](crate::Document::shrink_to_fit) releases
    /// transient lexing buffers.
    scratch: S::Scratch,
    /// Everything else the highlighter keeps.
    store: Store,
}

/// The limits, stacks, states, core scratch, and cached styles of a
/// highlighter.
///
/// They do not depend on its [`Syntax`].
/// Their methods are therefore not generic, so the crate compiles them once.
/// Monotonic id generator identifying each [`Highlighter`] arena.
static NEXT_STORE: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub(crate) struct Store {
    id: u64,
    limits: Limits,
    arena: Arena,
    /// The state at the start of a document.
    /// [`State::default`] stands for it.
    start: u32,
    /// The styles [`Highlighter::style`] computed, for the last two themes.
    styles: Styles,
}

/// The styles of the theme used last and of the one before it.
#[derive(Debug, Default)]
struct Styles {
    current: ThemeStyles,
    previous: ThemeStyles,
}

impl Styles {
    fn switch(&mut self, theme: u64) {
        mem::swap(&mut self.current, &mut self.previous);
        if self.current.theme != Some(theme) {
            self.current.theme = Some(theme);
            self.current.by_stack.clear();
        }
    }

    fn forget(&mut self) {
        self.current.by_stack.clear();
        self.previous.by_stack.clear();
    }
}

#[derive(Debug, Default)]
struct ThemeStyles {
    theme: Option<u64>,
    by_stack: Vec<Style>,
}

impl<S: DirectSyntax> Highlighter<S> {
    /// A highlighter for `syntax` with [`Limits::default`].
    #[inline]
    #[must_use]
    pub fn new(syntax: S) -> Self {
        Self::new_with_limits(syntax, Limits::default())
    }

    /// A highlighter for `syntax` with `limits`.
    #[inline]
    #[must_use]
    pub fn new_with_limits(syntax: S, limits: Limits) -> Self {
        Self::with_lexer(syntax.into_lexer(), limits)
    }
}

impl<S: LanguageSyntax> Highlighter<S> {
    /// The language this highlighter lexes.
    #[must_use]
    pub fn language(&self) -> S {
        S::from_lexer(self.lexer)
    }
}

impl<S: LinkableSyntax> Highlighter<S> {
    /// A highlighter for `grammar` with [`Limits::default`], whose includes
    /// resolve in `grammars`.
    ///
    /// # Errors
    ///
    /// Returns [`LinkableSyntax::Error`] when linking fails.
    pub fn for_grammar<G: Borrow<S::Set> + ?Sized>(
        grammar: S,
        grammars: &G,
    ) -> Result<Self, S::Error> {
        Self::for_grammar_with_limits(grammar, grammars, Limits::default())
    }

    /// A highlighter for `grammar` with `limits`, whose includes resolve in
    /// `grammars`.
    ///
    /// # Errors
    ///
    /// Returns [`LinkableSyntax::Error`] when linking fails.
    pub fn for_grammar_with_limits<G: Borrow<S::Set> + ?Sized>(
        grammar: S,
        grammars: &G,
        limits: Limits,
    ) -> Result<Self, S::Error> {
        let lexer = grammar.link(grammars.borrow())?;
        Ok(Self::with_lexer(lexer, limits))
    }

    /// The grammar this highlighter lexes.
    #[must_use]
    pub fn grammar(&self) -> S {
        S::from_linked(self.lexer)
    }
}

impl<S: Syntax> Highlighter<S> {
    /// A highlighter that lexes with `lexer` under `limits`.
    #[doc(hidden)]
    #[must_use]
    pub fn with_lexer(lexer: S::Lexer, limits: Limits) -> Self {
        let mut arena = Arena::new(limits.nodes, S::scope_tables(lexer));
        let start = S::start(lexer, &mut arena, ROOT);
        Self {
            lexer,
            scratch: S::Scratch::default(),
            store: Store {
                id: NEXT_STORE.fetch_add(1, Ordering::Relaxed),
                limits,
                arena,
                start,
                styles: Styles::default(),
            },
        }
    }

    /// What the highlighter lexes with.
    #[doc(hidden)]
    #[inline]
    #[must_use]
    pub fn lexer(&self) -> S::Lexer {
        self.lexer
    }

    /// The limits this highlighter applies to every line.
    #[must_use]
    pub fn limits(&self) -> Limits {
        self.store.limits
    }

    /// Forgets every interned state and stack, and keeps the syntax and
    /// limits.
    pub(crate) fn renew(&mut self) {
        let store = &mut self.store;
        store.id = NEXT_STORE.fetch_add(1, Ordering::Relaxed);
        store.arena = Arena::new(store.limits.nodes, S::scope_tables(self.lexer));
        store.start = S::start(self.lexer, &mut store.arena, ROOT);
        store.styles.forget();
        self.scratch = S::Scratch::default();
    }

    /// Drops transient per-syntax lexing buffers without discarding interned
    /// stacks, states, or cached theme styles.
    #[inline]
    pub(crate) fn release_scratch(&mut self) {
        self.scratch = S::Scratch::default();
    }

    /// Lexes `line`, which excludes its line ending, starting from `state`.
    ///
    /// Appends tokens that cover every byte of `line` in order.
    /// An empty line appends none.
    /// It leaves in `state` the state for the next line.
    /// It reports the limits the line reached.
    pub fn line(&mut self, line: &str, state: &mut State, out: &mut Vec<Token>) -> LineReport {
        S::line(self, line, state, out)
    }

    /// The scope names of `stack`, innermost first, such as
    /// `"string.quoted.double.rust"` then `"source.rust"`.
    #[inline]
    #[must_use]
    pub fn scopes(&self, stack: Stack) -> Scopes<'_> {
        self.store.scopes(stack)
    }

    /// The style `theme` gives `stack`.
    ///
    /// The highlighter caches styles for the last two themes used.
    #[inline]
    #[must_use]
    pub fn style(&mut self, theme: &Theme, stack: Stack) -> Style {
        self.store.style(theme, stack)
    }

    /// Non-generic store reference, for [`DocumentLine`](crate::DocumentLine).
    pub(crate) fn store(&self) -> &Store {
        &self.store
    }

    /// Monotonic id unique to this highlighter's arena, for external render
    /// caches.
    #[doc(hidden)]
    #[inline]
    #[must_use]
    pub fn arena_id(&self) -> u64 {
        self.store.id
    }

    /// The cached style for `stack` under `theme`, if already computed.
    #[doc(hidden)]
    #[must_use]
    pub fn cached_style(&self, theme: &Theme, stack: Stack) -> Option<Style> {
        self.store.cached_style(theme, stack)
    }

    /// The open context of `state`, for lexer tests.
    #[doc(hidden)]
    #[must_use]
    pub fn frame(&self, state: State) -> Frame {
        self.store
            .arena
            .frame(if state.0 == ROOT { self.store.start } else { state.0 })
    }

    /// Mutable access to this syntax's scratch buffers, for engine tests.
    #[doc(hidden)]
    pub fn scratch_mut(&mut self) -> &mut S::Scratch {
        &mut self.scratch
    }
}

/// [`Highlighter::line`] with `lex` as the syntax's lexer.
///
/// Each [`SealedSyntax::line`] calls it with its own `lex`, and is its one
/// caller for that syntax, so LLVM inlines it there.
#[doc(hidden)]
#[inline]
pub fn lex_line<S: Syntax>(
    highlighter: &mut Highlighter<S>,
    line: &str,
    state: &mut State,
    out: &mut Vec<Token>,
    lex: impl FnOnce(S::Lexer, &mut Context<'_, S::Scratch>, Line<'_>, u32) -> u32,
) -> LineReport {
    let Highlighter {
        lexer,
        scratch,
        store,
    } = highlighter;
    let mut report = LineReport::default();
    let from = if state.0 == ROOT { store.start } else { state.0 };
    if store.limits.line_bytes.is_some_and(|max| line.len() > max) {
        report.record(Limit::LineBytes);
        let stack = Stack(store.arena.frame(from).stack);
        out.push(Token {
            end: line.len(),
            stack,
        });
        return report;
    }
    scratch.core_mut().start_line();
    let mut cx = Context::new(scratch, &mut store.arena, &store.limits, out, &mut report);
    let text = Line::new(line, 0);
    let to = lex(*lexer, &mut cx, text, from);
    *state = State(if to == store.start { ROOT } else { to });
    report
}

/// Uncached ancestor chain depth kept on the stack before spilling to a heap
/// vector.
const INLINE_UNCACHED: usize = 16;

impl Store {
    #[inline]
    pub(crate) fn scopes(&self, stack: Stack) -> Scopes<'_> {
        self.arena.scopes(stack.0)
    }

    #[inline]
    pub(crate) fn cached_style(&self, theme: &Theme, stack: Stack) -> Option<Style> {
        let slot = [&self.styles.current, &self.styles.previous]
            .into_iter()
            .find(|slot| slot.theme == Some(theme.id()))?;
        let style = slot.by_stack.get(usize::try_from(stack.0).ok()?)?;
        style.is_cached().then_some(*style)
    }

    /// [`Highlighter::style`].
    #[inline]
    fn style(&mut self, theme: &Theme, stack: Stack) -> Style {
        if self.styles.current.theme != Some(theme.id()) {
            return self.style_switch(theme, stack.0);
        }
        if let Some(&style) = usize::try_from(stack.0)
            .ok()
            .and_then(|index| self.styles.current.by_stack.get(index))
            && style.is_cached()
        {
            return style;
        }
        self.style_miss(theme, stack.0)
    }

    /// Out of line, so a call with the current theme saves no registers.
    #[inline(never)]
    fn style_switch(&mut self, theme: &Theme, stack: u32) -> Style {
        self.styles.switch(theme.id());
        if let Some(&style) = usize::try_from(stack)
            .ok()
            .and_then(|index| self.styles.current.by_stack.get(index))
            && style.is_cached()
        {
            return style;
        }
        self.style_miss(theme, stack)
    }

    /// Out of line, so a hit saves no registers for the miss.
    ///
    /// Takes a zero-allocation single-step path when the parent stack is
    /// already cached or [`ROOT`], and otherwise walks back to the deepest
    /// cached ancestor via [`Self::style_miss_chain`].
    #[inline(never)]
    fn style_miss(&mut self, theme: &Theme, stack: u32) -> Style {
        let Self { arena, styles, .. } = self;
        let count = arena.stack_count();
        let Some(target) = usize::try_from(stack).ok().filter(|&index| index < count) else {
            return theme.defaults();
        };
        let by_stack = &mut styles.current.by_stack;
        if by_stack.len() < count {
            by_stack.resize(count, Style::UNCACHED);
        }
        let Some((parent, scope)) = arena.scope_entry(stack) else {
            let style = theme.defaults();
            if let Some(slot) = by_stack.get_mut(target) {
                *slot = style;
            }
            return style;
        };
        let parent_style = if parent == ROOT {
            Some(theme.defaults())
        } else {
            usize::try_from(parent)
                .ok()
                .and_then(|index| by_stack.get(index))
                .copied()
                .filter(|style| style.is_cached())
        };
        if let Some(mut style) = parent_style {
            let outer = arena.scopes(parent);
            theme.apply_scope(scope, &outer, &mut style);
            if let Some(slot) = by_stack.get_mut(target) {
                *slot = style;
            }
            return style;
        }
        Self::style_miss_chain(arena, by_stack, theme, stack, parent)
    }

    /// Cold fallback for [`Self::style_miss`] when `parent` is also uncached.
    #[inline(never)]
    fn style_miss_chain(
        arena: &Arena,
        by_stack: &mut [Style],
        theme: &Theme,
        stack: u32,
        parent: u32,
    ) -> Style {
        let mut inline = [0_u32; INLINE_UNCACHED];
        inline[0] = stack;
        let mut len = 1_usize;
        let mut spilled = Vec::new();
        let mut node = parent;
        let mut style = theme.defaults();
        while node != ROOT {
            if let Some(&cached) = usize::try_from(node)
                .ok()
                .and_then(|index| by_stack.get(index))
                && cached.is_cached()
            {
                style = cached;
                break;
            }
            if let Some(slot) = inline.get_mut(len) {
                *slot = node;
            } else {
                if spilled.is_empty() {
                    spilled.extend_from_slice(&inline);
                }
                spilled.push(node);
            }
            len += 1;
            node = arena.parent(node);
        }
        let uncached = if spilled.is_empty() {
            inline.get(..len).unwrap_or_default()
        } else {
            spilled.as_slice()
        };
        theme.apply_uncached_chain(arena, uncached, &mut style, by_stack);
        style
    }
}

#[cfg(test)]
mod tests;
