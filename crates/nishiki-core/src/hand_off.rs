//! Acyclic hand-off contract between a `TextMate` engine and hand-written
//! lexers.
//!
//! Static identity metadata ([`SyntaxIdentity`]) carries zero function or table
//! pointers so detection and registry crates never link compiled lexers.
//! Executable [`HandOffTarget`] descriptors attach scope tables and lexer entry
//! hooks on top of [`SyntaxIdentity`].

use std::any::Any;
use std::fmt;
use std::hash::{Hash, Hasher};

use crate::Token;
use crate::arena::Arena;
use crate::context::{CoreScratch, Halt, Line, Stopped};
use crate::limits::{Finished, Limits, LineReport};

/// Type-erased per-highlighter scratch storage for handed-off lexers.
///
/// Allocated lazily on the first hand-off line so highlighters that never
/// delegate pay zero memory.
#[derive(Default)]
pub struct HandOffScratch {
    inner: Option<Box<dyn Any + Send>>,
}

impl HandOffScratch {
    /// An empty slot with no allocated scratch yet.
    #[must_use]
    pub const fn new() -> Self {
        Self { inner: None }
    }

    /// Borrows the typed scratch of type `T`, initializing it with `init` on
    /// first use (or replacing it if a different scratch type was stored).
    pub fn get_or_insert_with<T: Any + Send>(&mut self, init: fn() -> T) -> &mut T {
        if !self.inner.as_ref().is_some_and(|boxed| boxed.is::<T>()) {
            self.init_cold(init);
        }
        #[expect(
            clippy::unreachable,
            reason = "`init_cold` directly above guarantees `self.inner` holds `T`"
        )]
        match self
            .inner
            .as_mut()
            .and_then(|boxed| boxed.downcast_mut::<T>())
        {
            Some(typed) => typed,
            None => unreachable!(),
        }
    }

    /// Cold initialization path kept out of line from the steady-state hit.
    #[cold]
    #[inline(never)]
    fn init_cold<T: Any + Send>(&mut self, init: fn() -> T) {
        self.inner = Some(Box::new(init()));
    }
}

impl fmt::Debug for HandOffScratch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HandOffScratch")
            .field("initialized", &self.inner.is_some())
            .finish()
    }
}

/// Function-free static identity metadata for a language syntax.
///
/// Contains zero function pointers and zero scope-table pointers so metadata
/// and detection crates never link compiled lexers or tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SyntaxIdentity {
    /// Human-readable identifier (such as `"css"` or `"typescript"`).
    pub id: &'static str,
    /// Root `TextMate` scope this syntax implements (such as `"source.css"`).
    pub grammar_scope: &'static str,
    /// Whether this lexer can stop mid-line at host halts.
    pub halts: bool,
    /// Whether this lexer can pop its embedding host at root.
    pub pops_host: bool,
    /// Grammar scopes of other languages this lexer also reads directly
    /// (for example, PHP reads HTML).
    pub reads_scopes: &'static [&'static str],
}

/// Parameters passed to a handed-off lexer for one line segment.
pub struct HandOffCall<'a> {
    /// Reusable language scratch storage.
    pub scratch: &'a mut HandOffScratch,
    /// Shared core scratch counters.
    pub core: &'a mut CoreScratch,
    /// Shared scope and state arena.
    pub arena: &'a mut Arena,
    /// Budget lent by the host engine for this call.
    pub limits: &'a Limits,
    /// Token buffer of the host line.
    pub out: &'a mut Vec<Token>,
    /// Limit report of the host line.
    pub report: &'a mut LineReport,
    /// Index in `out` where the host line's tokens start.
    pub first_token: usize,
    /// Root scope name of the host grammar (such as `"source.svelte"`).
    pub host_scope: &'a str,
    /// Line slice and anchor flags.
    pub line: Line<'a>,
    /// Saved state of the handed-off lexer.
    pub state: u32,
    /// Sorted halt starts listed before the hand-off include.
    pub before: &'a dyn Halt,
    /// Sorted halt starts listed after the hand-off include.
    pub after: &'a dyn Halt,
    /// Whether `before` and `after` are both empty.
    pub no_halts: bool,
}

impl fmt::Debug for HandOffCall<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HandOffCall")
            .field("host_scope", &self.host_scope)
            .field("state", &self.state)
            .field("no_halts", &self.no_halts)
            .finish_non_exhaustive()
    }
}

/// Executable descriptor for a hand-written lexer that a `TextMate` grammar
/// can hand off to.
///
/// Two descriptors compare equal when their [`SyntaxIdentity`] matches.
#[derive(Clone, Copy)]
pub struct HandOffTarget {
    /// Static identity metadata without function or table pointers.
    pub identity: SyntaxIdentity,
    /// Static scope tables needed by [`Arena`] to resolve this lexer's scopes.
    ///
    /// An empty slice means the target emits only dynamic scopes and never
    /// indexes into static scope tables.
    pub scope_tables: &'static [&'static [&'static str]],
    /// Creates the initial embedded state on top of `base` stack.
    pub start_embedded: fn(&mut Arena, u32) -> u32,
    /// Lexes one embedded segment until a host halt or line end.
    pub lex_handed: fn(HandOffCall<'_>) -> (Finished, Option<Stopped>),
}

impl PartialEq for HandOffTarget {
    fn eq(&self, other: &Self) -> bool {
        self.identity == other.identity
    }
}

impl Eq for HandOffTarget {}

impl Hash for HandOffTarget {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.identity.hash(state);
    }
}

impl fmt::Debug for HandOffTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HandOffTarget")
            .field("identity", &self.identity)
            .finish_non_exhaustive()
    }
}

/// A syntax that can be registered as a hand-off target in a `TextMate`
/// grammar set.
pub trait HandOff {
    /// Returns the static hand-off descriptor for this target.
    fn hand_off_target(self) -> HandOffTarget;
}

impl HandOff for HandOffTarget {
    fn hand_off_target(self) -> HandOffTarget {
        self
    }
}
