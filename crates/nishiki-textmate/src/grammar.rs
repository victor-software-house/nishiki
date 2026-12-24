//! Grammars a caller brings: `TextMate` grammars in Shiki's JSON form, compiled
//! at run time or loaded from bytes a build script wrote.
//!
//! - [`Grammar`] is a handle to one compiled grammar, interned for the process.
//! - [`Grammars`] is the set an include can name.
//! - [`Highlighter::for_grammar`] links a grammar with a set into the engine's
//!   tables, interned for the process too.

mod bytes;
#[cfg(feature = "codegen")]
mod tokens;

use std::collections::HashMap;
use std::error::Error as StdError;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::{fmt, mem, ptr};

use nishiki_core::__internal::arena::Arena;
use nishiki_core::__internal::highlighter::{LinkableSyntax, SealedSyntax, lex_line};
use nishiki_core::{HandOff, HandOffTarget, Highlighter, LineReport, State, Syntax, Token};

use crate::compile::link::{LinkError, link};
use crate::compile::{CompileError, UnlinkedGrammar, compile};
use crate::table;
use crate::tokenizer::{self, TextMateScratch};

/// A compiled `TextMate` grammar.
///
/// It is a handle: copying it copies no tables.
/// Two handles are equal when they name one compiled grammar.
///
/// Loading the same text twice returns the first handle.
/// A grammar loaded once from JSON and once from bytes gets two handles,
/// with the same output.
///
/// Every distinct grammar, and every table linked from it, stays in memory
/// until the process ends.
/// So a caller loads each grammar once and keeps the handle.
/// A service that loads grammars from untrusted input needs its own bound on
/// how many it loads.
#[derive(Clone, Copy)]
pub struct Grammar(&'static UnlinkedGrammar);

impl Grammar {
    /// Compiles `json`, a grammar in the form Shiki and VS Code use.
    ///
    /// A pattern the engine cannot compile is not an error.
    /// It never matches, as in vscode-textmate.
    ///
    /// # Errors
    ///
    /// When `json` is not JSON, or has no string `scopeName`.
    pub fn from_json(json: &str) -> Result<Self, GrammarError> {
        if let Some(&compiled) = loaded_grammars().json.get(json) {
            return Ok(Self(compiled));
        }
        let compiled = compile(json).map_err(|error| GrammarError(Reason::Compile(error)))?;
        let interned = *loaded_grammars()
            .json
            .entry(json.into())
            .or_insert_with(|| Box::leak(Box::new(compiled)));
        Ok(Self(interned))
    }

    /// Loads a grammar from the bytes [`Grammar::to_bytes`] wrote.
    ///
    /// It parses no JSON.
    /// It checks every length and index before it trusts the tables.
    ///
    /// # Errors
    ///
    /// When the bytes come from another format version, are cut short, or
    /// hold a length or index out of range.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, GrammarError> {
        if let Some(&compiled) = loaded_grammars().bytes.get(bytes) {
            return Ok(Self(compiled));
        }
        let compiled = bytes::read(bytes).map_err(GrammarError)?;
        let interned = *loaded_grammars()
            .bytes
            .entry(bytes.into())
            .or_insert_with(|| Box::leak(Box::new(compiled)));
        Ok(Self(interned))
    }

    /// The grammar's compiled form as bytes, for a build script to write and
    /// [`Grammar::from_bytes`] to load.
    ///
    /// The bytes hold no other grammar it includes.
    #[must_use]
    pub fn to_bytes(self) -> Vec<u8> {
        bytes::write(self.0)
    }

    /// The grammar's root scope, such as `source.zig`.
    #[must_use]
    pub fn scope(self) -> &'static str {
        &self.0.scope
    }

    /// The grammar as its JSON reads, before any include is linked.
    #[doc(hidden)]
    #[must_use]
    pub fn unlinked(self) -> &'static UnlinkedGrammar {
        self.0
    }
}

/// The format of the tokens that `Grammar`'s `ToTokens` writes.
///
/// The tokens name it, so tokens from a nishiki with another format fail to
/// compile, and no program runs with tables it cannot read.
pub const FORMAT_1: () = ();

/// The handle to a grammar the tokens of `Grammar`'s `ToTokens` hold in a
/// `static`.
///
/// It checks nothing, unlike [`Grammar::from_bytes`].
/// A model the compiler did not write still links without a panic:
///
/// - the linker looks every rule up by index with `get`, so an index past the
///   last rule gives a rule that matches nothing;
/// - its depth bound turns a rule that names itself into a link error.
#[must_use]
pub const fn static_grammar(unlinked: &'static UnlinkedGrammar) -> Grammar {
    Grammar(unlinked)
}

impl PartialEq for Grammar {
    fn eq(&self, other: &Self) -> bool {
        ptr::eq(self.0, other.0)
    }
}

impl Eq for Grammar {}

impl Hash for Grammar {
    fn hash<H: Hasher>(&self, state: &mut H) {
        ptr::hash(self.0, state);
    }
}

impl fmt::Debug for Grammar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Grammar").field(&self.0.scope).finish()
    }
}

/// The grammars an include can name, by root scope.
///
/// An include of a whole grammar resolves in this order:
///
/// 1. a target named with [`Grammars::hand_off`], whose lexer takes the region,
///    even when the set contains its grammar;
/// 2. a grammar in the set;
/// 3. with no target named explicitly, any default hand-off target configured
///    with [`Grammars::with_default_hand_offs`];
/// 4. else nothing: the include matches nothing, as in vscode-textmate.
///
/// An include of one rule of a grammar, such as `source.ruby#escaped_char`,
/// always resolves in the set.
///
/// A list of rules that includes the grammars of several hand-off targets
/// hands its region to one of them: the target whose `reads_scopes` covers all
/// others, else the first.
/// The other includes match nothing.
///
/// Some lexers cannot stop inside a line for the grammar.
/// Such a target takes a region only when nothing there needs it to stop.
/// The region then has no rules beside the include and no end pattern, as in
/// a Markdown fence.
///
/// - With no target named, any other region hands nothing off.
/// - A target named with [`Grammars::hand_off`] makes such a grammar fail.
#[derive(Clone, Debug, Default)]
pub struct Grammars {
    /// The grammars, in the order they were first inserted.
    entries: Vec<Grammar>,
    /// The targets named with [`Grammars::hand_off`], in the order named;
    /// `None` before the first.
    handed: Option<Vec<HandOffTarget>>,
    /// Default hand-off targets used when `handed` is `None`.
    default_handed: &'static [HandOffTarget],
}

impl Grammars {
    /// An empty set with no default hand-off targets.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty set whose unresolved whole-grammar includes fall back to
    /// `targets` until [`Grammars::hand_off`] is called.
    #[must_use]
    pub const fn with_default_hand_offs(targets: &'static [HandOffTarget]) -> Self {
        Self {
            entries: Vec::new(),
            handed: None,
            default_handed: targets,
        }
    }

    /// Adds `grammar` to the set.
    /// It returns the grammar with the same scope that it replaced, if any.
    pub fn insert(&mut self, grammar: Grammar) -> Option<Grammar> {
        if let Some(held) = self
            .entries
            .iter_mut()
            .find(|held| held.scope() == grammar.scope())
        {
            Some(mem::replace(held, grammar))
        } else {
            self.entries.push(grammar);
            None
        }
    }

    /// The grammar whose root scope is `scope`, if the set contains one.
    #[must_use]
    pub fn get(&self, scope: &str) -> Option<Grammar> {
        self.entries
            .iter()
            .copied()
            .find(|grammar| grammar.scope() == scope)
    }

    /// Names `target` to lex by hand where a grammar includes its whole
    /// grammar.
    ///
    /// Once any target is named, only named targets are lexed by hand.
    pub fn hand_off(&mut self, target: impl HandOff) {
        let target = target.hand_off_target();
        let handed = self.handed.get_or_insert_with(Vec::new);
        if !handed.contains(&target) {
            handed.push(target);
        }
    }
}

impl FromIterator<Grammar> for Grammars {
    fn from_iter<I: IntoIterator<Item = Grammar>>(iter: I) -> Self {
        let mut set = Self::new();
        set.extend(iter);
        set
    }
}

impl Extend<Grammar> for Grammars {
    fn extend<I: IntoIterator<Item = Grammar>>(&mut self, iter: I) {
        for grammar in iter {
            let _ = self.insert(grammar);
        }
    }
}

/// Coarse category of a [`GrammarError`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum GrammarErrorReason {
    /// The JSON grammar could not be compiled.
    Compile,
    /// The input bytes do not start with the compiled-grammar magic header.
    InvalidFormat,
    /// The input bytes were produced by an incompatible format version.
    UnsupportedVersion,
    /// The input bytes are truncated or hold an out-of-range value.
    Malformed,
    /// Linking the grammar against the grammar set failed.
    Link,
}

/// A grammar that could not be loaded or linked.
#[derive(Debug)]
pub struct GrammarError(Reason);

impl GrammarError {
    /// Coarse category describing why grammar loading or linking failed.
    #[must_use]
    pub fn reason(&self) -> GrammarErrorReason {
        match &self.0 {
            Reason::Compile(_) => GrammarErrorReason::Compile,
            Reason::NotGrammarBytes => GrammarErrorReason::InvalidFormat,
            Reason::Version {
                found: _,
                expected: _,
            } => GrammarErrorReason::UnsupportedVersion,
            Reason::Malformed { at: _ } => GrammarErrorReason::Malformed,
            Reason::Link(_) => GrammarErrorReason::Link,
        }
    }

    /// Internal failure detail, for workspace tests.
    #[doc(hidden)]
    #[must_use]
    pub fn detail(&self) -> &Reason {
        &self.0
    }
}

/// What went wrong, kept hidden so new reasons break no caller.
#[doc(hidden)]
#[derive(Debug)]
pub enum Reason {
    /// The JSON did not compile.
    Compile(CompileError),
    /// The bytes do not start with the format's magic.
    NotGrammarBytes,
    /// The bytes come from another format version.
    Version { found: u32, expected: u32 },
    /// The bytes are cut short, or hold a value out of range, at this offset.
    Malformed { at: usize },
    /// The grammar and the set did not link.
    Link(LinkError),
}

impl fmt::Display for GrammarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Reason::Compile(error) => write!(f, "the grammar did not compile: {error}"),
            Reason::NotGrammarBytes => f.write_str("the bytes are not a compiled grammar"),
            Reason::Version { found, expected } => write!(
                f,
                "the bytes are format version {found}, and this nishiki reads version {expected}"
            ),
            Reason::Malformed { at } => write!(f, "the bytes are malformed at offset {at}"),
            Reason::Link(error) => write!(f, "the grammar did not link: {error}"),
        }
    }
}

impl StdError for GrammarError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match &self.0 {
            Reason::Compile(error) => Some(error),
            Reason::Link(error) => Some(error),
            Reason::NotGrammarBytes
            | Reason::Version {
                found: _,
                expected: _,
            }
            | Reason::Malformed { at: _ } => None,
        }
    }
}

/// The grammars loaded in this process, by the text they were loaded from.
#[derive(Default)]
struct LoadedGrammars {
    json: HashMap<Box<str>, &'static UnlinkedGrammar>,
    bytes: HashMap<Box<[u8]>, &'static UnlinkedGrammar>,
}

/// Every grammar this process loaded.
static LOADED: LazyLock<Mutex<LoadedGrammars>> = LazyLock::new(Mutex::default);

/// The loaded grammars, locked.
///
/// Each change to the maps is one insert.
/// A thread that panicked while it held the lock therefore left them whole.
/// A poisoned lock is still read.
fn loaded_grammars() -> MutexGuard<'static, LoadedGrammars> {
    LOADED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Full hand-off target key for [`LinkKey`], covering identity, static scope
/// tables, and callback pointers so distinct custom lexers with matching
/// identities never collide in [`LINKED_TABLES`].
struct TargetKey(HandOffTarget);

impl TargetKey {
    #[expect(
        clippy::as_conversions,
        reason = "compares and hashes function-pointer identity as an opaque pointer"
    )]
    fn start_addr(&self) -> *const () {
        self.0.start_embedded as *const ()
    }

    #[expect(
        clippy::as_conversions,
        reason = "compares and hashes function-pointer identity as an opaque pointer"
    )]
    fn lex_addr(&self) -> *const () {
        self.0.lex_handed as *const ()
    }
}

impl PartialEq for TargetKey {
    fn eq(&self, other: &Self) -> bool {
        self.0.identity == other.0.identity
            && (ptr::eq(self.0.scope_tables, other.0.scope_tables)
                || self.0.scope_tables == other.0.scope_tables)
            && ptr::eq(self.start_addr(), other.start_addr())
            && ptr::eq(self.lex_addr(), other.lex_addr())
    }
}

impl Eq for TargetKey {}

impl Hash for TargetKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.identity.hash(state);
        self.0.scope_tables.hash(state);
        self.start_addr().hash(state);
        self.lex_addr().hash(state);
    }
}

/// What a link reads: the root, every grammar of the set in order, and the
/// targets named or defaulted for hand-offs.
///
/// The whole set is the key and extends past the grammars the link reached.
/// A scope the link looked up and missed changes the tables too, as does a
/// grammar that injects itself into the root.
#[derive(PartialEq, Eq, Hash)]
struct LinkKey {
    root: Grammar,
    set: Vec<Grammar>,
    handed: Option<Vec<TargetKey>>,
    default_handed: Vec<TargetKey>,
}

impl LinkKey {
    /// The key of linking `root` with `grammars`.
    fn new(root: Grammar, grammars: &Grammars) -> Self {
        Self {
            root,
            set: grammars.entries.clone(),
            handed: grammars
                .handed
                .as_ref()
                .map(|targets| targets.iter().copied().map(TargetKey).collect()),
            default_handed: if grammars.handed.is_some() {
                Vec::new()
            } else {
                grammars
                    .default_handed
                    .iter()
                    .copied()
                    .map(TargetKey)
                    .collect()
            },
        }
    }
}

/// One key's linked table, empty until a link of that key succeeds.
///
/// A thread holds its lock while it links.
/// Another thread that links the same key waits for that table.
type LinkedTable = Arc<Mutex<Option<&'static table::Grammar>>>;

/// Every table this process linked, by what the link read.
static LINKED_TABLES: LazyLock<Mutex<HashMap<LinkKey, LinkedTable>>> =
    LazyLock::new(Mutex::default);

/// The engine's table for `root` linked with `grammars`, linked once per
/// process for each [`LinkKey`].
///
/// The lock on every key is held only to find or add the key's
/// [`LinkedTable`].
/// The link runs under that key's own lock.
///
/// - Links of other keys never wait for it.
/// - Two links of one key end with one table, so no second table leaks.
///
/// A link that fails removes the key's entry, so a set that never links
/// keeps no memory.
///
/// - It removes the entry only while it is still the one the link held.
/// - It takes the shared lock while it contains the key's own. No thread takes
///   them the other way round, so they cannot deadlock.
fn linked_table(
    root: Grammar,
    grammars: &Grammars,
) -> Result<&'static table::Grammar, GrammarError> {
    let slot = Arc::clone(
        LINKED_TABLES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(LinkKey::new(root, grammars))
            .or_default(),
    );
    let mut table = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(linked) = *table {
        return Ok(linked);
    }
    let set: Vec<&UnlinkedGrammar> = grammars.entries.iter().map(|grammar| grammar.0).collect();
    match link(
        root.0,
        &set,
        grammars.handed.as_deref(),
        grammars.default_handed,
    ) {
        Ok(linked) => {
            *table = Some(linked);
            drop(table);
            Ok(linked)
        }
        Err(error) => {
            let key = LinkKey::new(root, grammars);
            let mut tables = LINKED_TABLES.lock().unwrap_or_else(PoisonError::into_inner);
            if tables
                .get(&key)
                .is_some_and(|entry| Arc::ptr_eq(entry, &slot))
            {
                tables.remove(&key);
            }
            drop(tables);
            drop(table);
            Err(GrammarError(Reason::Link(error)))
        }
    }
}

/// What a grammar highlighter lexes with: its grammar, and the table linked
/// from it.
#[derive(Clone, Copy, Debug)]
pub struct GrammarLexer {
    grammar: Grammar,
    /// The fidelity check reads its patterns, to list those the regex
    /// compiler refused.
    #[doc(hidden)]
    pub table: &'static table::Grammar,
}

impl Syntax for Grammar {}

impl SealedSyntax for Grammar {
    type Lexer = GrammarLexer;
    type Scratch = TextMateScratch;

    #[inline]
    fn scope_tables(lexer: GrammarLexer) -> &'static [&'static [&'static str]] {
        lexer.table.scope_tables
    }

    #[inline]
    fn start(lexer: GrammarLexer, arena: &mut Arena, base: u32) -> u32 {
        tokenizer::start(arena, lexer.table, base)
    }

    fn line(
        highlighter: &mut Highlighter<Self>,
        line: &str,
        state: &mut State,
        out: &mut Vec<Token>,
    ) -> LineReport {
        lex_line(highlighter, line, state, out, |lexer, cx, text, from| {
            tokenizer::lex_linked(cx, lexer.table, text, from)
        })
    }
}

impl LinkableSyntax for Grammar {
    type Set = Grammars;
    type Error = GrammarError;

    fn link(self, set: &Grammars) -> Result<GrammarLexer, GrammarError> {
        let table = linked_table(self, set)?;
        Ok(GrammarLexer {
            grammar: self,
            table,
        })
    }

    fn from_linked(lexer: GrammarLexer) -> Self {
        lexer.grammar
    }
}

#[cfg(test)]
mod tests;
