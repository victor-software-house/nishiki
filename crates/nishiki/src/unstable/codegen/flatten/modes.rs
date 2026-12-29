//! Mode-specific walk methods for [`Walk`]: cross-grammar includes, begin
//! opening order, and `SplitsExpandedWords`.

use std::{collections::HashSet, mem, ptr};

use nishiki_textmate::__internal::compile::{
    RuleId, UnlinkedCapture, UnlinkedGrammar, UnlinkedRule,
};

use super::{
    ContentSlot, Scope, Walk, csharp_split,
    text::{CloseSpec, capture_scopes, close_spec, entry, pascal},
};
use crate::unstable::codegen::{
    error::GenerateError,
    tables::{Act, CaptureLists, EmptyRules, External, HandCapture, Identity, IncludedGrammar},
};

/// Inputs for opening a begin rule via [`Walk::open_begin`].
pub(super) struct BeginOpen<'a, 'b> {
    /// Source rule id in `self.grammar`.
    pub(super) rule: RuleId,
    /// Pattern and rule identifier.
    pub(super) id: &'b str,
    /// Begin regex (possibly overridden for a split or heredoc).
    pub(super) begin: String,
    /// Closing end or while specification.
    pub(super) close: &'b CloseSpec<'a>,
    /// Optional shared end pattern id reused across [`Split::SharedEnd`]
    /// copies.
    pub(super) shared_end_id: Option<&'b str>,
    /// Optional split scope substitution `(group, alternative)`.
    pub(super) scope_sub: Option<(usize, &'b str)>,
    /// Optional content-deduplication key.
    pub(super) content: Option<(Vec<usize>, String)>,
    /// Optional in-progress sentinel pattern index.
    pub(super) sentinel: Option<usize>,
}

/// Outcome of [`Walk::open_begin`].
pub(super) enum OpenBegin {
    /// Walking `beginCaptures` already registered the begin at this index.
    Reused(usize),
    /// A new begin pattern, closing pattern, and rule were allocated.
    Opened {
        /// Rule count before allocating the begin's rule.
        rules_before: usize,
        /// Pattern index of the begin pattern.
        opened: usize,
        /// Rule index of the begin's rule.
        index: usize,
    },
}

impl<'a> Walk<'a> {
    /// Sets scope and nested-capture metadata on pattern `index` when not yet
    /// populated.
    pub(super) fn set_pattern_meta(
        &mut self,
        index: usize,
        name: Vec<String>,
        captures: Vec<(u8, Vec<String>)>,
        nested: Vec<(u8, usize)>,
        hand_nested: Vec<HandCapture>,
    ) {
        if !nested.is_empty() {
            let cap_rules: Vec<usize> = nested.iter().map(|&(_, rule)| rule).collect();
            self.pattern_captures.insert(index, cap_rules);
        }
        let Some(pattern) = self.tables.patterns.get_mut(index) else {
            return;
        };
        if pattern.name.is_empty() {
            pattern.name = name;
        }
        if pattern.captures.is_empty() {
            pattern.captures = captures;
        }
        if pattern.nested.is_empty() {
            pattern.nested = nested;
        }
        if pattern.hand_nested.is_empty() {
            pattern.hand_nested = hand_nested;
        }
    }

    /// Expands an include targeting one of [`RuleTables::included_grammars`],
    /// or back into the root grammar from inside an included grammar,
    /// switching grammar, prefix, and mode overrides for the duration.
    ///
    /// Returns `Ok(None)` when `include`'s scope is neither the root grammar
    /// nor listed in `included_grammars`.
    pub(super) fn try_included_grammar(
        &mut self,
        include: &str,
        context: &str,
    ) -> Result<Option<Vec<usize>>, GenerateError> {
        let (scope, opt_key) = include
            .split_once('#')
            .map_or((include, None), |(s, k)| (s, Some(k)));
        match (include, scope) {
            ("$base", _) => {
                self.saw_base = true;
                let enter_slot = self.language.base_slots
                    && self
                        .trace
                        .as_ref()
                        .is_some_and(|trace| trace.base_depth == 0);
                if let Some(trace) = self.trace.as_mut() {
                    if enter_slot {
                        trace.saw_base = true;
                        trace.base_patterns.push(usize::MAX);
                    }
                    trace.base_depth += 1;
                }
                let own = self.own;
                let inc = IncludedGrammar {
                    scope: "",
                    grammar: "",
                    prefix: "",
                    capture_lists: None,
                    capture_names: None,
                };
                let patterns = self.in_grammar(inc, own, |walk| walk.walk_top_level(own));
                if let Some(trace) = self.trace.as_mut() {
                    trace.base_depth -= 1;
                }
                Ok(Some(patterns?))
            }
            (_, s) if s == self.own.scope => {
                let own = self.own;
                if ptr::eq(self.grammar, own) {
                    let patterns = match opt_key {
                        Some(key) => self.key(key)?,
                        None => self.walk_top_level(own)?,
                    };
                    Ok(Some(patterns))
                } else {
                    let inc = IncludedGrammar {
                        scope: "",
                        grammar: "",
                        prefix: "",
                        capture_lists: None,
                        capture_names: None,
                    };
                    let patterns = self.in_grammar(inc, own, |walk| match opt_key {
                        Some(key) => walk.key(key),
                        None => walk.walk_top_level(own),
                    })?;
                    Ok(Some(patterns))
                }
            }
            _ => {
                let Some(&inc) = self
                    .language
                    .included_grammars
                    .iter()
                    .find(|inc| inc.scope == scope)
                else {
                    return Ok(None);
                };
                let target = self
                    .other(inc.grammar)
                    .ok_or_else(|| GenerateError::Include {
                        rule: context.to_owned(),
                        include: include.to_owned(),
                    })?;
                let patterns = self.in_grammar(inc, target, |walk| match opt_key {
                    Some(key) => walk.key(key),
                    None => walk.walk_top_level(target),
                })?;
                Ok(Some(patterns))
            }
        }
    }

    /// Walks the top-level pattern list of `grammar` unless it is already being
    /// expanded in the current scope.
    pub(super) fn walk_top_level(
        &mut self,
        grammar: &'a UnlinkedGrammar,
    ) -> Result<Vec<usize>, GenerateError> {
        let addr = ptr::from_ref(grammar).addr();
        if !self.expanding_top_level.insert(addr) {
            return Ok(Vec::new());
        }
        let ctx = format!("{}Root", self.prefix);
        let result = self.list(&grammar.patterns, &ctx);
        self.expanding_top_level.remove(&addr);
        result
    }

    /// Runs `body` with `self.grammar`, `self.prefix`, and mode overrides set
    /// for `inc`, restoring the previous state afterward.
    fn in_grammar<T>(
        &mut self,
        inc: IncludedGrammar,
        target: &'a UnlinkedGrammar,
        body: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let prev_grammar = mem::replace(&mut self.grammar, target);
        let prev_prefix = mem::replace(&mut self.prefix, inc.prefix);
        let prev_repositories = mem::take(&mut self.repositories);
        let prev_lists = mem::replace(
            &mut self.capture_lists_mode,
            inc.capture_lists.unwrap_or(self.language.capture_lists),
        );
        let prev_names = mem::replace(
            &mut self.capture_names_mode,
            inc.capture_names.unwrap_or(self.language.capture_names),
        );
        let out = body(self);
        self.grammar = prev_grammar;
        self.prefix = prev_prefix;
        self.repositories = prev_repositories;
        self.capture_lists_mode = prev_lists;
        self.capture_names_mode = prev_names;
        out
    }

    /// Opens a begin pattern, its closing pattern, and its rule, walking
    /// `beginCaptures` and closing captures in the order required by
    /// `self.capture_lists_mode`.
    pub(super) fn open_begin(
        &mut self,
        input: BeginOpen<'a, '_>,
    ) -> Result<OpenBegin, GenerateError> {
        let BeginOpen {
            rule,
            id,
            begin,
            close,
            shared_end_id,
            scope_sub,
            content,
            sentinel,
        } = input;
        let object: &'a UnlinkedRule = self
            .grammar
            .rules
            .get(rule)
            .ok_or_else(|| GenerateError::NoAct { id: id.to_owned() })?;
        let begin_captures = object
            .begin_captures
            .as_deref()
            .or(object.captures.as_deref());
        let end_captures = close.captures.or(object.captures.as_deref());
        let end_id = shared_end_id.map_or_else(|| format!("{id}{}", close.suffix), str::to_owned);
        if self.capture_lists_mode == CaptureLists::OwnerNamed {
            let rules_before = self.tables.rules.len();
            let opened = self.put(id.to_owned(), begin, Act::Begin)?;
            self.record_content(content, Some(opened));
            let closed = self.put(end_id.clone(), close.regex.clone(), close.act)?;
            let index = self.put_rule(id, Some(closed), Some((self.grammar, rule)), scope_sub)?;
            let begin_caps = self.captures(begin_captures, id)?;
            let begin_hand = self.hand_captures(begin_captures);
            self.set_pattern_meta(
                opened,
                Vec::new(),
                capture_scopes(self.grammar, begin_captures, scope_sub),
                begin_caps,
                begin_hand,
            );
            let end_caps = self.captures(end_captures, &end_id)?;
            let end_hand = self.hand_captures(end_captures);
            self.set_pattern_meta(
                closed,
                Vec::new(),
                capture_scopes(self.grammar, end_captures, scope_sub),
                end_caps,
                end_hand,
            );
            Ok(OpenBegin::Opened {
                rules_before,
                opened,
                index,
            })
        } else {
            let begin_caps = self.captures(begin_captures, id)?;
            if let Some(known) = self.known(id, &begin, Act::Begin)? {
                self.record_content(content, Some(known));
                self.resolve_sentinel(sentinel, Some(known));
                return Ok(OpenBegin::Reused(known));
            }
            let rules_before = self.tables.rules.len();
            let opened = self.put(id.to_owned(), begin, Act::Begin)?;
            let begin_hand = self.hand_captures(begin_captures);
            self.set_pattern_meta(
                opened,
                Vec::new(),
                capture_scopes(self.grammar, begin_captures, scope_sub),
                begin_caps,
                begin_hand,
            );
            self.record_content(content, Some(opened));
            let closed =
                self.register_close(&end_id, close, end_captures, shared_end_id, scope_sub)?;
            let index = self.put_rule(id, Some(closed), Some((self.grammar, rule)), scope_sub)?;
            Ok(OpenBegin::Opened {
                rules_before,
                opened,
                index,
            })
        }
    }

    /// Registers or reuses a closing `end`/`while` pattern, honoring shared
    /// split ends and [`Identity::ContentWithEnds`] deduplication.
    fn register_close(
        &mut self,
        end_id: &str,
        close: &CloseSpec<'a>,
        end_captures: Option<&'a [UnlinkedCapture]>,
        shared_end_id: Option<&str>,
        scope_sub: Option<(usize, &str)>,
    ) -> Result<usize, GenerateError> {
        if shared_end_id.is_some()
            && let Some(known) = self.known(end_id, &close.regex, close.act)?
        {
            return Ok(known);
        }
        let end_scopes = capture_scopes(self.grammar, end_captures, scope_sub);
        let end_caps = self.captures(end_captures, end_id)?;
        let end_key = (self.language.identity == Identity::ContentWithEnds).then(|| {
            let key = format!(
                "END|{}|{}|{end_scopes:?}|{end_caps:?}",
                close.act.role(),
                close.regex
            );
            (self.repo_key(), key)
        });
        if let Some(key) = &end_key
            && let Some(&ContentSlot::Ready(Some(known))) = self.contents.get(key)
        {
            return Ok(known);
        }
        let closed = self.put(end_id.to_owned(), close.regex.clone(), close.act)?;
        let end_hand = self.hand_captures(end_captures);
        self.set_pattern_meta(closed, Vec::new(), end_scopes, end_caps, end_hand);
        if let Some(key) = end_key {
            self.contents.insert(key, ContentSlot::Ready(Some(closed)));
        }
        Ok(closed)
    }

    /// Registers a match or begin under [`CaptureNames::SplitsExpandedWords`],
    /// sharing one end/while and rule across all split begin variants.
    pub(super) fn register_expanded_words(
        &mut self,
        rule: RuleId,
        id: &str,
    ) -> Result<Vec<usize>, GenerateError> {
        let object: &'a UnlinkedRule = self
            .grammar
            .rules
            .get(rule)
            .ok_or_else(|| GenerateError::NoAct { id: id.to_owned() })?;
        let regex = object
            .matched
            .as_deref()
            .or(object.begin.as_deref())
            .ok_or_else(|| GenerateError::NoAct { id: id.to_owned() })?;
        let applied: Option<&[UnlinkedCapture]> = if object.matched.is_some() {
            object.captures.as_deref()
        } else {
            object
                .begin_captures
                .as_deref()
                .or(object.captures.as_deref())
        };
        let all_names: Vec<&str> = object
            .name
            .iter()
            .chain(object.content_name.iter())
            .chain(
                applied
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|c| self.grammar.rules.get(c.rule))
                    .flat_map(|r| r.name.iter()),
            )
            .map(AsRef::as_ref)
            .collect();
        let Some(split) = csharp_split::split_words(regex, all_names, id)? else {
            return Ok(self.register(rule, id, None)?.into_iter().collect());
        };
        if object.matched.is_some() {
            let mut out = Vec::with_capacity(split.variants.len());
            for variant in split.variants {
                let pid = match &variant.word {
                    Some(word) => format!("{id}{}", pascal(word, self.language.key_spellings)),
                    None => id.to_owned(),
                };
                let sub = variant.word.as_deref().map(|w| (split.group, w));
                let idx = self.register_match(rule, &pid, variant.regex, sub)?;
                if let Some(pat) = self.tables.patterns.get_mut(idx) {
                    if variant.word.is_none() {
                        csharp_split::drop_unexpanded_dollar_scopes(pat);
                    }
                    pat.split_word = variant.word;
                    pat.split_source = Some(regex.to_owned());
                }
                out.push(idx);
            }
            return Ok(out);
        }
        self.register_expanded_begin(rule, id, regex, split)
    }

    /// Registers a split begin under [`CaptureNames::SplitsExpandedWords`]:
    /// each variant gets its own begin pattern, and all share one end/while
    /// pattern and one rule `id`.
    fn register_expanded_begin(
        &mut self,
        rule: RuleId,
        id: &str,
        source_regex: &str,
        split: csharp_split::WordSplit,
    ) -> Result<Vec<usize>, GenerateError> {
        let object: &'a UnlinkedRule = self
            .grammar
            .rules
            .get(rule)
            .ok_or_else(|| GenerateError::NoAct { id: id.to_owned() })?;
        let close = close_spec(object, None, id)?;
        let begin_captures = object
            .begin_captures
            .as_deref()
            .or(object.captures.as_deref());
        let mut out = Vec::with_capacity(split.variants.len());
        for variant in split.variants {
            let pid = match &variant.word {
                Some(word) => format!("{id}{}", pascal(word, self.language.key_spellings)),
                None => id.to_owned(),
            };
            if let Some(known) = self.known(&pid, &variant.regex, Act::Begin)? {
                out.push(known);
                continue;
            }
            let caps = self.captures(begin_captures, &pid)?;
            let opened = self.put(pid, variant.regex, Act::Begin)?;
            let hand = self.hand_captures(begin_captures);
            let sub = variant.word.as_deref().map(|w| (split.group, w));
            self.set_pattern_meta(
                opened,
                Vec::new(),
                capture_scopes(self.grammar, begin_captures, sub),
                caps,
                hand,
            );
            if let Some(pat) = self.tables.patterns.get_mut(opened) {
                if variant.word.is_none() {
                    csharp_split::drop_unexpanded_dollar_scopes(pat);
                }
                pat.split_word = variant.word;
                pat.split_source = Some(source_regex.to_owned());
                pat.begin_rule = Some(id.to_owned());
            }
            out.push(opened);
        }
        let same_origin =
            self.tables
                .rules
                .iter()
                .enumerate()
                .find(|(_, known)| known.id == id)
                .is_some_and(|(idx, _)| {
                    self.rule_origins.get(idx).copied().flatten().is_some_and(
                        |(grammar, origin)| ptr::eq(grammar, self.grammar) && origin == rule,
                    )
                });
        if !same_origin {
            let end_id = format!("{id}{}", close.suffix);
            let end_captures = close.captures.or(object.captures.as_deref());
            let end_caps = self.captures(end_captures, &end_id)?;
            let closed = self.put(end_id, close.regex, close.act)?;
            let end_hand = self.hand_captures(end_captures);
            self.set_pattern_meta(
                closed,
                Vec::new(),
                capture_scopes(self.grammar, end_captures, None),
                end_caps,
                end_hand,
            );
            let index = self.put_rule(id, Some(closed), Some((self.grammar, rule)), None)?;
            self.push_opened(index, &object.patterns, id);
            let saved_dropped = mem::replace(&mut self.dropped_missing, false);
            let (patterns, trace) = self.with_trace(|walk| walk.rule_list(&object.patterns, id))?;
            self.dropped_missing = saved_dropped;
            if let Some(rule_entry) = self.tables.rules.get_mut(index) {
                rule_entry.patterns = patterns;
            }
            self.apply_trace(index, trace);
        }
        Ok(out)
    }

    /// Whether `rule` is dropped before walking under
    /// [`EmptyRules::DropsLost`]: a non-match rule with non-empty `patterns`
    /// where every child resolves to nothing (`External::Missing`, unknown
    /// `#key`, or a dropped child).
    pub(super) fn is_lost_rule(&mut self, rule: RuleId) -> bool {
        if self.language.empty_rules != EmptyRules::DropsLost {
            return false;
        }
        let mut seen = HashSet::new();
        let repos = self.repositories.clone();
        self.lost_rule(self.grammar, &repos, rule, &mut seen)
    }

    /// Recursive helper for [`Walk::is_lost_rule`], memoized by grammar, rule,
    /// and active repository addresses.
    fn lost_rule(
        &mut self,
        grammar: &'a UnlinkedGrammar,
        repos: &[Scope<'a>],
        rule: RuleId,
        seen: &mut HashSet<(usize, RuleId)>,
    ) -> bool {
        let Some(obj) = grammar
            .rules
            .get(rule)
            .filter(|obj| obj.matched.is_none() && !obj.patterns.is_empty())
        else {
            return false;
        };
        let grammar_addr = ptr::from_ref(grammar).addr();
        let guard = (grammar_addr, rule);
        if !seen.insert(guard) {
            return false;
        }
        let repo_addrs: Vec<usize> = repos
            .iter()
            .filter(|(holder, _, _)| ptr::eq(*holder, grammar))
            .map(|(_, repo, _)| ptr::from_ref(*repo).addr())
            .collect();
        let cache_key = (grammar_addr, rule, repo_addrs);
        let lost = if let Some(&cached) = self.lost_cache.get(&cache_key) {
            cached
        } else {
            let kept = if let Some(repository) = &obj.repository {
                let mut next = repos.to_vec();
                next.push((grammar, repository, String::new()));
                obj.patterns
                    .iter()
                    .any(|&child| !self.lost_entry(grammar, &next, child, seen))
            } else {
                obj.patterns
                    .iter()
                    .any(|&child| !self.lost_entry(grammar, repos, child, seen))
            };
            let lost = !kept;
            self.lost_cache.insert(cache_key, lost);
            lost
        };
        seen.remove(&guard);
        lost
    }

    /// Whether one child entry inside a rule's `patterns` resolves to nothing.
    fn lost_entry(
        &mut self,
        grammar: &'a UnlinkedGrammar,
        repos: &[Scope<'a>],
        rule: RuleId,
        seen: &mut HashSet<(usize, RuleId)>,
    ) -> bool {
        let Some(obj) = grammar.rules.get(rule) else {
            return false;
        };
        match obj.include.as_deref() {
            None => self.lost_rule(grammar, repos, rule, seen),
            Some(include)
                if include == "$self" || include == "$base" || include == grammar.scope =>
            {
                false
            }
            Some(include) => {
                if let Some(key) = include.strip_prefix('#') {
                    let target = repos
                        .iter()
                        .rev()
                        .filter(|(holder, _, _)| ptr::eq(*holder, grammar))
                        .find_map(|(_, repo, _)| entry(repo, key))
                        .or_else(|| entry(&grammar.repository, key));
                    target.is_none_or(|target| self.lost_rule(grammar, repos, target, seen))
                } else {
                    let (scope, opt_key) = include
                        .split_once('#')
                        .map_or((include, None), |(s, k)| (s, Some(k)));
                    let target_grammar = if scope == self.own.scope {
                        Some(self.own)
                    } else {
                        self.language
                            .included_grammars
                            .iter()
                            .find(|inc| inc.scope == scope)
                            .and_then(|inc| self.other(inc.grammar))
                    };
                    if let Some(target_g) = target_grammar {
                        opt_key.is_some_and(|key| {
                            entry(&target_g.repository, key)
                                .is_none_or(|target| self.lost_rule(target_g, &[], target, seen))
                        })
                    } else {
                        !matches!(self.external(include), Some(External::Embeds))
                    }
                }
            }
        }
    }
}
