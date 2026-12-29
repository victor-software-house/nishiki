//! List traversal, repository lookup, external includes, and rule expansion.

use std::{collections::HashSet, mem, ptr};

use nishiki_textmate::__internal::compile::{RuleId, UnlinkedGrammar};

use super::{
    Opened, RegisterOpts, Walk, heredoc,
    text::{acts, capture_scopes, entry, pascal, scope_parts, worded},
};
use crate::unstable::codegen::{
    error::GenerateError,
    tables::{
        Act, AddedRule, CaptureNames, EmptyRules, External, HeredocForms, Injection, LonePattern,
        Reentry, SplitIds,
    },
};

impl<'a> Walk<'a> {
    /// The patterns of `list`, whose patterns take ids from `context`.
    ///
    /// A match or begin named after a group counts as one entry for each
    /// alternative.
    pub(super) fn list(
        &mut self,
        list: &'a [RuleId],
        context: &str,
    ) -> Result<Vec<usize>, GenerateError> {
        let grammar = self.grammar;
        let mut out = Vec::new();
        let mut index = 0;
        for &rule in list {
            let Some(object) = grammar.rules.get(rule) else {
                continue;
            };
            let Some(include) = &object.include else {
                if self.drops(object) {
                    continue;
                }
                if self.is_lost_rule(rule) {
                    index += 1;
                    continue;
                }
                if let Some(added) = self.list_heredoc(rule, context, index)? {
                    for &pat in &added {
                        self.trace_pattern(pat);
                    }
                    out.extend(added);
                    index += 1;
                    continue;
                }
                if let Some(variants) = self.variants(rule, &self.inline_id(context, index))? {
                    let (added, next_index) = self.list_variants(rule, context, index, variants)?;
                    out.extend(added);
                    index = next_index;
                } else {
                    let id = self.inline_id(context, index);
                    let added = self.expand(rule, &id)?;
                    if added.is_empty() && acts(object) {
                        self.dropped_missing = true;
                    }
                    out.extend(added);
                    index += 1;
                }
                continue;
            };
            let at = index;
            index += 1;
            if include == "$self" || *include == grammar.scope {
                out.extend(self.walk_top_level(grammar)?);
                continue;
            }
            if let Some(patterns) = self.try_included_grammar(include, context)? {
                out.extend(patterns);
                continue;
            }
            if let Some(external) = self.external(include) {
                match external {
                    External::Embeds => self.trace_embed(include),
                    External::AddsNothing
                    | External::Missing
                    | External::DropsItsEntry
                    | External::CaptureRule { id: _ } => {}
                    External::Begin { begin, end } => {
                        let id = self.inline_id(context, at);
                        let pat = self.made_begin(&id, begin, end, Some(include))?;
                        self.trace_pattern(pat);
                        out.push(pat);
                    }
                    External::Pattern { grammar: name, key } => {
                        let pat = self.other_match(include, name, key)?;
                        self.trace_pattern(pat);
                        out.push(pat);
                    }
                }
                continue;
            }
            let Some(key) = include.strip_prefix('#') else {
                return Err(GenerateError::Include {
                    rule: context.to_owned(),
                    include: include.to_string(),
                });
            };
            out.extend(self.key(key)?);
        }
        Ok(out)
    }

    /// Expands a heredoc begin into its rewritten variants when
    /// [`crate::unstable::codegen::tables::RuleTables::heredoc_forms`] requests
    /// it, or returns `Ok(None)`.
    fn list_heredoc(
        &mut self,
        rule: RuleId,
        context: &str,
        index: usize,
    ) -> Result<Option<Vec<usize>>, GenerateError> {
        let Some((object, begin)) = self
            .grammar
            .rules
            .get(rule)
            .and_then(|obj| obj.begin.as_deref().map(|b| (obj, b)))
        else {
            return Ok(None);
        };
        let forms = match self.language.heredoc_forms {
            HeredocForms::Plain => None,
            HeredocForms::IndentedTilde => heredoc::indented_tilde(begin, object.end.as_deref())?,
            HeredocForms::LabelledEmbed => {
                let embeds = object.patterns.iter().any(|&p| {
                    self.grammar
                        .rules
                        .get(p)
                        .and_then(|r| r.include.as_deref())
                        .and_then(|inc| self.external(inc))
                        == Some(External::Embeds)
                });
                match object.end.as_deref().filter(|_| embeds) {
                    Some(end) => heredoc::labelled_embed(begin, end)?,
                    None => None,
                }
            }
        };
        match forms {
            None => Ok(None),
            Some(forms) => {
                let base = self.inline_id(context, index);
                let mut out = Vec::with_capacity(forms.len());
                for form in forms {
                    let id = format!("{base}{}", form.suffix);
                    let added = self.within(rule, &id, |walk| {
                        walk.register_with(
                            rule,
                            &id,
                            RegisterOpts {
                                variant: Some(form.begin),
                                end_override: Some(form.end),
                                ..RegisterOpts::default()
                            },
                        )
                    })?;
                    if added.is_none() {
                        self.dropped_missing = true;
                    }
                    out.extend(added);
                }
                Ok(Some(out))
            }
        }
    }

    /// The patterns that the repository entry `key` of the grammar being
    /// walked adds.
    /// The entry comes from [`Walk::repositories`] first.
    ///
    /// A key the grammar lacks adds nothing, as vscode-textmate skips such
    /// an include.
    /// So does an entry with no expression of its own while it is being
    /// expanded.
    pub(super) fn key(&mut self, key: &str) -> Result<Vec<usize>, GenerateError> {
        let grammar = self.grammar;
        let scoped = self
            .repositories
            .iter()
            .rev()
            .filter(|(holder, _, _)| ptr::eq(*holder, grammar))
            .find_map(|(_, repository, owner)| {
                entry(repository, key).map(|target| (target, owner.clone()))
            });
        let (target, owner) = if let Some((target, owner)) = scoped {
            (target, Some(owner))
        } else {
            let Some(target) = entry(&grammar.repository, key) else {
                return Ok(Vec::new());
            };
            (target, None)
        };
        if self.is_lost_rule(target) {
            return Ok(Vec::new());
        }
        let base = format!(
            "{}{}",
            self.prefix,
            pascal(key, self.language.key_spellings)
        );
        let guard = (ptr::from_ref(grammar).addr(), target);
        let id = match owner {
            None => base,
            Some(owner) => {
                if let Some(&(_, pfx)) = self
                    .language
                    .repo_prefixes
                    .iter()
                    .find(|&&(entry_id, _)| entry_id == owner)
                {
                    format!("{pfx}{base}")
                } else if let Some(existing) = self.nested_ids.get(&guard) {
                    existing.clone()
                } else {
                    let shadowed = entry(&grammar.repository, key)
                        .is_some_and(|other| other != target)
                        || self
                            .repositories
                            .iter()
                            .filter(|(holder, _, _)| ptr::eq(*holder, grammar))
                            .any(|(_, repository, _)| {
                                entry(repository, key).is_some_and(|other| other != target)
                            })
                        || self.patterns.contains_key(&base)
                        || self.tables.rules.iter().any(|known| known.id == base)
                        || self.nested_ids.values().any(|taken| *taken == base);
                    let chosen = if shadowed { format!("{owner}{base}") } else { base };
                    self.nested_ids.insert(guard, chosen.clone());
                    chosen
                }
            }
        };
        if grammar.rules.get(target).is_some_and(acts) {
            self.expand(target, &id)
        } else if self.expanding.insert(guard) {
            let patterns = self.expand(target, &id);
            self.expanding.remove(&guard);
            patterns
        } else {
            Ok(Vec::new())
        }
    }

    /// Adds the rule `added`, whose patterns are a list in another grammar.
    ///
    /// The walk reads that list's rule objects from the other grammar.
    /// An include of this grammar's scope with a key, such as
    /// `source.css#escapes`, adds this grammar's entry.
    ///
    /// # Errors
    ///
    /// [`GenerateError::AddedRule`] when `others` lacks the grammar, the
    /// grammar lacks the key, or a position along the path is missing.
    pub(super) fn add_rule(&mut self, added: AddedRule) -> Result<(), GenerateError> {
        let failed = || GenerateError::AddedRule {
            id: added.id.to_owned(),
        };
        let other = self.other(added.grammar).ok_or_else(failed)?;
        let mut rule = entry(&other.repository, added.key).ok_or_else(failed)?;
        let mut repos = Vec::new();
        if let Some(repository) = other.rules.get(rule).and_then(|r| r.repository.as_ref()) {
            repos.push((other, repository, added.id.to_owned()));
        }
        for &position in added.path {
            rule = *other
                .rules
                .get(rule)
                .and_then(|r| r.patterns.get(position))
                .ok_or_else(failed)?;
            if let Some(repository) = other.rules.get(rule).and_then(|r| r.repository.as_ref()) {
                repos.push((other, repository, added.id.to_owned()));
            }
        }
        let list: &'a [RuleId] = &other.rules.get(rule).ok_or_else(failed)?.patterns;
        let index = self.put_rule(added.id, None, None, None)?;
        self.opened.push(Opened {
            rule: index,
            grammar: other,
            prefix: "",
            capture_lists_mode: self.language.capture_lists,
            capture_names_mode: self.language.capture_names,
            list,
            id: added.id.to_owned(),
            repositories: repos.clone(),
        });
        let walked = mem::replace(&mut self.grammar, other);
        let saved = self.repositories.len();
        self.repositories.extend(repos);
        let patterns = self.rule_list(list, added.id);
        self.repositories.truncate(saved);
        self.grammar = walked;
        let patterns = patterns?;
        if let Some(entry) = self.tables.rules.get_mut(index) {
            entry.patterns = patterns;
        }
        Ok(())
    }

    /// What the include of another grammar `include` adds, from
    /// [`crate::unstable::codegen::tables::RuleTables::externals`].
    pub(super) fn external(&self, include: &str) -> Option<External> {
        self.language
            .externals
            .iter()
            .find(|&&(name, _)| name == include)
            .map(|&(_, external)| external)
    }

    /// The index of the match under `key` in the grammar `name`, which it
    /// adds the first time.
    ///
    /// # Errors
    ///
    /// [`GenerateError::ExternalPattern`] when `others` lacks the grammar,
    /// the grammar lacks the key, or the entry is not a match without capture
    /// lists.
    fn other_match(
        &mut self,
        include: &str,
        name: &str,
        key: &str,
    ) -> Result<usize, GenerateError> {
        let failed = || GenerateError::ExternalPattern {
            include: include.to_owned(),
        };
        let other = self.other(name).ok_or_else(failed)?;
        let object = other
            .rules
            .get(entry(&other.repository, key).ok_or_else(failed)?)
            .ok_or_else(failed)?;
        let lists = object
            .captures
            .as_deref()
            .unwrap_or_default()
            .iter()
            .any(|capture| {
                other
                    .rules
                    .get(capture.rule)
                    .is_some_and(|r| r.has_patterns)
            });
        let Some(matched) = object.matched.as_deref().filter(|_| !lists) else {
            return Err(failed());
        };
        let id = format!("{}{}", pascal(name, &[]), pascal(key, &[]));
        let idx = self.put(id, matched.to_owned(), Act::Match)?;
        let scope_name = scope_parts(&object.name, None);
        let caps = capture_scopes(other, object.captures.as_deref(), None);
        self.set_pattern_meta(idx, scope_name, caps, Vec::new(), Vec::new());
        Ok(idx)
    }

    /// The grammar of `others` named `name`.
    pub(super) fn other(&self, name: &str) -> Option<&'a UnlinkedGrammar> {
        self.others
            .iter()
            .find(|&&(file, _)| file == name)
            .map(|&(_, other)| other)
    }

    /// Adds each match that `injection` names, after every other pattern.
    ///
    /// # Errors
    ///
    /// [`GenerateError::Injection`] when `others` lacks the grammar, the
    /// grammar has no injection under the selector, or the injection is not
    /// one match for each id.
    pub(super) fn inject(&mut self, injection: Injection) -> Result<(), GenerateError> {
        let failed = || GenerateError::Injection {
            selector: injection.selector.to_owned(),
        };
        let other = self.other(injection.grammar).ok_or_else(failed)?;
        let &(_, rule) = other
            .injections
            .iter()
            .find(|(selector, _)| &**selector == injection.selector)
            .ok_or_else(failed)?;
        let patterns = &other.rules.get(rule).ok_or_else(failed)?.patterns;
        if patterns.len() != injection.ids.len() {
            return Err(failed());
        }
        for (&pattern, id) in patterns.iter().zip(injection.ids) {
            let pat_rule = other.rules.get(pattern).ok_or_else(failed)?;
            let matched = pat_rule.matched.as_deref().ok_or_else(failed)?;
            let idx = self.put((*id).to_owned(), matched.to_owned(), Act::Match)?;
            let name = scope_parts(&pat_rule.name, None);
            let caps = capture_scopes(other, pat_rule.captures.as_deref(), None);
            self.set_pattern_meta(idx, name, caps, Vec::new(), Vec::new());
        }
        Ok(())
    }

    /// The patterns of a rule's own list, `list`, whose patterns take ids
    /// from `context`.
    /// Under [`Reentry::WithinRule`], the lists being expanded around the
    /// rule do not count inside it.
    pub(super) fn rule_list(
        &mut self,
        list: &'a [RuleId],
        context: &str,
    ) -> Result<Vec<usize>, GenerateError> {
        match self.language.reentry {
            Reentry::WithinRule => {
                let around = mem::take(&mut self.expanding);
                let top_level = mem::take(&mut self.expanding_top_level);
                let patterns = self.list(list, context);
                self.expanding = around;
                self.expanding_top_level = top_level;
                patterns
            }
            Reentry::WithinWalk => self.list(list, context),
        }
    }

    /// The patterns of the rule object `rule`, named `id`, with the rule's
    /// own repository in [`Walk::repositories`] while they are walked.
    fn expand(&mut self, rule: RuleId, id: &str) -> Result<Vec<usize>, GenerateError> {
        self.within(rule, id, |walk| walk.expand_object(rule, id))
    }

    /// The patterns of the rule object `rule`, named `id`.
    fn expand_object(&mut self, rule: RuleId, id: &str) -> Result<Vec<usize>, GenerateError> {
        let Some(object) = self.grammar.rules.get(rule) else {
            return Ok(Vec::new());
        };
        if acts(object) {
            self.acting(rule, id)
        } else if let [lone] = *object.patterns
            && match self.language.lone_pattern {
                LonePattern::OwnId => false,
                LonePattern::ListId => self
                    .grammar
                    .rules
                    .get(lone)
                    .is_some_and(|lone_obj| lone_obj.include.is_none() && acts(lone_obj)),
            }
        {
            self.acting(lone, id)
        } else if object.has_patterns {
            self.list(&object.patterns, id)
        } else {
            match self.language.empty_rules {
                EmptyRules::Error => Err(GenerateError::NoAct { id: id.to_owned() }),
                EmptyRules::Ignored | EmptyRules::DropsLost => Ok(Vec::new()),
            }
        }
    }

    /// The patterns of `rule`, a match or begin, named `id`.
    ///
    /// A rule named after a group gives one pattern for each alternative,
    /// as a list of them would.
    /// They take the ids
    /// [`crate::unstable::codegen::tables::RuleTables::split_ids`] shows.
    fn acting(&mut self, rule: RuleId, id: &str) -> Result<Vec<usize>, GenerateError> {
        let out = if self.capture_names_mode == CaptureNames::SplitsExpandedWords {
            self.register_expanded_words(rule, id)?
        } else if let Some(variants) = self.variants(rule, id)? {
            let mut out = Vec::new();
            let mut seen = HashSet::new();
            for (index, variant) in variants.into_iter().enumerate() {
                let named = match self.language.split_ids {
                    SplitIds::Positions => self.inline_id(id, index),
                    SplitIds::Words => {
                        let named = worded(id, &variant)?;
                        if !seen.insert(named.clone()) {
                            return Err(GenerateError::IdTaken { id: named });
                        }
                        named
                    }
                };
                let sub = variant
                    .scope_sub
                    .as_ref()
                    .map(|(group, text)| (*group, text.as_str()));
                let shared_end = variant.shared_end_id.as_deref();
                let inner_ctx = shared_end.map(|_| id);
                if let Some(pat) = self.register_with(
                    rule,
                    &named,
                    RegisterOpts {
                        variant: Some(variant.regex),
                        shared_end_id: shared_end,
                        inner_context: inner_ctx,
                        scope_sub: sub,
                        ..RegisterOpts::default()
                    },
                )? {
                    self.remap_variant_captures(pat, variant.capture_remap.as_deref());
                    out.push(pat);
                }
            }
            out
        } else {
            self.register(rule, id, None)?.into_iter().collect()
        };
        for &pat in &out {
            self.trace_pattern(pat);
        }
        Ok(out)
    }
}
