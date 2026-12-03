//! Capture-list rule registration for [`Walk`]: `Rules`, `NamedRules`,
//! `OwnerNamed`, and `IncludeNamed`.

use std::ptr;

use nishiki_textmate::__internal::compile::{RuleId, UnlinkedCapture};

use super::super::error::GenerateError;
use super::super::tables::{CaptureLists, External, HandCapture};
use super::text::{entry, pascal, scope_parts, shape};
use super::{Opened, Walk};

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
                    .filter(|&(_, rule)| self.grammar.rules[rule].has_patterns)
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
                let list = &self.grammar.rules[capture.rule].patterns;
                let &first_id = list.first()?;
                let first = &self.grammar.rules[first_id];
                let child_scopes = list
                    .iter()
                    .flat_map(|&child| scope_parts(&self.grammar.rules[child].name, None))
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
        let list: &'a [RuleId] = &self.grammar.rules[capture].patterns;
        let ctx = format!("{owner}Capture{group}");
        let (patterns, trace) = self.with_trace(|walk| walk.rule_list(list, &ctx))?;
        let key = (
            patterns.clone(),
            trace.embed.as_ref().map(|(scope, _)| scope.clone()),
        );
        if let Some(&index) = self.owner_contexts.get(&key) {
            return Ok(index);
        }
        let index = self.put_rule(&ctx, None, None, None)?;
        self.owner_contexts.insert(key, index);
        self.opened.push(Opened {
            rule: index,
            grammar: self.grammar,
            prefix: self.prefix,
            capture_lists_mode: self.capture_lists_mode,
            capture_names_mode: self.capture_names_mode,
            list,
            id: ctx,
            repositories: self.repositories.clone(),
        });
        self.tables.rules[index].patterns = patterns;
        self.apply_trace(index, trace);
        Ok(index)
    }

    /// Computes the rule id for `list` under [`CaptureLists::IncludeNamed`]:
    /// `Nested<Part1>And<Part2>` with a numeric suffix when already taken.
    fn include_named_id(&self, list: &[RuleId]) -> String {
        let parts: Vec<String> = list
            .iter()
            .map(|&rule| {
                let obj = &self.grammar.rules[rule];
                if let Some(inc) = obj.include.as_deref() {
                    pascal(
                        inc.strip_prefix('#').unwrap_or(inc),
                        self.language.key_spellings,
                    )
                } else if obj.matched.is_some() {
                    "Pattern".to_owned()
                } else {
                    "Begin".to_owned()
                }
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
        let list: &'a [RuleId] = &self.grammar.rules[capture].patterns;
        let lone = match *list {
            [only] => self.grammar.rules[only].include.as_deref(),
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
        self.opened.push(Opened {
            rule: index,
            grammar: self.grammar,
            prefix: self.prefix,
            capture_lists_mode: self.capture_lists_mode,
            capture_names_mode: self.capture_names_mode,
            list,
            id: id.clone(),
            repositories: self.repositories.clone(),
        });
        let (patterns, trace) = self.with_trace(|walk| walk.rule_list(list, &id))?;
        self.tables.rules[index].patterns = patterns;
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
                            let chosen = if shadowed {
                                format!("{owner}{base}")
                            } else {
                                base
                            };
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
