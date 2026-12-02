//! Capture-list rule registration for [`Walk`].

use std::ptr;

use nishiki_textmate::__internal::compile::{RuleId, UnlinkedCapture};

use super::super::error::GenerateError;
use super::super::tables::{CaptureLists, External};
use super::text::{entry, pascal, shape};
use super::{Opened, Walk};

impl<'a> Walk<'a> {
    /// Adds a rule for each capture whose own pattern list is new, in group
    /// order, when the language reads such lists as rules, and returns the
    /// referenced capture-list rule indices.
    pub(super) fn captures(
        &mut self,
        captures: Option<&[UnlinkedCapture]>,
    ) -> Result<Vec<usize>, GenerateError> {
        match self.language.capture_lists {
            CaptureLists::ByHand => Ok(Vec::new()),
            CaptureLists::Rules | CaptureLists::NamedRules => {
                let mut groups = captures
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|capture| Some((capture.index?, capture.rule)))
                    .filter(|&(_, rule)| self.grammar.rules[rule].has_patterns)
                    .collect::<Vec<_>>();
                groups.sort_by_key(|&(group, _)| group);
                let mut out = Vec::with_capacity(groups.len());
                for (_, rule) in groups {
                    out.push(self.capture_list(rule)?);
                }
                Ok(out)
            }
        }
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
            let index = self.put_rule(id, None, None)?;
            self.capture_lists.insert(cache_key, index);
            return Ok(index);
        }
        let (cache_key, named_id) = match (self.language.capture_lists, key) {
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
                    None => ((Vec::new(), text), Some(base)),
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
                        ((vec![addr], text), Some(id))
                    }
                }
            }
            (CaptureLists::NamedRules | CaptureLists::Rules | CaptureLists::ByHand, _) => {
                ((self.repo_key(), text), None)
            }
        };
        if let Some(&index) = self.capture_lists.get(&cache_key) {
            return Ok(index);
        }
        let id = named_id.unwrap_or_else(|| format!("Nested{}", self.capture_lists.len()));
        let index = self.put_rule(&id, None, None)?;
        self.capture_lists.insert(cache_key, index);
        self.opened.push(Opened {
            rule: index,
            grammar: self.grammar,
            list,
            id: id.clone(),
            repositories: self.repositories.clone(),
        });
        self.tables.rules[index].patterns = self.rule_list(list, &id)?;
        Ok(index)
    }
}
