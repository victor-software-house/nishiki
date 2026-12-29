//! Capture-list rule registration for [`Walk`]: `Rules`, `NamedRules`,
//! `OwnerNamed`, and `IncludeNamed`.

use std::{
    collections::{HashMap, HashSet},
    ptr,
};

use nishiki_textmate::__internal::compile::{RuleId, UnlinkedCapture, UnlinkedGrammar};

use super::{
    Opened, Scope, Walk,
    text::{entry, pascal, scope_parts, shape},
};
use crate::unstable::codegen::{
    error::GenerateError,
    tables::{CaptureLists, CaptureNames, External, HandCapture, RuleTables},
};

/// One [`CaptureLists::OwnerNamed`] capture list recorded in pass 1 for pass 2
/// re-expansion and re-deduplication.
#[derive(Debug)]
pub(super) struct OwnerCapture<'a> {
    pattern: usize,
    group: u8,
    grammar: &'a UnlinkedGrammar,
    prefix: &'static str,
    capture_lists_mode: CaptureLists,
    capture_names_mode: CaptureNames,
    list: &'a [RuleId],
    name: String,
    repositories: Vec<Scope<'a>>,
}

/// Deduplication key and optional explicit rule id for a capture list.
struct CaptureKey {
    /// Repository scope and serialized shape of the capture list.
    cache_key: (Vec<usize>, String),
    /// Explicit rule id, or `None` to assign `Nested<n>`.
    named_id: Option<String>,
}

/// Result of looking up or computing a capture list's key.
enum CaptureLookup {
    /// Already registered at this rule index.
    Existing(usize),
    /// Not yet registered; key and optional explicit id for registration.
    New(CaptureKey),
}

impl<'a> Walk<'a> {
    /// Adds a rule for each capture whose own pattern list is new, in group
    /// order, when the language reads such lists as rules, and returns sorted
    /// `(group, rule_index)` pairs.
    pub(super) fn captures(
        &mut self,
        captures: Option<&[UnlinkedCapture]>,
        owner: &str,
    ) -> Result<Vec<(u8, usize)>, GenerateError> {
        match self.capture_lists_mode {
            CaptureLists::ByHand => Ok(Vec::new()),
            CaptureLists::Rules
            | CaptureLists::NamedRules
            | CaptureLists::OwnerNamed
            | CaptureLists::IncludeNamed => {
                let mut groups = captures
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|capture| Some((capture.index?, capture.rule)))
                    .filter(|&(_, rule)| {
                        self.grammar.rules.get(rule).is_some_and(|r| r.has_patterns)
                    })
                    .collect::<Vec<_>>();
                groups.sort_by_key(|&(group, _)| group);
                let mut out = Vec::with_capacity(groups.len());
                for (group, rule) in groups {
                    let Ok(group_u8) = u8::try_from(group) else {
                        return Err(GenerateError::CaptureGroupOutOfRange {
                            id: owner.to_owned(),
                            group,
                        });
                    };
                    let index = if self.capture_lists_mode == CaptureLists::OwnerNamed {
                        self.owner_capture_list(rule, owner, group)?
                    } else {
                        self.capture_list(rule)?
                    };
                    out.push((group_u8, index));
                }
                Ok(out)
            }
        }
    }

    /// Collects capture groups with nested patterns under
    /// [`CaptureLists::ByHand`], sorted ascending by group index.
    pub(super) fn hand_captures(&self, captures: Option<&[UnlinkedCapture]>) -> Vec<HandCapture> {
        if self.capture_lists_mode != CaptureLists::ByHand {
            return Vec::new();
        }
        let mut out: Vec<HandCapture> = captures
            .unwrap_or_default()
            .iter()
            .filter_map(|capture| {
                let group = u8::try_from(capture.index?).ok()?;
                let list = &self.grammar.rules.get(capture.rule)?.patterns;
                let &first_id = list.first()?;
                let first = self.grammar.rules.get(first_id)?;
                let child_scopes = list
                    .iter()
                    .filter_map(|&child| self.grammar.rules.get(child))
                    .flat_map(|child| scope_parts(&child.name, None))
                    .collect();
                Some(HandCapture {
                    group,
                    first_include: first.include.as_deref().map(str::to_owned),
                    first_match: first.matched.as_deref().map(str::to_owned),
                    child_scopes,
                })
            })
            .collect();
        out.sort_by_key(|entry| entry.group);
        out
    }

    /// Expands `capture` under [`CaptureLists::OwnerNamed`], naming its inline
    /// patterns `<owner>Capture<group>` and deduplicating rules by flattened
    /// pattern list.
    fn owner_capture_list(
        &mut self,
        capture: RuleId,
        owner: &str,
        group: usize,
    ) -> Result<usize, GenerateError> {
        let list: &'a [RuleId] = self
            .grammar
            .rules
            .get(capture)
            .map_or(&[], |rule| &rule.patterns);
        let ctx = format!("{owner}Capture{group}");
        let (patterns, trace) = self.with_trace(|walk| walk.rule_list(list, &ctx))?;
        let key = (
            patterns.clone(),
            trace.embed.as_ref().map(|(scope, _)| scope.clone()),
        );
        let index = if let Some(&existing) = self.owner_contexts.get(&key) {
            existing
        } else {
            let index = self.put_rule(&ctx, None, None, None)?;
            self.owner_contexts.insert(key, index);
            if let Some(rule) = self.tables.rules.get_mut(index) {
                rule.patterns = patterns;
            }
            self.apply_trace(index, trace);
            index
        };
        if let Some(&pattern) = self.patterns.get(owner)
            && let Ok(group_u8) = u8::try_from(group)
            && self.owner_capture_seen.insert((pattern, group_u8))
        {
            let Self {
                grammar,
                prefix,
                capture_lists_mode,
                capture_names_mode,
                repositories,
                owner_captures,
                own: _,
                others: _,
                language: _,
                tables: _,
                patterns: _,
                capture_lists: _,
                owner_contexts: _,
                contents: _,
                expanding: _,
                expanding_top_level: _,
                opened: _,
                owner_capture_seen: _,
                named_captures: _,
                nested_ids: _,
                rule_origins: _,
                pattern_captures: _,
                next_pending: _,
                used_sentinels: _,
                dropped_missing: _,
                saw_base: _,
                trace: _,
                lost_cache: _,
            } = self;
            owner_captures.push(OwnerCapture {
                pattern,
                group: group_u8,
                grammar,
                prefix,
                capture_lists_mode: *capture_lists_mode,
                capture_names_mode: *capture_names_mode,
                list,
                name: ctx,
                repositories: repositories.clone(),
            });
        }
        Ok(index)
    }

    /// Runs pass 2 of
    /// [`crate::unstable::codegen::tables::Reentry::WithinWalk`]: re-expands
    /// opened begin/end rules and re-expands + re-deduplicates
    /// [`CaptureLists::OwnerNamed`] capture contexts.
    pub(super) fn run_second_pass(
        &mut self,
        root_grammar: &'a UnlinkedGrammar,
        language: &RuleTables,
    ) -> Result<(), GenerateError> {
        let mut claimed: HashSet<String> = HashSet::new();
        let mut full_contexts: HashMap<(Vec<usize>, Option<String>), usize> = HashMap::new();
        let mut opened_idx = 0;
        let mut capture_idx = 0;
        while opened_idx < self.opened.len() || capture_idx < self.owner_captures.len() {
            if let Some(opened) = self.opened.get(opened_idx) {
                let rule_slot = opened.rule;
                let list = opened.list;
                let id = opened.id.clone();
                let repos = opened.repositories.clone();
                self.expanding.clear();
                self.expanding_top_level.clear();
                self.grammar = opened.grammar;
                self.prefix = opened.prefix;
                self.capture_lists_mode = opened.capture_lists_mode;
                self.capture_names_mode = opened.capture_names_mode;
                self.repositories = repos;
                let res = self.with_trace(|w| w.list(list, &id));
                self.grammar = root_grammar;
                self.prefix = "";
                self.capture_lists_mode = language.capture_lists;
                self.capture_names_mode = language.capture_names;
                self.repositories.clear();
                let (patterns, trace) = res?;
                if let Some(rule) = self.tables.rules.get_mut(rule_slot) {
                    rule.patterns = patterns;
                }
                self.apply_trace(rule_slot, trace);
                opened_idx += 1;
                continue;
            }
            let Some(capture) = self.owner_captures.get(capture_idx) else {
                break;
            };
            let pattern = capture.pattern;
            let group = capture.group;
            let list = capture.list;
            let name = capture.name.clone();
            let repos = capture.repositories.clone();
            self.expanding.clear();
            self.expanding_top_level.clear();
            self.grammar = capture.grammar;
            self.prefix = capture.prefix;
            self.capture_lists_mode = capture.capture_lists_mode;
            self.capture_names_mode = capture.capture_names_mode;
            self.repositories = repos;
            let res = self.with_trace(|w| w.rule_list(list, &name));
            self.grammar = root_grammar;
            self.prefix = "";
            self.capture_lists_mode = language.capture_lists;
            self.capture_names_mode = language.capture_names;
            self.repositories.clear();
            let (patterns, trace) = res?;
            let key = (
                patterns.clone(),
                trace.embed.as_ref().map(|(scope, _)| scope.clone()),
            );
            let target_rule = if let Some(&existing) = full_contexts.get(&key) {
                existing
            } else {
                let cur_rule = self.tables.patterns.get(pattern).and_then(|pat| {
                    pat.nested
                        .iter()
                        .find_map(|&(g, r)| (g == group).then_some(r))
                });
                let cur_id =
                    cur_rule.and_then(|r| self.tables.rules.get(r).map(|rule| rule.id.clone()));
                let rule_idx = match (cur_rule, cur_id) {
                    (Some(r), Some(ref id)) if !claimed.contains(id) => {
                        claimed.insert(id.clone());
                        r
                    }
                    _ => {
                        let fresh = format!("{name}X{}", claimed.len());
                        claimed.insert(fresh.clone());
                        self.put_rule(&fresh, None, None, None)?
                    }
                };
                if let Some(rule) = self.tables.rules.get_mut(rule_idx) {
                    rule.patterns = patterns;
                }
                self.apply_trace(rule_idx, trace);
                full_contexts.insert(key, rule_idx);
                rule_idx
            };
            if let Some(pat) = self.tables.patterns.get_mut(pattern) {
                for &mut (g, ref mut rule_slot) in &mut pat.nested {
                    if g == group {
                        *rule_slot = target_rule;
                    }
                }
            }
            capture_idx += 1;
        }
        Ok(())
    }

    /// Computes the rule id for `list` under [`CaptureLists::IncludeNamed`]:
    /// `Nested<Part1>And<Part2>` with a numeric suffix when already taken.
    fn include_named_id(&self, list: &[RuleId]) -> String {
        let parts: Vec<String> = list
            .iter()
            .filter_map(|&rule| self.grammar.rules.get(rule))
            .map(|obj| {
                obj.include.as_deref().map_or_else(
                    || {
                        if obj.matched.is_some() {
                            "Pattern".to_owned()
                        } else {
                            "Begin".to_owned()
                        }
                    },
                    |inc| {
                        pascal(
                            inc.strip_prefix('#').unwrap_or(inc),
                            self.language.key_spellings,
                        )
                    },
                )
            })
            .collect();
        let base = parts.join("And");
        let mut candidate = format!("Nested{base}");
        let mut suffix = self.capture_lists.len();
        while self.tables.rules.iter().any(|known| known.id == candidate) {
            candidate = format!("Nested{base}{suffix}");
            suffix += 1;
        }
        candidate
    }

    /// The rule of the pattern list of `capture`, which it adds the first
    /// time a list with its text is found, returning its rule index.
    ///
    /// A list of one [`External::CaptureRule`] include becomes that rule,
    /// with no patterns.
    /// Under [`CaptureLists::NamedRules`], a list of one include of a
    /// repository key takes the key's id.
    fn capture_list(&mut self, capture: RuleId) -> Result<usize, GenerateError> {
        let list: &'a [RuleId] = self
            .grammar
            .rules
            .get(capture)
            .map_or(&[], |rule| &rule.patterns);
        let lone = match *list {
            [only] => self
                .grammar
                .rules
                .get(only)
                .and_then(|rule| rule.include.as_deref()),
            _ => None,
        };
        let key = lone.and_then(|include| include.strip_prefix('#'));
        let mut text = String::new();
        for &rule in list {
            shape(self.grammar, rule, &mut text);
        }
        if let Some(External::CaptureRule { id }) = lone.and_then(|include| self.external(include))
        {
            let cache_key = (Vec::new(), text);
            if let Some(&index) = self.capture_lists.get(&cache_key) {
                return Ok(index);
            }
            let index = self.put_rule(id, None, None, None)?;
            self.capture_lists.insert(cache_key, index);
            return Ok(index);
        }
        let CaptureKey {
            cache_key,
            named_id,
        } = match self.capture_list_key(list, key, text) {
            CaptureLookup::Existing(index) => return Ok(index),
            CaptureLookup::New(found) => found,
        };
        if let Some(&index) = self.capture_lists.get(&cache_key) {
            return Ok(index);
        }
        let id = named_id.unwrap_or_else(|| format!("Nested{}", self.capture_lists.len()));
        let index = self.put_rule(&id, None, None, None)?;
        self.capture_lists.insert(cache_key, index);
        let Self {
            grammar,
            prefix,
            capture_lists_mode,
            capture_names_mode,
            repositories,
            opened,
            own: _,
            others: _,
            language: _,
            tables: _,
            patterns: _,
            capture_lists: _,
            owner_contexts: _,
            contents: _,
            expanding: _,
            expanding_top_level: _,
            owner_captures: _,
            owner_capture_seen: _,
            named_captures: _,
            nested_ids: _,
            rule_origins: _,
            pattern_captures: _,
            next_pending: _,
            used_sentinels: _,
            dropped_missing: _,
            saw_base: _,
            trace: _,
            lost_cache: _,
        } = self;
        opened.push(Opened {
            rule: index,
            grammar,
            prefix,
            capture_lists_mode: *capture_lists_mode,
            capture_names_mode: *capture_names_mode,
            list,
            id: id.clone(),
            repositories: repositories.clone(),
        });
        let (patterns, trace) = self.with_trace(|walk| walk.rule_list(list, &id))?;
        if let Some(rule) = self.tables.rules.get_mut(index) {
            rule.patterns = patterns;
        }
        self.apply_trace(index, trace);
        Ok(index)
    }

    /// Cache lookup or computed key and optional explicit id for a capture
    /// list.
    fn capture_list_key(
        &mut self,
        list: &[RuleId],
        key: Option<&str>,
        text: String,
    ) -> CaptureLookup {
        match (self.capture_lists_mode, key) {
            (CaptureLists::NamedRules, Some(key)) => {
                let scoped = self
                    .repositories
                    .iter()
                    .rev()
                    .filter(|(holder, _, _)| ptr::eq(*holder, self.grammar))
                    .find_map(|(_, repository, owner)| {
                        entry(repository, key).map(|target| {
                            (ptr::from_ref(*repository).addr(), target, owner.clone())
                        })
                    });
                let base = pascal(key, self.language.key_spellings);
                match scoped {
                    None => CaptureLookup::New(CaptureKey {
                        cache_key: (Vec::new(), text),
                        named_id: Some(base),
                    }),
                    Some((addr, target, owner)) => {
                        let guard = (ptr::from_ref(self.grammar).addr(), target);
                        let id = if let Some(existing) = self.nested_ids.get(&guard) {
                            existing.clone()
                        } else {
                            let shadowed = entry(&self.grammar.repository, key)
                                .is_some_and(|other| other != target)
                                || self.patterns.contains_key(&base)
                                || self.tables.rules.iter().any(|known| known.id == base)
                                || self.nested_ids.values().any(|taken| *taken == base);
                            let chosen = if shadowed { format!("{owner}{base}") } else { base };
                            self.nested_ids.insert(guard, chosen.clone());
                            chosen
                        };
                        CaptureLookup::New(CaptureKey {
                            cache_key: (vec![addr], text),
                            named_id: Some(id),
                        })
                    }
                }
            }
            (CaptureLists::IncludeNamed, _) => {
                let cache_key = (self.repo_key(), text);
                if let Some(&index) = self.capture_lists.get(&cache_key) {
                    return CaptureLookup::Existing(index);
                }
                let named_id = Some(self.include_named_id(list));
                CaptureLookup::New(CaptureKey {
                    cache_key,
                    named_id,
                })
            }
            (
                CaptureLists::NamedRules
                | CaptureLists::Rules
                | CaptureLists::OwnerNamed
                | CaptureLists::ByHand,
                _,
            ) => CaptureLookup::New(CaptureKey {
                cache_key: (self.repo_key(), text),
                named_id: None,
            }),
        }
    }
}
