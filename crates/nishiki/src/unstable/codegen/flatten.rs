//! A grammar's rules and pattern lists, with its includes flattened.
//!
//! The walk starts at the grammar's top-level patterns, the rule `Root`.
//! It names each pattern by where it is found:
//!
//! - a repository entry takes its key in Pascal case, such as `StringQuoted`
//!   for `string-quoted`;
//! - a pattern in a list takes the list's id, `At` and its position, such as
//!   `RootAt3`;
//! - a begin's end takes the begin's id and `End`.
//!
//! A language can name an inline pattern itself, in
//! [`RuleTables::pattern_names`].
//!
//! A pattern named after a group's text splits:
//!
//! - a match or begin named after a group, such as `$1`, becomes one pattern
//!   for each alternative of the group, each in its own place;
//! - their ids follow [`RuleTables::split_ids`];
//! - [`RuleTables::capture_names`] sets what a match becomes when only a
//!   capture's name contains a group's text.
//!
//! A rule a begin opens takes the begin's id, and lists its own patterns.
//! An entry with patterns and no expression adds its patterns in its place.
//! `$self`, or the grammar's own scope name, adds the top-level patterns.
//!
//! An include of another grammar adds what [`RuleTables::externals`] shows.
//! A list being expanded, `Root` included, adds nothing when it is reached
//! again.
//!
//! The matches another grammar injects, [`RuleTables::injected`], follow
//! every other pattern.
//! [`RuleTables::merged_words`] merges the matches at the start of `Root`
//! into one, which follows those.
//!
//! A rule of [`RuleTables::added_rules`] tries the patterns of a list in
//! another grammar, walked after `Root`'s list.
//! An include of the language's own scope with a key, such as
//! `source.css#escapes`, adds the language's own entry, in any list.
//!
//! A pattern reached again keeps its first id, so an include repeats no
//! pattern.
//! [`RuleTables::identity`] sets whether the walk finds it again by its id
//! or by its contents.
//!
//! A list reached again while it is being expanded adds nothing there.
//! When `Root` takes its patterns, the top-level list counts as being
//! expanded, so a `$self` in it adds nothing.
//! [`RuleTables::reentry`] sets whether that contains within one rule's list
//! or in the whole walk.
//!
//! An include of a repository key the grammar lacks adds nothing, as
//! vscode-textmate skips it.
//! A key resolves first in the own repositories of the rule objects around
//! the include, innermost first, then in the grammar's.
//!
//! Two patterns or rules with different contents never share an id.
//! The scripts let the later one replace the earlier one.
//! The walk fails instead.
//!
//! The walk ports the copies of `flatten`, `expand` and `register` in the
//! `oracle/<language>-grammar.ts` scripts.
//! [`RuleTables`] contains what each copy does differently.

mod captures;
mod csharp_split;
mod heredoc;
mod local_injection;
mod modes;
mod text;

use std::collections::{HashMap, HashSet};
use std::{mem, ptr};

use nishiki_textmate::__internal::compile::{Repository, RuleId, UnlinkedGrammar, UnlinkedRule};
use text::{
    acts, capture_scopes, close_spec, entry, one_backref, pascal, scope_parts, shape, worded, words,
};

use super::error::GenerateError;
use super::split::{self, Variant};
use super::tables::{
    Act, AddedRule, CaptureLists, CaptureNames, EmptyRules, External, HeredocForms, Identity,
    Injection, LonePattern, MergedWords, Pattern, Reentry, Rule, RuleTables, Split, SplitIds,
    Tables,
};

/// What [`Walk::contents`] stores for a rule shape under [`Identity::Content`].
#[derive(Clone, Copy, Debug)]
enum ContentSlot {
    /// A begin whose `beginCaptures` is still being walked; stores a sentinel
    /// pattern index patched once the begin is written.
    InProgress(usize),
    /// A finished pattern index, or `None` when the rule was dropped.
    Ready(Option<usize>),
}

/// The tables of `grammar`, read as `language` shows.
/// `others` contains each grammar that an [`External::Pattern`], the
/// [`Injection`] or an [`AddedRule`] of `language` names, by file name.
///
/// # Errors
///
/// [`GenerateError`] when an include names another grammar, when a rule has
/// nothing to match, or when two patterns or rules take one id.
pub fn flatten(
    grammar: &UnlinkedGrammar,
    others: &[(&str, &UnlinkedGrammar)],
    language: &RuleTables,
) -> Result<Tables, GenerateError> {
    let mut walk = Walk {
        grammar,
        own: grammar,
        others,
        language,
        prefix: "",
        capture_lists_mode: language.capture_lists,
        capture_names_mode: language.capture_names,
        tables: Tables::default(),
        patterns: HashMap::new(),
        capture_lists: HashMap::new(),
        owner_contexts: HashMap::new(),
        contents: HashMap::new(),
        expanding: HashSet::new(),
        expanding_top_level: HashSet::new(),
        opened: Vec::new(),
        named_captures: HashSet::new(),
        nested_ids: HashMap::new(),
        repositories: Vec::new(),
        rule_origins: Vec::new(),
        pattern_captures: HashMap::new(),
        next_pending: 0,
        used_sentinels: HashSet::new(),
        dropped_missing: false,
        saw_base: false,
        lost_cache: HashMap::new(),
    };
    if language.reentry == Reentry::WithinRule {
        walk.expanding_top_level
            .insert(ptr::from_ref(grammar).addr());
    }
    let first = walk.list(&grammar.patterns, "Root")?;
    for &added in language.added_rules {
        walk.add_rule(added)?;
    }
    let root = match language.reentry {
        Reentry::WithinRule => first,
        Reentry::WithinWalk => {
            for opened in mem::take(&mut walk.opened) {
                walk.expanding.clear();
                walk.expanding_top_level.clear();
                walk.grammar = opened.grammar;
                walk.prefix = opened.prefix;
                walk.capture_lists_mode = opened.capture_lists_mode;
                walk.capture_names_mode = opened.capture_names_mode;
                walk.repositories = opened.repositories;
                let patterns = walk.list(opened.list, &opened.id);
                walk.grammar = grammar;
                walk.prefix = "";
                walk.capture_lists_mode = language.capture_lists;
                walk.capture_names_mode = language.capture_names;
                walk.repositories.clear();
                walk.tables.rules[opened.rule].patterns = patterns?;
            }
            walk.expanding.clear();
            walk.expanding_top_level.clear();
            walk.expanding_top_level
                .insert(ptr::from_ref(grammar).addr());
            walk.list(&grammar.patterns, "Root")?
        }
    };
    if let Some(injection) = language.injected {
        walk.inject(injection)?;
    }
    let root = match language.merged_words {
        Some(merged) => walk.merge_words(merged, &root)?,
        None => root,
    };
    let index = walk.put_rule("Root", None, None)?;
    walk.tables.rules[index].patterns = root;
    if language.base_slots && walk.saw_base {
        walk.put("Base".to_owned(), String::new(), Act::Match)?;
    }
    if let Some(local) = language.local_injection {
        let &(_, inj_rule) = grammar
            .injections
            .iter()
            .find(|(selector, _)| &**selector == local.selector)
            .ok_or_else(|| GenerateError::LocalInjection {
                selector: local.selector.to_owned(),
            })?;
        let repeat = walk.list(&grammar.rules[inj_rule].patterns, "Injection")?;
        local_injection::apply(
            &mut walk.tables,
            &walk.rule_origins,
            &mut walk.pattern_captures,
            language.added_rules,
            &repeat,
            local,
        )?;
    }
    Ok(walk.tables)
}

/// The state of one walk over a grammar.
#[derive(Debug)]
struct Walk<'a> {
    /// The grammar whose rule objects the walk reads now: the language's
    /// own, or the grammar of a rule in [`RuleTables::added_rules`].
    grammar: &'a UnlinkedGrammar,
    /// The language's own grammar.
    own: &'a UnlinkedGrammar,
    /// The grammars that [`External::Pattern`], [`Injection`] and
    /// [`AddedRule`] read, by file name.
    others: &'a [(&'a str, &'a UnlinkedGrammar)],
    /// What the language does differently.
    language: &'a RuleTables,
    /// Prefix added to pattern and rule ids while walking an included grammar.
    prefix: &'static str,
    /// Active capture-list mode for the grammar being walked.
    capture_lists_mode: CaptureLists,
    /// Active capture-name split mode for the grammar being walked.
    capture_names_mode: CaptureNames,
    /// The tables so far.
    tables: Tables,
    /// Each pattern's index in the tables, by id.
    patterns: HashMap<String, usize>,
    /// Each capture list's rule index, by active repositories and the list's
    /// text.
    capture_lists: HashMap<(Vec<usize>, String), usize>,
    /// Deduplicated rule indices by flattened pattern list under
    /// [`CaptureLists::OwnerNamed`].
    owner_contexts: HashMap<Vec<usize>, usize>,
    /// Each pattern's index in the tables by active repositories and its rule
    /// object's text, under [`Identity::Content`].
    contents: HashMap<(Vec<usize>, String), ContentSlot>,
    /// The lists being expanded, by grammar address and rule id, in the scope
    /// [`RuleTables::reentry`] sets.
    expanding: HashSet<(usize, RuleId)>,
    /// Grammar addresses whose top-level list is being expanded.
    expanding_top_level: HashSet<usize>,
    /// Each rule the walk opened, for the second pass of
    /// [`Reentry::WithinWalk`].
    opened: Vec<Opened<'a>>,
    /// The index of each match with a capture that names a scope or lists
    /// patterns, which [`RuleTables::merged_words`] cannot merge.
    named_captures: HashSet<usize>,
    /// The chosen id of each nested repository entry, by grammar address and
    /// rule id, so repeated visits keep one id and sibling repositories never
    /// collide.
    nested_ids: HashMap<(usize, RuleId), String>,
    /// The own repositories of the rule objects being walked, innermost
    /// last, each with the grammar that contains it and its enclosing id.
    /// An include of a key resolves in those of the grammar being walked,
    /// innermost first, before that grammar's top-level repository, as the
    /// engine's link does.
    repositories: Vec<Scope<'a>>,
    /// The grammar rule object that created each entry in [`Tables::rules`].
    rule_origins: Vec<Option<(&'a UnlinkedGrammar, RuleId)>>,
    /// Capture-list rule indices referenced by each pattern index.
    pattern_captures: HashMap<usize, Vec<usize>>,
    /// Counter for sentinel pattern indices held by
    /// [`ContentSlot::InProgress`].
    next_pending: usize,
    /// Sentinel indices actually handed out by [`ContentSlot::InProgress`], so
    /// [`Walk::resolve_sentinel`] skips scanning rules when unused.
    used_sentinels: HashSet<usize>,
    /// Whether a child rule in the current rule's pattern list was dropped due
    /// to [`External::Missing`].
    dropped_missing: bool,
    /// Whether any walked rule included `$base`.
    saw_base: bool,
    /// Memoized pre-walk drop outcomes for [`EmptyRules::DropsLost`], keyed by
    /// grammar address, rule id, and active repository addresses.
    lost_cache: HashMap<(usize, RuleId, Vec<usize>), bool>,
}

/// A rule object's own repository, with the grammar that contains it and the id
/// of its enclosing rule.
type Scope<'a> = (&'a UnlinkedGrammar, &'a Repository, String);

/// A rule the walk opened, which the second pass of [`Reentry::WithinWalk`]
/// lists again.
#[derive(Debug)]
struct Opened<'a> {
    /// The rule's index in the tables.
    rule: usize,
    /// The grammar that contains its pattern list.
    grammar: &'a UnlinkedGrammar,
    /// Prefix active when the rule opened.
    prefix: &'static str,
    /// Capture-list mode active when the rule opened.
    capture_lists_mode: CaptureLists,
    /// Capture-name split mode active when the rule opened.
    capture_names_mode: CaptureNames,
    /// Its pattern list.
    list: &'a [RuleId],
    /// Its id, from which its patterns take theirs.
    id: String,
    /// The [`Walk::repositories`] where the walk opened it.
    repositories: Vec<Scope<'a>>,
}

impl<'a> Walk<'a> {
    /// The patterns of `list`, whose patterns take ids from `context`.
    ///
    /// A match or begin named after a group counts as one entry for each
    /// alternative.
    fn list(&mut self, list: &'a [RuleId], context: &str) -> Result<Vec<usize>, GenerateError> {
        let grammar = self.grammar;
        let mut out = Vec::new();
        let mut index = 0;
        for &rule in list {
            let object: &'a UnlinkedRule = &grammar.rules[rule];
            let Some(include) = &object.include else {
                if self.drops(object) {
                    continue;
                }
                if self.is_lost_rule(rule) {
                    index += 1;
                    continue;
                }
                if let Some(added) = self.list_heredoc(rule, context, index)? {
                    out.extend(added);
                    index += 1;
                    continue;
                }
                if let Some(variants) = self.variants(rule, &self.inline_id(context, index))? {
                    match self.language.split_ids {
                        SplitIds::Positions => {
                            for variant in variants {
                                let id = self.inline_id(context, index);
                                out.extend(self.within(rule, &id, |walk| {
                                    walk.register(rule, &id, Some(variant.regex))
                                })?);
                                index += 1;
                            }
                        }
                        SplitIds::Words => {
                            let id = self.inline_id(context, index);
                            let mut seen = HashSet::new();
                            for variant in variants {
                                let named = worded(&id, &variant)?;
                                if !seen.insert(named.clone()) {
                                    return Err(GenerateError::IdTaken { id: named });
                                }
                                out.extend(self.within(rule, &named, |walk| {
                                    walk.register(rule, &named, Some(variant.regex))
                                })?);
                            }
                            index += 1;
                        }
                    }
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
                    External::AddsNothing
                    | External::Embeds
                    | External::Missing
                    | External::DropsItsEntry
                    | External::CaptureRule { .. } => {}
                    External::Begin { begin, end } => {
                        let id = self.inline_id(context, at);
                        out.push(self.made_begin(&id, begin, end)?);
                    }
                    External::Pattern { grammar: name, key } => {
                        out.push(self.other_match(include, name, key)?);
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
    /// [`RuleTables::heredoc_forms`] requests it, or returns `Ok(None)`.
    fn list_heredoc(
        &mut self,
        rule: RuleId,
        context: &str,
        index: usize,
    ) -> Result<Option<Vec<usize>>, GenerateError> {
        let object = &self.grammar.rules[rule];
        let Some(begin) = object.begin.as_deref() else {
            return Ok(None);
        };
        let forms = match self.language.heredoc_forms {
            HeredocForms::Plain => return Ok(None),
            HeredocForms::IndentedTilde => heredoc::indented_tilde(begin, object.end.as_deref())?,
            HeredocForms::LabelledEmbed => {
                let embeds = object.patterns.iter().any(|&p| {
                    self.grammar.rules[p]
                        .include
                        .as_deref()
                        .and_then(|inc| self.external(inc))
                        == Some(External::Embeds)
                });
                let Some(end) = object.end.as_deref().filter(|_| embeds) else {
                    return Ok(None);
                };
                heredoc::labelled_embed(begin, end)?
            }
        };
        let Some(forms) = forms else {
            return Ok(None);
        };
        let base = self.inline_id(context, index);
        let mut out = Vec::with_capacity(forms.len());
        for form in forms {
            let id = format!("{base}{}", form.suffix);
            let added = self.within(rule, &id, |walk| {
                walk.register_with(rule, &id, Some(form.begin), Some(form.end))
            })?;
            if added.is_none() {
                self.dropped_missing = true;
            }
            out.extend(added);
        }
        Ok(Some(out))
    }

    /// The patterns that the repository entry `key` of the grammar being
    /// walked adds.
    /// The entry comes from [`Walk::repositories`] first.
    ///
    /// A key the grammar lacks adds nothing, as vscode-textmate skips such
    /// an include.
    /// So does an entry with no expression of its own while it is being
    /// expanded.
    fn key(&mut self, key: &str) -> Result<Vec<usize>, GenerateError> {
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
                    let chosen = if shadowed {
                        format!("{owner}{base}")
                    } else {
                        base
                    };
                    self.nested_ids.insert(guard, chosen.clone());
                    chosen
                }
            }
        };
        if acts(&grammar.rules[target]) {
            return self.expand(target, &id);
        }
        if !self.expanding.insert(guard) {
            return Ok(Vec::new());
        }
        let patterns = self.expand(target, &id);
        self.expanding.remove(&guard);
        patterns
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
    fn add_rule(&mut self, added: AddedRule) -> Result<(), GenerateError> {
        let failed = || GenerateError::AddedRule {
            id: added.id.to_owned(),
        };
        let other = self.other(added.grammar).ok_or_else(failed)?;
        let mut rule = entry(&other.repository, added.key).ok_or_else(failed)?;
        let mut repos = Vec::new();
        if let Some(repository) = &other.rules[rule].repository {
            repos.push((other, repository, added.id.to_owned()));
        }
        for &position in added.path {
            rule = *other.rules[rule]
                .patterns
                .get(position)
                .ok_or_else(failed)?;
            if let Some(repository) = &other.rules[rule].repository {
                repos.push((other, repository, added.id.to_owned()));
            }
        }
        let list: &'a [RuleId] = &other.rules[rule].patterns;
        let index = self.put_rule(added.id, None, None)?;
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
        self.tables.rules[index].patterns = patterns?;
        Ok(())
    }

    /// What the include of another grammar `include` adds, from
    /// [`RuleTables::externals`].
    fn external(&self, include: &str) -> Option<External> {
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
        let object = &other.rules[entry(&other.repository, key).ok_or_else(failed)?];
        let lists = object
            .captures
            .as_deref()
            .unwrap_or_default()
            .iter()
            .any(|capture| other.rules[capture.rule].has_patterns);
        let Some(matched) = object.matched.as_deref().filter(|_| !lists) else {
            return Err(failed());
        };
        let id = format!("{}{}", pascal(name, &[]), pascal(key, &[]));
        self.put(id, matched.to_string(), Act::Match)
    }

    /// The grammar of `others` named `name`.
    fn other(&self, name: &str) -> Option<&'a UnlinkedGrammar> {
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
    fn inject(&mut self, injection: Injection) -> Result<(), GenerateError> {
        let failed = || GenerateError::Injection {
            selector: injection.selector.to_owned(),
        };
        let other = self.other(injection.grammar).ok_or_else(failed)?;
        let &(_, rule) = other
            .injections
            .iter()
            .find(|(selector, _)| &**selector == injection.selector)
            .ok_or_else(failed)?;
        let patterns = &other.rules[rule].patterns;
        if patterns.len() != injection.ids.len() {
            return Err(failed());
        }
        for (&pattern, id) in patterns.iter().zip(injection.ids) {
            let matched = other.rules[pattern].matched.as_deref().ok_or_else(failed)?;
            self.put((*id).to_owned(), matched.to_owned(), Act::Match)?;
        }
        Ok(())
    }

    /// Whether the list entry `object` is left out of its list: its own
    /// patterns are one [`External::DropsItsEntry`] include.
    fn drops(&self, object: &UnlinkedRule) -> bool {
        let [only] = *object.patterns else {
            return false;
        };
        self.grammar.rules[only]
            .include
            .as_deref()
            .and_then(|include| self.external(include))
            == Some(External::DropsItsEntry)
    }

    /// The patterns of a rule's own list, `list`, whose patterns take ids
    /// from `context`.
    /// Under [`Reentry::WithinRule`], the lists being expanded around the
    /// rule do not count inside it.
    fn rule_list(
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

    /// The id of the inline pattern at `index` in the list `context`: the
    /// language's name for it, or `<context>At<index>`.
    fn inline_id(&self, context: &str, index: usize) -> String {
        let id = format!("{context}At{index}");
        self.language
            .pattern_names
            .iter()
            .find(|&&(derived, _)| derived == id)
            .map_or(id, |&(_, name)| name.to_owned())
    }

    /// The patterns of the rule object `rule`, named `id`, with the rule's
    /// own repository in [`Walk::repositories`] while they are walked.
    fn expand(&mut self, rule: RuleId, id: &str) -> Result<Vec<usize>, GenerateError> {
        self.within(rule, id, |walk| walk.expand_object(rule, id))
    }

    /// Runs `walk` with the own repository of the rule object `rule`, when
    /// it has one, in [`Walk::repositories`].
    fn within<T>(&mut self, rule: RuleId, id: &str, walk: impl FnOnce(&mut Self) -> T) -> T {
        let grammar = self.grammar;
        let Some(repository) = &grammar.rules[rule].repository else {
            return walk(self);
        };
        self.repositories.push((grammar, repository, id.to_owned()));
        let out = walk(self);
        self.repositories.pop();
        out
    }

    /// The active repository addresses for the grammar being walked.
    fn repo_key(&self) -> Vec<usize> {
        self.repositories
            .iter()
            .filter(|(holder, _, _)| ptr::eq(*holder, self.grammar))
            .map(|(_, repository, _)| ptr::from_ref(*repository).addr())
            .collect()
    }

    /// The patterns of the rule object `rule`, named `id`.
    fn expand_object(&mut self, rule: RuleId, id: &str) -> Result<Vec<usize>, GenerateError> {
        let object: &'a UnlinkedRule = &self.grammar.rules[rule];
        if acts(object) {
            return self.acting(rule, id);
        }
        if let [lone] = *object.patterns {
            let takes_id = match self.language.lone_pattern {
                LonePattern::OwnId => false,
                LonePattern::ListId => {
                    let object = &self.grammar.rules[lone];
                    object.include.is_none() && acts(object)
                }
            };
            if takes_id {
                return self.acting(lone, id);
            }
        }
        if object.has_patterns {
            return self.list(&object.patterns, id);
        }
        match self.language.empty_rules {
            EmptyRules::Error => Err(GenerateError::NoAct { id: id.to_owned() }),
            EmptyRules::Ignored | EmptyRules::DropsLost => Ok(Vec::new()),
        }
    }

    /// The patterns of `rule`, a match or begin, named `id`.
    ///
    /// A rule named after a group gives one pattern for each alternative,
    /// as a list of them would.
    /// They take the ids [`RuleTables::split_ids`] shows.
    fn acting(&mut self, rule: RuleId, id: &str) -> Result<Vec<usize>, GenerateError> {
        if self.capture_names_mode == CaptureNames::SplitsExpandedWords {
            return self.register_expanded_words(rule, id);
        }
        let Some(variants) = self.variants(rule, id)? else {
            return Ok(self.register(rule, id, None)?.into_iter().collect());
        };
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
            out.extend(self.register(rule, &named, Some(variant.regex))?);
        }
        Ok(out)
    }

    /// The expression of each pattern that `rule` becomes when its name or
    /// content name contains a group's text, or `None`.
    ///
    /// A match whose capture names alone hold one becomes what
    /// [`RuleTables::capture_names`] shows.
    ///
    /// # Errors
    ///
    /// [`GenerateError::Split`], naming `id`, when the split cannot read the
    /// group.
    fn variants(&self, rule: RuleId, id: &str) -> Result<Option<Vec<Variant>>, GenerateError> {
        let object = &self.grammar.rules[rule];
        let Some(regex) = object.matched.as_deref().or(object.begin.as_deref()) else {
            return Ok(None);
        };
        let names = object.name.iter().chain(object.content_name.iter());
        let applied = if object.matched.is_some() {
            object.captures.as_deref()
        } else {
            object
                .begin_captures
                .as_deref()
                .or(object.captures.as_deref())
        };
        let captured = applied
            .unwrap_or_default()
            .iter()
            .flat_map(|capture| self.grammar.rules[capture.rule].name.iter());
        let end = object
            .begin
            .as_ref()
            .and(object.until.as_deref().or(object.end.as_deref()));
        let split = match self.capture_names_mode {
            CaptureNames::SplitsExpandedWords => return Ok(None),
            CaptureNames::Kept | CaptureNames::SplitsOptionalGroup => split::alternatives(
                regex,
                end,
                names.map(|name| &**name),
                self.language.split,
                id,
            )?,
            CaptureNames::SplitsGroup => {
                let all_names = names
                    .chain(captured)
                    .map(|name| &**name)
                    .collect::<Vec<_>>();
                let mode = if self.language.split == Split::DropsGroup
                    && all_names
                        .iter()
                        .flat_map(|name| split::references(name))
                        .any(|group| {
                            applied
                                .unwrap_or_default()
                                .iter()
                                .any(|capture| capture.index == Some(group))
                        }) {
                    Split::KeepsGroup
                } else {
                    self.language.split
                };
                split::alternatives(regex, end, all_names, mode, id)?
            }
        };
        match (split, self.capture_names_mode, object.matched.as_deref()) {
            (Some(split), _, _) => Ok(Some(split)),
            (None, CaptureNames::SplitsOptionalGroup, Some(matched)) => {
                let names = object
                    .captures
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .flat_map(|capture| self.grammar.rules[capture.rule].name.iter());
                split::optional_alternatives(matched, names.map(|name| &**name), id)
            }
            (
                None,
                CaptureNames::Kept
                | CaptureNames::SplitsGroup
                | CaptureNames::SplitsOptionalGroup
                | CaptureNames::SplitsExpandedWords,
                _,
            ) => Ok(None),
        }
    }

    /// The index of the match of `rule` with the expression `regex`, named
    /// `id`, which it adds the first time.
    fn register_match(
        &mut self,
        rule: RuleId,
        id: &str,
        regex: String,
    ) -> Result<usize, GenerateError> {
        if let Some(known) = self.known(id, &regex, Act::Match)? {
            return Ok(known);
        }
        let captures = self.grammar.rules[rule].captures.as_deref();
        let (index, cap_rules) = if self.capture_lists_mode == CaptureLists::OwnerNamed {
            let index = self.put(id.to_owned(), regex, Act::Match)?;
            let cap_rules = self.captures(captures, id)?;
            (index, cap_rules)
        } else {
            let cap_rules = self.captures(captures, id)?;
            let index = self.put(id.to_owned(), regex, Act::Match)?;
            (index, cap_rules)
        };
        if !cap_rules.is_empty() {
            self.pattern_captures.insert(index, cap_rules);
        }
        let name = scope_parts(&self.grammar.rules[rule].name);
        let cap_scopes = capture_scopes(self.grammar, captures);
        self.set_pattern_scopes(index, name, cap_scopes);
        let named = captures.unwrap_or_default().iter().any(|capture| {
            let object = &self.grammar.rules[capture.rule];
            !object.name.is_empty() || !object.patterns.is_empty()
        });
        if named {
            self.named_captures.insert(index);
        }
        Ok(index)
    }

    /// `Root`'s list after the matches that the first `merged.entries`
    /// entries of `Root` add merge into the match `merged.id`.
    ///
    /// The merged match joins their words in their order.
    /// It follows every other pattern, and `root`'s list starts with it.
    ///
    /// # Errors
    ///
    /// - [`GenerateError::NotWords`] when the entries add no match, or one of
    ///   the matches is not `(?i)\b(…)\b` over plain words, or a capture of it
    ///   names a scope or lists patterns.
    /// - [`GenerateError::WordsFollow`] when such a match follows them in
    ///   `Root`.
    /// - [`GenerateError::MergedElsewhere`] when a rule lists one of them
    ///   elsewhere.
    /// - [`GenerateError::IdTaken`] when a pattern already takes the id.
    fn merge_words(
        &mut self,
        merged: MergedWords,
        root: &[usize],
    ) -> Result<Vec<usize>, GenerateError> {
        let not_words = |id: &str| GenerateError::NotWords { id: id.to_owned() };
        let entries = self
            .own
            .patterns
            .get(..merged.entries)
            .ok_or_else(|| not_words(merged.id))?;
        self.grammar = self.own;
        self.expanding.clear();
        self.expanding_top_level.clear();
        self.expanding_top_level
            .insert(ptr::from_ref(self.own).addr());
        let lead = self.list(entries, "Root")?;
        if lead.is_empty() {
            return Err(not_words(merged.id));
        }
        let mut bodies = Vec::with_capacity(lead.len());
        for &index in &lead {
            let pattern = &self.tables.patterns[index];
            match words(pattern) {
                Some(body) if !self.named_captures.contains(&index) => bodies.push(body),
                _ => return Err(not_words(&pattern.id)),
            }
        }
        let regex = format!(r"(?i)\b(?:{})\b", bodies.join("|"));
        if let Some(&next) = root.get(lead.len())
            && words(&self.tables.patterns[next]).is_some()
        {
            return Err(GenerateError::WordsFollow {
                id: self.tables.patterns[next].id.clone(),
            });
        }
        if self.patterns.contains_key(merged.id) {
            return Err(GenerateError::IdTaken {
                id: merged.id.to_owned(),
            });
        }
        let mut places = Vec::with_capacity(self.tables.patterns.len());
        let mut kept = Vec::with_capacity(self.tables.patterns.len() + 1 - lead.len());
        for (index, pattern) in mem::take(&mut self.tables.patterns).into_iter().enumerate() {
            if lead.contains(&index) {
                places.push(None);
            } else {
                places.push(Some(kept.len()));
                kept.push(pattern);
            }
        }
        let word = kept.len();
        kept.push(Pattern {
            id: merged.id.to_owned(),
            regex,
            act: Act::Match,
            // Merged patterns carry distinct per-word scopes; the language's
            // word matcher assigns each word its owning pattern's scopes.
            name: Vec::new(),
            captures: Vec::new(),
        });
        self.tables.patterns = kept;
        self.patterns = self
            .tables
            .patterns
            .iter()
            .enumerate()
            .map(|(index, pattern)| (pattern.id.clone(), index))
            .collect();
        let moved = |index: usize, rule: &str| {
            places[index].ok_or_else(|| GenerateError::MergedElsewhere {
                id: rule.to_owned(),
            })
        };
        for rule in &mut self.tables.rules {
            rule.end = rule.end.map(|end| moved(end, &rule.id)).transpose()?;
            for pattern in &mut rule.patterns {
                *pattern = moved(*pattern, &rule.id)?;
            }
        }
        let mut out = vec![word];
        for &index in root.get(lead.len()..).unwrap_or_default() {
            out.push(moved(index, "Root")?);
        }
        Ok(out)
    }

    /// The index of the pattern of `rule`, named `id`, which it adds the first
    /// time, or `None` for a rule the walk drops.
    /// A begin also adds its end, then its rule.
    /// A begin with a `while` adds that pattern, `<id>While`, in its end's
    /// place, as vscode-textmate reads `while` before `end`.
    ///
    /// A rule with neither a match nor a begin with an end or a while is
    /// [`GenerateError::NoAct`], before any id is looked up.
    /// `expand` calls it only for a rule with an expression, so a
    /// list never takes a pattern's id.
    ///
    /// A begin's capture lists can reach the begin itself.
    /// The begin, its end and its rule are then written before the lists
    /// return, and the begin returns that index.
    ///
    /// A rule whose own list contains an [`External::Embeds`] include can then
    /// list a body.
    /// One whose own list contains an [`External::Missing`] include can be
    /// dropped.
    ///
    /// `variant`, when given, replaces the rule's match or begin, for one
    /// alternative of a split.
    /// The walk finds such a pattern again by its id only, since every
    /// alternative has the rule's contents.
    fn register(
        &mut self,
        rule: RuleId,
        id: &str,
        variant: Option<String>,
    ) -> Result<Option<usize>, GenerateError> {
        self.register_with(rule, id, variant, None)
    }

    /// Registers `rule` under `id`, optionally overriding its match/begin
    /// expression (`variant`) and its end expression (`end_override`, used for
    /// split heredocs).
    fn register_with(
        &mut self,
        rule: RuleId,
        id: &str,
        variant: Option<String>,
        end_override: Option<String>,
    ) -> Result<Option<usize>, GenerateError> {
        let content = self.content_key(rule, variant.as_deref(), end_override.as_deref());
        if let Some(key) = &content
            && let Some(&slot) = self.contents.get(key)
        {
            return Ok(match slot {
                ContentSlot::Ready(known) => known,
                ContentSlot::InProgress(sentinel) => {
                    self.used_sentinels.insert(sentinel);
                    Some(sentinel)
                }
            });
        }
        let object: &'a UnlinkedRule = &self.grammar.rules[rule];
        if let Some(matched) = &object.matched {
            let regex = variant.unwrap_or_else(|| matched.to_string());
            let index = self.register_match(rule, id, regex)?;
            self.record_content(content, Some(index));
            return Ok(Some(index));
        }
        let no_act = || GenerateError::NoAct { id: id.to_owned() };
        let begin = object.begin.as_ref().ok_or_else(no_act)?;
        let close = close_spec(object, end_override, id)?;
        let begin = variant.unwrap_or_else(|| begin.to_string());
        if let Some(known) = self.known(id, &begin, Act::Begin)? {
            return Ok(Some(known));
        }
        let sentinel = self.begin_content(content.as_ref());
        let (rules_before, opened, index) =
            match self.open_begin(rule, id, begin, &close, content, sentinel)? {
                modes::OpenBegin::Reused(known) => return Ok(Some(known)),
                modes::OpenBegin::Opened {
                    rules_before,
                    opened,
                    index,
                } => (rules_before, opened, index),
            };
        self.opened.push(Opened {
            rule: index,
            grammar: self.grammar,
            prefix: self.prefix,
            capture_lists_mode: self.capture_lists_mode,
            capture_names_mode: self.capture_names_mode,
            list: &object.patterns,
            id: id.to_owned(),
            repositories: self.repositories.clone(),
        });
        let saved_dropped = mem::replace(&mut self.dropped_missing, false);
        let patterns = self.rule_list(&object.patterns, id)?;
        let child_dropped = mem::replace(&mut self.dropped_missing, saved_dropped);
        let own = object
            .patterns
            .iter()
            .filter_map(|&pattern| self.external(self.grammar.rules[pattern].include.as_deref()?))
            .collect::<Vec<_>>();
        let embeds = own.contains(&External::Embeds);
        if !embeds && patterns.is_empty() && (own.contains(&External::Missing) || child_dropped) {
            if rules_before != index {
                return Err(GenerateError::DroppedBeginCaptures { id: id.to_owned() });
            }
            self.drop_begin(opened, index);
            self.resolve_sentinel(sentinel, None);
            return Ok(None);
        }
        self.resolve_sentinel(sentinel, Some(opened));
        if embeds && close.act == Act::End && one_backref(&close.regex) {
            if !patterns.is_empty() {
                return Err(GenerateError::EmbedsBesidePatterns { id: id.to_owned() });
            }
            let body =
                self.made_begin(&format!("{id}Body"), "\\G", &format!("(?={})", close.regex))?;
            self.tables.rules[index].patterns = vec![body];
            self.opened.retain(|opened| opened.rule != index);
            return Ok(Some(opened));
        }
        self.tables.rules[index].patterns = patterns;
        Ok(Some(opened))
    }

    /// Structural cache key for `rule` under [`Identity::Content`], including
    /// rewritten heredoc begin/end expressions when present.
    fn content_key(
        &self,
        rule: RuleId,
        begin_override: Option<&str>,
        end_override: Option<&str>,
    ) -> Option<(Vec<usize>, String)> {
        match (self.language.identity, begin_override, end_override) {
            (Identity::Id, _, _) | (Identity::Content, Some(_), None) => None,
            (Identity::Content, begin_ov, end_ov) => {
                let mut text = String::new();
                shape(self.grammar, rule, &mut text);
                if let (Some(b), Some(e)) = (begin_ov, end_ov) {
                    text.push_str("|B=");
                    text.push_str(b);
                    text.push_str("|E=");
                    text.push_str(e);
                }
                Some((self.repo_key(), text))
            }
        }
    }

    /// Marks `content` as in progress and returns its sentinel pattern index.
    fn begin_content(&mut self, content: Option<&(Vec<usize>, String)>) -> Option<usize> {
        let key = content?;
        let mark = usize::MAX - self.next_pending;
        self.next_pending += 1;
        self.contents
            .insert(key.clone(), ContentSlot::InProgress(mark));
        Some(mark)
    }

    /// Records the finished [`ContentSlot`] entry for `content`.
    fn record_content(&mut self, content: Option<(Vec<usize>, String)>, resolved: Option<usize>) {
        if let Some(key) = content {
            self.contents.insert(key, ContentSlot::Ready(resolved));
        }
    }

    /// Patches `sentinel` in rule pattern lists only when it was handed out.
    fn resolve_sentinel(&mut self, sentinel: Option<usize>, resolved: Option<usize>) {
        if let Some(mark) = sentinel
            && self.used_sentinels.remove(&mark)
        {
            self.patch_sentinel(mark, resolved);
        }
    }

    /// Replaces every occurrence of `sentinel` in rule pattern lists with
    /// `resolved`, or removes it when `resolved` is `None`.
    fn patch_sentinel(&mut self, sentinel: usize, resolved: Option<usize>) {
        for rule in &mut self.tables.rules {
            match resolved {
                Some(target) => {
                    for slot in &mut rule.patterns {
                        if *slot == sentinel {
                            *slot = target;
                        }
                    }
                }
                None => rule.patterns.retain(|&slot| slot != sentinel),
            }
        }
    }

    /// Drops the begin at the index `opened`, its end, its rule at the index
    /// `rule`, and any nested capture rules written after them.
    /// Each dropped begin's contents then map to `None`.
    fn drop_begin(&mut self, opened: usize, rule: usize) {
        debug_assert!(
            self.tables.patterns.len() >= opened + 2,
            "begin and end written"
        );
        debug_assert!(self.tables.rules.len() > rule, "the begin's rule written");
        self.tables.patterns.truncate(opened);
        self.tables.rules.truncate(rule);
        self.rule_origins.truncate(rule);
        self.patterns.retain(|_, &mut index| index < opened);
        self.pattern_captures.retain(|&index, _| index < opened);
        for known in self.contents.values_mut() {
            if matches!(*known, ContentSlot::Ready(Some(index)) if index >= opened) {
                *known = ContentSlot::Ready(None);
            }
        }
        self.capture_lists.retain(|_, &mut index| index < rule);
        self.owner_contexts.retain(|_, &mut index| index < rule);
        self.opened.retain(|opened| opened.rule < rule);
    }

    /// The index of a begin that the language makes up, named `id`, which it
    /// adds the first time with its end and a rule with no patterns.
    fn made_begin(&mut self, id: &str, begin: &str, end: &str) -> Result<usize, GenerateError> {
        if let Some(known) = self.known(id, begin, Act::Begin)? {
            return Ok(known);
        }
        let opened = self.put(id.to_owned(), begin.to_owned(), Act::Begin)?;
        let closed = self.put(format!("{id}End"), end.to_owned(), Act::End)?;
        self.put_rule(id, Some(closed), None)?;
        Ok(opened)
    }

    /// The index of the pattern `id`, or `None` when no pattern has that id
    /// yet.
    ///
    /// # Errors
    ///
    /// [`GenerateError::IdTaken`] when the pattern `id` has another
    /// expression than `regex`, or another act than `act`.
    fn known(&self, id: &str, regex: &str, act: Act) -> Result<Option<usize>, GenerateError> {
        let Some(&index) = self.patterns.get(id) else {
            return Ok(None);
        };
        let pattern = &self.tables.patterns[index];
        if pattern.regex != regex || pattern.act != act {
            return Err(GenerateError::IdTaken { id: id.to_owned() });
        }
        Ok(Some(index))
    }

    /// Writes a pattern, and returns its index.
    ///
    /// A pattern written again unchanged keeps its first place.
    /// A capture list can reach a match while the match waits for its
    /// captures, and the match then keeps the place the list gave it.
    ///
    /// # Errors
    ///
    /// [`GenerateError::IdTaken`] when the id names another expression or
    /// act, such as a begin's end id `FooEnd` and a repository entry
    /// `foo-end`.
    fn put(&mut self, id: String, regex: String, act: Act) -> Result<usize, GenerateError> {
        if let Some(known) = self.known(&id, &regex, act)? {
            return Ok(known);
        }
        let index = self.tables.patterns.len();
        self.patterns.insert(id.clone(), index);
        self.tables.patterns.push(Pattern {
            id,
            regex,
            act,
            name: Vec::new(),
            captures: Vec::new(),
        });
        Ok(index)
    }

    /// Writes an empty rule, and returns its index.
    ///
    /// # Errors
    ///
    /// [`GenerateError::IdTaken`] when a rule already has the id, such as a
    /// capture list's `Nested0` and a begin under the key `nested0`.
    fn put_rule(
        &mut self,
        id: &str,
        end: Option<usize>,
        origin: Option<(&'a UnlinkedGrammar, RuleId)>,
    ) -> Result<usize, GenerateError> {
        if self.tables.rules.iter().any(|known| known.id == id) {
            return Err(GenerateError::IdTaken { id: id.to_owned() });
        }
        let (name, content, apply_end_last) = match origin {
            Some((grammar, rule)) => (
                scope_parts(&grammar.rules[rule].name),
                scope_parts(&grammar.rules[rule].content_name),
                grammar.rules[rule].apply_end_last,
            ),
            None => (Vec::new(), Vec::new(), false),
        };
        self.tables.rules.push(Rule {
            id: id.to_owned(),
            name,
            content,
            end,
            apply_end_last,
            patterns: Vec::new(),
        });
        self.rule_origins.push(origin);
        Ok(self.tables.rules.len() - 1)
    }
}
