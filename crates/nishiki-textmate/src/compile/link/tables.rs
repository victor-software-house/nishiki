//! Scope, list, and hand-off interning, and leaking the final [`Grammar`].

use std::{collections::HashMap, ptr, sync::OnceLock};

use nishiki_core::HandOffTarget;

use super::{Builder, Entry, LinkError, MAX_HAND_OFFS, PendingCapture, PendingRule};
use crate::{
    compile::Text,
    regex::Regex,
    table::{
        Capture, DYNAMIC_NAME, Folding, Grammar, HandOff, Injection, List, Matching, NONE, Pattern,
        Rule,
    },
};

/// The most memory, in bytes, that the lazy deterministic finite automaton of
/// one of a linked grammar's scanners may store in a cache.
/// It is the 4 MiB that `oracle/engine-tables.ts` writes by default.
const DFA_CACHE: usize = 1 << 22;

/// A hand-off while its tables are written.
#[derive(Debug)]
struct PendingHandOff {
    /// The list that contained the include.
    list: usize,
    /// The linked hand-off entry.
    hand_off: HandOff,
}

impl Builder<'_> {
    /// Interns the names and lists, and writes the tables.
    ///
    /// Nothing is leaked until no step can fail, so a refused grammar keeps
    /// no memory.
    pub(super) fn finish(
        self,
        root: usize,
        injections: &[(&str, usize)],
    ) -> Result<&'static Grammar, LinkError> {
        let mut tables = Tables::default();
        let mut parts = Vec::with_capacity(self.rules.len());
        for pending in &self.rules {
            parts.push((
                tables.names_of(pending.name)?,
                tables.names_of(pending.content_name)?,
                tables.captures(&pending.captures)?,
                tables.captures(&pending.end_captures)?,
                tables.list_of(&self, pending)?,
            ));
        }
        if tables.hand_offs.len() > MAX_HAND_OFFS {
            return Err(LinkError::TooManyHandOffs);
        }
        let mut scope_tables: &'static [&'static [&'static str]] = &[];
        for hand_off in &tables.hand_offs {
            let next = hand_off.hand_off.target.scope_tables;
            if next.is_empty() {
                continue;
            }
            if scope_tables.is_empty() {
                scope_tables = next;
            } else if !ptr::eq(next, scope_tables) && next != scope_tables {
                return Err(LinkError::MixedScopeTables);
            }
        }
        let rules = self
            .rules
            .iter()
            .zip(parts)
            .map(|(pending, parts)| {
                build_rule(
                    (
                        pending.matching,
                        pending.begin,
                        pending.end,
                        pending.until,
                        pending.apply_end_last,
                    ),
                    parts,
                )
            })
            .collect();
        let list_hand_offs = tables.list_hand_offs();
        let handing = self.handing_captures();
        let folding = if self.patterns.iter().any(|p| Regex::lean_differs(p)) {
            Folding::Differs
        } else {
            Folding::Same
        };
        let grammar = Grammar {
            scope: leak_str(&self.root.scope),
            names: leak(tables.names.iter().map(|name| leak_str(name)).collect()),
            rules: leak(rules),
            lists: leak(
                tables
                    .lists
                    .into_iter()
                    .map(|l| List::new(leak(l)))
                    .collect(),
            ),
            injections: leak(
                injections
                    .iter()
                    .map(|&(selector, rule)| Injection {
                        selector: leak_str(selector),
                        rule,
                    })
                    .collect(),
            ),
            patterns: leak(
                self.patterns
                    .iter()
                    .map(|p| Pattern::new(leak_str(p)))
                    .collect(),
            ),
            root,
            hand_offs: leak(tables.hand_offs.into_iter().map(|h| h.hand_off).collect()),
            scope_tables,
            list_hand_offs: leak(list_hand_offs),
            handing_captures: leak(handing),
            dfa_cache: DFA_CACHE,
            folding,
            cells: OnceLock::new(),
            full_cells: OnceLock::new(),
        };
        Ok(Box::leak(Box::new(grammar)))
    }
}

/// The interned names, lists and hand-offs, as `oracle/engine-tables.ts`
/// numbers them while it writes the rules.
#[derive(Default)]
struct Tables {
    /// The scope names.
    names: Vec<String>,
    /// The number of each scope name.
    name_ids: HashMap<String, usize>,
    /// The lists of rules.
    lists: Vec<Vec<usize>>,
    /// The number of each list, by its hand-off and its rules.
    list_ids: HashMap<(Option<usize>, Vec<usize>), usize>,
    /// The hand-offs.
    hand_offs: Vec<PendingHandOff>,
}

impl Tables {
    /// The references of `names`. The top bit marks a name built from a
    /// match's groups.
    fn names_of(&mut self, names: &[Text]) -> Result<Vec<u16>, LinkError> {
        let mut out = Vec::with_capacity(names.len());
        for name in names {
            let next = self.names.len();
            let id = *self.name_ids.entry(name.to_string()).or_insert(next);
            if id == next {
                self.names.push(name.to_string());
            }
            let id = u16::try_from(id)
                .ok()
                .filter(|&id| id < DYNAMIC_NAME)
                .ok_or(LinkError::TooManyNames)?;
            out.push(if name.contains('$') { id | DYNAMIC_NAME } else { id });
        }
        Ok(out)
    }

    /// For each list, the index of the hand-off whose include stood in it.
    /// Empty when the grammar hands nothing off.
    fn list_hand_offs(&self) -> Vec<Option<u8>> {
        if self.hand_offs.is_empty() {
            return Vec::new();
        }
        (0..self.lists.len())
            .map(|list| {
                let index = self.hand_offs.iter().position(|h| h.list == list)?;
                u8::try_from(index).ok()
            })
            .collect()
    }

    /// The groups of `captures`, with their names interned.
    fn captures(
        &mut self,
        captures: &[PendingCapture<'_>],
    ) -> Result<Vec<OwnedCapture>, LinkError> {
        let mut out = Vec::with_capacity(captures.len());
        for capture in captures {
            out.push(OwnedCapture {
                index: capture.index,
                name: self.names_of(capture.name)?,
                content_name: self.names_of(capture.content_name)?,
                retokenize: capture.retokenize,
            });
        }
        Ok(out)
    }

    /// The number of the list of `rules`, apart from any list with a
    /// hand-off when `hand_off` is one.
    fn plain(&mut self, rules: Vec<usize>, hand_off: Option<usize>) -> usize {
        let next = self.lists.len();
        let key = (hand_off, rules);
        if let Some(&id) = self.list_ids.get(&key) {
            return id;
        }
        self.lists.push(key.1.clone());
        self.list_ids.insert(key, next);
        next
    }

    /// The number of `owner`'s list.
    ///
    /// A list with a hand-off contains the rules before the include, then the
    /// rules after it.
    /// It stays apart from a plain list with the same rules.
    /// The hand-off names the list and its two parts.
    fn list_of(
        &mut self,
        builder: &Builder<'_>,
        owner: &PendingRule<'_>,
    ) -> Result<usize, LinkError> {
        let target_of = |entry: &Entry| match *entry {
            Entry::HandOff(index) => builder.hand_offs.get(index).copied(),
            Entry::Rule(_) => None,
        };
        let targets: Vec<HandOffTarget> = owner.patterns.iter().filter_map(target_of).collect();
        let reads_the_others = |entry: &Entry| {
            target_of(entry).is_some_and(|target| {
                targets.iter().all(|other| {
                    *other == target
                        || target
                            .identity
                            .reads_scopes
                            .contains(&other.identity.grammar_scope)
                })
            })
        };
        let taker = owner
            .patterns
            .iter()
            .position(reads_the_others)
            .or_else(|| {
                owner
                    .patterns
                    .iter()
                    .position(|entry| matches!(entry, Entry::HandOff(_)))
            });
        match taker {
            Some(at) => self.handing(builder, owner, at),
            None => Ok(self.plain(rules_of(&owner.patterns), None)),
        }
    }

    /// The number of `owner`'s list, whose entry `at` is the hand-off that
    /// takes the region.
    /// The list's other hand-offs match nothing.
    fn handing(
        &mut self,
        builder: &Builder<'_>,
        owner: &PendingRule<'_>,
        at: usize,
    ) -> Result<usize, LinkError> {
        let (before, rest) = owner.patterns.split_at(at);
        let Some((&Entry::HandOff(hand_off), after)) = rest.split_first() else {
            return Ok(self.plain(rules_of(&owner.patterns), None));
        };
        let (before, after) = (rules_of(before), rules_of(after));
        let mut halts: Vec<usize> = before
            .iter()
            .chain(&after)
            .filter_map(|&id| builder.rules.get(id).map(|rule| rule.begin))
            .collect();
        if owner.matching == Matching::BeginEnd {
            halts.push(owner.end);
        }
        let target = builder
            .hand_offs
            .get(hand_off)
            .copied()
            .ok_or(LinkError::TooManyHandOffs)?;
        let has_halts = halts
            .iter()
            .any(|&pattern| builder.patterns.get(pattern).is_some());
        if has_halts && !target.identity.halts {
            if !builder.named {
                return Ok(self.plain(rules_of(&owner.patterns), None));
            }
            return Err(LinkError::NoHalt(target.identity.id));
        }
        let before_list = self.plain(before.clone(), None);
        let after_list = self.plain(after.clone(), None);
        let found = self.hand_offs.iter().position(|h| {
            h.hand_off.target == target
                && h.hand_off.before == before_list
                && h.hand_off.after == after_list
        });
        let row = found.unwrap_or(self.hand_offs.len());
        if found.is_none() {
            self.hand_offs.push(PendingHandOff {
                list: NONE,
                hand_off: HandOff {
                    target,
                    before: before_list,
                    after: after_list,
                },
            });
        }
        let mut joined = before;
        joined.extend(after);
        let list = self.plain(joined, Some(row));
        if let Some(entry) = self.hand_offs.get_mut(row) {
            entry.list = list;
        }
        Ok(list)
    }
}

/// The rules of `entries`, without their hand-offs.
fn rules_of(entries: &[Entry]) -> Vec<usize> {
    entries
        .iter()
        .filter_map(|entry| match *entry {
            Entry::Rule(id) => Some(id),
            Entry::HandOff(_) => None,
        })
        .collect()
}

/// A capture group with its names interned, before it is leaked.
struct OwnedCapture {
    /// The group's number, or [`NONE`].
    index: usize,
    /// The references of the scopes of its text.
    name: Vec<u16>,
    /// The references of the scopes of the rules inside it.
    content_name: Vec<u16>,
    /// The rule that lexes its text again, or [`NONE`].
    retokenize: usize,
}

/// Builds one linked [`Rule`] from its pending scalar fields and interned
/// parts.
fn build_rule(
    (matching, begin, end, until, apply_end_last): (Matching, usize, usize, usize, bool),
    (name, content_name, captures, end_captures, list): (
        Vec<u16>,
        Vec<u16>,
        Vec<OwnedCapture>,
        Vec<OwnedCapture>,
        usize,
    ),
) -> Rule {
    Rule {
        matching,
        name: leak(name),
        content_name: leak(content_name),
        begin,
        end,
        until,
        captures: leak_captures(captures),
        end_captures: leak_captures(end_captures),
        list,
        apply_end_last,
    }
}

/// The groups of `captures` as the engine reads them, on the heap, for the
/// rest of the process.
fn leak_captures(captures: Vec<OwnedCapture>) -> &'static [Capture] {
    leak(
        captures
            .into_iter()
            .map(|capture| Capture {
                index: capture.index,
                name: leak(capture.name),
                content_name: leak(capture.content_name),
                retokenize: capture.retokenize,
            })
            .collect(),
    )
}

/// `items` on the heap, for the rest of the process.
fn leak<T>(items: Vec<T>) -> &'static [T] {
    Box::leak(items.into_boxed_slice())
}

/// A copy of `text` on the heap, for the rest of the process.
fn leak_str(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}
