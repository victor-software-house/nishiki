//! Linking: a root grammar, the grammars its includes can name and the
//! languages lexed by hand become one flat [`Grammar`].
//!
//! It follows `oracle/engine-tables.ts` step for step, so the tables are
//! equal to its tables, numbering included:
//!
//! 1. It compiles rules depth first from the root, as vscode-textmate does. A
//!    rule takes its number when it is first reached. A rule object is compiled
//!    once, so a cycle of includes is followed once.
//! 2. It adds the root's injections, then the grammars that inject themselves
//!    into the root.
//! 3. It replaces each list's includes with the rules they stand for.
//! 4. It interns the scope names and the lists, and writes the tables.
//!
//! An include of another grammar's scope resolves in this order:
//!
//! 1. a language in the hand-off list, as a hand-off, even when the set
//!    contains its grammar;
//! 2. a grammar in the set;
//! 3. else the include is dropped, as vscode-textmate drops an include of a
//!    grammar it has not loaded.
//!
//! An include of one rule of another grammar, such as
//! `source.ruby#escaped_char`, resolves in the set, a handed grammar
//! included.
//! A handed grammar serves only such includes.

mod flatten;
mod resolve;
mod tables;

use std::collections::HashMap;
use std::{error, fmt};

use nishiki_core::HandOffTarget;

use super::{RuleId, Text, UnlinkedGrammar};
use crate::table::{Grammar, Matching, NONE};

/// How deep rules may include each other while the link compiles them.
///
/// The link recurses once per level.
/// A repository can chain any number of entries, each including the next,
/// with no JSON nesting for the parser's own limit to stop.
/// The bound keeps such a grammar from overflowing the stack of a 2 MiB
/// thread.
/// The deepest grammar Shiki 4.6.0 bundles, `typst`, reaches 63.
const MAX_DEPTH: usize = 256;

/// How many entries flattening may visit, over every list of a grammar.
///
/// A rule's list contains the rules of the containers it includes.
/// A chain of containers, each including the next, makes those lists grow
/// with the square of the chain's length.
/// The chain need not nest while it compiles, so [`MAX_DEPTH`] does not
/// bound it.
///
/// The grammar Shiki 4.6.0 bundles that visits the most, `typst`, visits
/// 217,673, about a nineteenth of the bound.
const MAX_FLATTEN_STEPS: usize = 1 << 22;

/// The most hand-offs a grammar can store.
/// The tokenizer looks a list's hand-off up as a `u8`, one load a step.
const MAX_HAND_OFFS: usize = 256;

/// Why a grammar did not link.
///
/// Each is a case `oracle/engine-tables.ts` refuses too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkError {
    /// A named target's lexer cannot halt, and the region it takes has
    /// rules beside the include or an end.
    /// The lexer would run past where they match.
    NoHalt(&'static str),
    /// The grammar contains more hand-offs than a `u8` can number.
    TooManyHandOffs,
    /// The grammar names more scopes than a scope reference can number.
    TooManyNames,
    /// Rules include each other more than `MAX_DEPTH` deep, as a
    /// repository whose every entry includes the next does.
    TooDeep,
    /// Following the includes visits more than `MAX_FLATTEN_STEPS` entries,
    /// as a long chain of containers does.
    TooLarge,
    /// Two hand-off targets in the same grammar carry different static scope
    /// tables.
    MixedScopeTables,
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkError::NoHalt(id) => {
                write!(
                    f,
                    "a hand-off's region has rules or an end where the {id} lexer cannot halt"
                )
            }
            LinkError::TooManyHandOffs => {
                write!(f, "the grammar holds more than {MAX_HAND_OFFS} hand-offs")
            }
            LinkError::TooManyNames => f.write_str("the grammar names too many scopes"),
            LinkError::TooDeep => {
                write!(f, "rules include each other more than {MAX_DEPTH} deep")
            }
            LinkError::TooLarge => {
                write!(
                    f,
                    "following the includes visits more than {MAX_FLATTEN_STEPS} entries"
                )
            }
            LinkError::MixedScopeTables => {
                f.write_str("hand-off targets use different static scope tables")
            }
        }
    }
}

impl error::Error for LinkError {}

/// Links `root` with the grammars of `set` into the engine's tables.
///
/// The tables are leaked, so the tokenizer can key its caches on their
/// address.
///
/// `handed` lists the targets whose grammars are handed off to their lexers.
/// With `None`, it is every target in `default_handed` whose grammar neither
/// `root` nor `set` applies, by `target.identity.grammar_scope`.
///
/// A target whose lexer cannot halt takes a region only when nothing there
/// needs a halt: no rules beside the include, and no end.
/// A Markdown fence's inner `while` rule is such a region.
/// With `None`, any other region hands nothing off.
/// A target named in `handed` refuses it with [`LinkError::NoHalt`].
///
/// A list that includes several handed grammars hands its region to one
/// target: the one whose `reads_scopes` covers all the others, else the first.
/// The other includes match nothing.
///
/// # Errors
///
/// Returns [`LinkError`] if linking exceeds depth, flatten, scope-name, or
/// hand-off bounds, or names a non-halting hand-off target where halts apply.
pub fn link(
    root: &UnlinkedGrammar,
    set: &[&UnlinkedGrammar],
    handed: Option<&[HandOffTarget]>,
    default_handed: &[HandOffTarget],
) -> Result<&'static Grammar, LinkError> {
    let scoped = |&target: &HandOffTarget| (target.identity.grammar_scope, target);
    let named = handed.is_some();
    let handed: Vec<(&str, HandOffTarget)> = match handed {
        Some(targets) => targets.iter().map(scoped).collect(),
        None => default_handed
            .iter()
            .map(scoped)
            .filter(|&(scope, _)| root.scope != scope && set.iter().all(|g| g.scope != scope))
            .collect(),
    };
    let mut docs: Vec<(&str, Source)> = Vec::new();
    let mut fragments: Vec<(&str, Source)> = Vec::new();
    for (index, grammar) in set.iter().enumerate() {
        let scope = &*grammar.scope;
        let into = if handed.iter().any(|&(s, _)| s == scope) {
            &mut fragments
        } else {
            &mut docs
        };
        upsert(into, scope, Source::Set(index));
    }
    upsert(&mut docs, &root.scope, Source::Root);
    let mut builder = Builder {
        root,
        set,
        docs,
        fragments,
        handed,
        named,
        rules: Vec::new(),
        patterns: Vec::new(),
        pattern_ids: HashMap::new(),
        roots: HashMap::new(),
        compiled: HashMap::new(),
        hand_offs: Vec::new(),
        depth: 0,
        too_deep: false,
    };
    let root_rule = builder.root(&root.scope).unwrap_or(NONE);
    let mut injections: Vec<(&str, usize)> = root
        .injections
        .iter()
        .map(|(selector, rule)| {
            let env = [&root.repository];
            (&**selector, builder.entry(Source::Root, *rule, &env))
        })
        .collect();
    let wrapped: Vec<&str> = root
        .patterns
        .iter()
        .filter_map(|&id| root.rules.get(id)?.include.as_deref())
        .filter(|include| {
            !include.is_empty()
                && !include.starts_with('#')
                && !include.starts_with('$')
                && !include.contains('#')
        })
        .collect();
    let docs = builder.docs.clone();
    for (scope, source) in docs {
        let grammar = builder.grammar(source);
        if scope == root.scope {
            continue;
        }
        let Some(selector) = &grammar.injection_selector else {
            continue;
        };
        let targeted = grammar
            .inject_to
            .iter()
            .any(|target| *target == root.scope || wrapped.contains(&&**target));
        if !targeted {
            continue;
        }
        if let Some(rule) = builder.root(scope) {
            injections.push((&**selector, rule));
        }
    }
    if builder.too_deep {
        return Err(LinkError::TooDeep);
    }
    builder.flatten()?;
    builder.finish(root_rule, &injections)
}

/// Puts `source` under `scope`, keeping the place of an earlier grammar of
/// the same scope, as a JavaScript `Map` does.
fn upsert<'a>(into: &mut Vec<(&'a str, Source)>, scope: &'a str, source: Source) {
    match into.iter_mut().find(|(s, _)| *s == scope) {
        Some(entry) => entry.1 = source,
        None => into.push((scope, source)),
    }
}

/// Where a grammar comes from: the root, or an index in the set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Source {
    /// The grammar being linked.
    Root,
    /// A grammar of the set, by index.
    Set(usize),
}

/// One entry of a list of rules while the link runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    /// A rule, by its number in the tables.
    Rule(usize),
    /// A hand-off, by its index in [`Builder::hand_offs`].
    HandOff(usize),
}

/// A rule while the link runs.
#[derive(Debug)]
struct PendingRule<'a> {
    /// How the rule matches text.
    matching: Matching,
    /// The scopes of its text.
    name: &'a [Text],
    /// The scopes of the rules inside it.
    content_name: &'a [Text],
    /// Its `begin` or `match` pattern, or [`NONE`].
    begin: usize,
    /// Its `end` pattern, or [`NONE`].
    end: usize,
    /// Its `while` pattern, or [`NONE`].
    until: usize,
    /// The groups of its `begin` or `match` pattern.
    captures: Vec<PendingCapture<'a>>,
    /// The groups of its `end` or `while` pattern.
    end_captures: Vec<PendingCapture<'a>>,
    /// Its list: includes followed once [`Builder::flatten`] has run.
    patterns: Vec<Entry>,
    /// Whether it applies its end after its patterns.
    apply_end_last: bool,
    /// Whether its list dropped an include.
    missing: bool,
}

/// A capture group while the link runs.
#[derive(Debug)]
struct PendingCapture<'a> {
    /// The group's number, or [`NONE`].
    index: usize,
    /// The scopes of its text.
    name: &'a [Text],
    /// The scopes of the rules inside it.
    content_name: &'a [Text],
    /// The rule that lexes its text again, or [`NONE`].
    retokenize: usize,
}

/// The state of one link.
struct Builder<'a> {
    /// The grammar being linked.
    root: &'a UnlinkedGrammar,
    /// The grammars an include can name.
    set: &'a [&'a UnlinkedGrammar],
    /// The grammars whose whole rules an include can reach, by scope, in the
    /// order of the set.
    docs: Vec<(&'a str, Source)>,
    /// The handed grammars, which serve includes of one of their rules.
    fragments: Vec<(&'a str, Source)>,
    /// The scopes whose include is a hand-off, with the target.
    handed: Vec<(&'a str, HandOffTarget)>,
    /// Whether the caller named the handed targets.
    /// A named target must take each region that includes its grammar.
    named: bool,
    /// The rules, by number.
    rules: Vec<PendingRule<'a>>,
    /// The patterns, by number.
    patterns: Vec<&'a str>,
    /// The number of each pattern's text.
    pattern_ids: HashMap<&'a str, usize>,
    /// The root rule of each grammar compiled so far, by scope.
    roots: HashMap<&'a str, usize>,
    /// The number of each rule object compiled so far.
    compiled: HashMap<(Source, RuleId), usize>,
    /// The target of each hand-off.
    hand_offs: Vec<HandOffTarget>,
    /// How many rules and grammar roots are being compiled, one inside the
    /// other.
    depth: usize,
    /// Whether the compilation went past [`MAX_DEPTH`].
    too_deep: bool,
}
