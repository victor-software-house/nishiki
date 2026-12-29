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
pub(super) mod csharp_split;
mod heredoc;
mod local_injection;
mod merge_words;
mod modes;
mod register;
mod text;
mod trace;
mod walk;

use std::{
    collections::{HashMap, HashSet},
    ptr,
};

use nishiki_textmate::__internal::compile::{Repository, RuleId, UnlinkedGrammar, UnlinkedRule};

use self::text::scope_parts;
use super::{
    error::GenerateError,
    tables::{
        Act, CaptureLists, CaptureNames, External, Pattern, Reentry, Rule, RuleTables, Tables,
    },
};

/// Optional overrides passed to [`Walk::register_with`].
#[derive(Default)]
pub(super) struct RegisterOpts<'b> {
    /// Replacement match or begin expression for a split/heredoc variant.
    pub(super) variant: Option<String>,
    /// Replacement end expression (used for split heredocs).
    pub(super) end_override: Option<String>,
    /// Shared end pattern id reused across variants under
    /// [`super::tables::Split::SharedEnd`].
    pub(super) shared_end_id: Option<&'b str>,
    /// Context name used when flattening a split rule's own `patterns` list
    /// (such as `"Ffi"` shared by `FfiImport` and `FfiExport`).
    pub(super) inner_context: Option<&'b str>,
    /// Split scope substitution `(group, alternative)`.
    pub(super) scope_sub: Option<(usize, &'b str)>,
}

/// What [`Walk::contents`] stores for a rule shape under
/// [`super::tables::Identity::Content`].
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
/// [`super::tables::Injection`] or an [`super::tables::AddedRule`] of
/// `language` names, by file name.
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
        owner_captures: Vec::new(),
        owner_capture_seen: HashSet::new(),
        named_captures: HashSet::new(),
        nested_ids: HashMap::new(),
        repositories: Vec::new(),
        rule_origins: Vec::new(),
        pattern_captures: HashMap::new(),
        next_pending: 0,
        used_sentinels: HashSet::new(),
        dropped_missing: false,
        saw_base: false,
        trace: None,
        lost_cache: HashMap::new(),
    };
    if language.reentry == Reentry::WithinRule {
        walk.expanding_top_level
            .insert(ptr::from_ref(grammar).addr());
    }
    let (first, first_trace) = walk.with_trace(|w| w.list(&grammar.patterns, "Root"))?;
    for &added in language.added_rules {
        walk.add_rule(added)?;
    }
    let (root, root_trace) = match language.reentry {
        Reentry::WithinRule => (first, first_trace),
        Reentry::WithinWalk => {
            walk.run_second_pass(grammar, language)?;
            walk.expanding.clear();
            walk.expanding_top_level.clear();
            walk.expanding_top_level
                .insert(ptr::from_ref(grammar).addr());
            walk.with_trace(|w| w.list(&grammar.patterns, "Root"))?
        }
    };
    if let Some(injection) = language.injected {
        walk.inject(injection)?;
    }
    let root = match language.merged_words {
        Some(merged) => walk.merge_words(merged, &root)?,
        None => root,
    };
    let index = walk.put_rule("Root", None, None, None)?;
    if let Some(rule) = walk.tables.rules.get_mut(index) {
        rule.patterns = root;
    }
    walk.apply_trace(index, root_trace);
    if language.base_slots && walk.saw_base {
        let base_idx = walk.put("Base".to_owned(), String::new(), Act::Match)?;
        walk.patch_base_slots(base_idx);
    }
    if let Some(local) = language.local_injection {
        let &(_, inj_rule) = grammar
            .injections
            .iter()
            .find(|(selector, _)| &**selector == local.selector)
            .ok_or_else(|| GenerateError::LocalInjection {
                selector: local.selector.to_owned(),
            })?;
        let inj_patterns = &grammar
            .rules
            .get(inj_rule)
            .ok_or_else(|| GenerateError::LocalInjection {
                selector: local.selector.to_owned(),
            })?
            .patterns;
        let repeat = walk.list(inj_patterns, "Injection")?;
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
    /// The grammars that [`External::Pattern`], [`super::tables::Injection`]
    /// and [`super::tables::AddedRule`] read, by file name.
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
    /// Deduplicated rule indices by flattened pattern list and optional
    /// embedded scope under [`CaptureLists::OwnerNamed`].
    owner_contexts: HashMap<(Vec<usize>, Option<String>), usize>,
    /// Each pattern's index in the tables by active repositories and its rule
    /// object's text, under [`super::tables::Identity::Content`].
    contents: HashMap<(Vec<usize>, String), ContentSlot>,
    /// The lists being expanded, by grammar address and rule id, in the scope
    /// [`RuleTables::reentry`] sets.
    expanding: HashSet<(usize, RuleId)>,
    /// Grammar addresses whose top-level list is being expanded.
    expanding_top_level: HashSet<usize>,
    /// Each rule the walk opened, for the second pass of
    /// [`Reentry::WithinWalk`].
    opened: Vec<Opened<'a>>,
    /// Each [`CaptureLists::OwnerNamed`] capture list seen in pass 1, re-run
    /// and re-deduplicated in pass 2 of [`Reentry::WithinWalk`].
    owner_captures: Vec<captures::OwnerCapture<'a>>,
    /// `(pattern, group)` pairs already recorded in [`Self::owner_captures`],
    /// preventing duplicate entries when pass 2 revisits known begin patterns.
    owner_capture_seen: HashSet<(usize, u8)>,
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
    /// Active per-rule trace for transitive embeds and `$base` slots.
    trace: Option<trace::RuleTrace>,
    /// Memoized pre-walk drop outcomes for
    /// [`super::tables::EmptyRules::DropsLost`], keyed by grammar address, rule
    /// id, and active repository addresses.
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
    /// Whether the list entry `object` is left out of its list: its own
    /// patterns are one [`External::DropsItsEntry`] include.
    pub(super) fn drops(&self, object: &UnlinkedRule) -> bool {
        let [only] = *object.patterns else {
            return false;
        };
        self.grammar
            .rules
            .get(only)
            .and_then(|rule| rule.include.as_deref())
            .and_then(|include| self.external(include))
            == Some(External::DropsItsEntry)
    }

    /// The id of the inline pattern at `index` in the list `context`: the
    /// language's name for it, or `<context>At<index>`.
    pub(super) fn inline_id(&self, context: &str, index: usize) -> String {
        let id = format!("{context}At{index}");
        self.language
            .pattern_names
            .iter()
            .find(|&&(derived, _)| derived == id)
            .map_or(id, |&(_, name)| name.to_owned())
    }

    /// Runs `walk` with the own repository of the rule object `rule`, when
    /// it has one, in [`Walk::repositories`].
    pub(super) fn within<T>(
        &mut self,
        rule: RuleId,
        id: &str,
        walk: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let grammar = self.grammar;
        let Some(repository) = grammar.rules.get(rule).and_then(|r| r.repository.as_ref()) else {
            return walk(self);
        };
        self.repositories.push((grammar, repository, id.to_owned()));
        let out = walk(self);
        self.repositories.pop();
        out
    }

    /// The active repository addresses for the grammar being walked.
    pub(super) fn repo_key(&self) -> Vec<usize> {
        self.repositories
            .iter()
            .filter(|(holder, _, _)| ptr::eq(*holder, self.grammar))
            .map(|(_, repository, _)| ptr::from_ref(*repository).addr())
            .collect()
    }

    /// The index of the pattern `id`, or `None` when no pattern has that id
    /// yet.
    ///
    /// # Errors
    ///
    /// [`GenerateError::IdTaken`] when the pattern `id` has another
    /// expression than `regex`, or another act than `act`.
    pub(super) fn known(
        &self,
        id: &str,
        regex: &str,
        act: Act,
    ) -> Result<Option<usize>, GenerateError> {
        let Some((index, pattern)) = self
            .patterns
            .get(id)
            .copied()
            .and_then(|index| self.tables.patterns.get(index).map(|p| (index, p)))
        else {
            return Ok(None);
        };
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
    pub(super) fn put(
        &mut self,
        id: String,
        regex: String,
        act: Act,
    ) -> Result<usize, GenerateError> {
        if let Some(known) = self.known(&id, &regex, act)? {
            return Ok(known);
        }
        let from_included = (!self.prefix.is_empty())
            .then(|| id.strip_prefix(self.prefix).unwrap_or(&id).to_owned());
        let index = self.tables.patterns.len();
        self.patterns.insert(id.clone(), index);
        self.tables.patterns.push(Pattern {
            id,
            regex,
            act,
            name: Vec::new(),
            captures: Vec::new(),
            nested: Vec::new(),
            hand_nested: Vec::new(),
            from_included,
            split_word: None,
            split_source: None,
            begin_rule: None,
        });
        Ok(index)
    }

    /// Writes an empty rule, and returns its index.
    ///
    /// # Errors
    ///
    /// [`GenerateError::IdTaken`] when a rule already has the id, such as a
    /// capture list's `Nested0` and a begin under the key `nested0`.
    pub(super) fn put_rule(
        &mut self,
        id: &str,
        end: Option<usize>,
        origin: Option<(&'a UnlinkedGrammar, RuleId)>,
        scope_sub: Option<(usize, &str)>,
    ) -> Result<usize, GenerateError> {
        if self.tables.rules.iter().any(|known| known.id == id) {
            return Err(GenerateError::IdTaken { id: id.to_owned() });
        }
        let (name, content, apply_end_last) = origin
            .and_then(|(grammar, rule)| grammar.rules.get(rule))
            .map_or_else(
                || (Vec::new(), Vec::new(), false),
                |origin_rule| {
                    (
                        scope_parts(&origin_rule.name, scope_sub),
                        scope_parts(&origin_rule.content_name, scope_sub),
                        origin_rule.apply_end_last,
                    )
                },
            );
        self.tables.rules.push(Rule {
            id: id.to_owned(),
            name,
            content,
            end,
            apply_end_last,
            embed: None,
            transitive_embed: None,
            embeds_after_own: false,
            sibling_includes: Vec::new(),
            patterns: Vec::new(),
            base_patterns: None,
        });
        self.rule_origins.push(origin);
        Ok(self.tables.rules.len() - 1)
    }
}
