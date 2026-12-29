//! Variant splitting, pattern/rule registration, and content-dedup sentinels.

use std::mem;

use nishiki_textmate::__internal::compile::{RuleId, UnlinkedRule};

use super::{
    ContentSlot, Opened, RegisterOpts, Walk,
    modes::{self, OpenBegin},
    text::{capture_scopes, close_spec, one_backref, scope_parts, shape},
};
use crate::unstable::codegen::{
    error::GenerateError,
    split::{self, Variant},
    tables::{Act, CaptureLists, CaptureNames, External, Identity, Split},
};

impl<'a> Walk<'a> {
    /// The expression of each pattern that `rule` becomes when its name or
    /// content name contains a group's text, or `None`.
    ///
    /// A match whose capture names alone hold one becomes what
    /// [`crate::unstable::codegen::tables::RuleTables::capture_names`] shows.
    ///
    /// # Errors
    ///
    /// [`GenerateError::Split`], naming `id`, when the split cannot read the
    /// group.
    pub(super) fn variants(
        &self,
        rule: RuleId,
        id: &str,
    ) -> Result<Option<Vec<Variant>>, GenerateError> {
        let Some(object) = self.grammar.rules.get(rule) else {
            return Ok(None);
        };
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
            .filter_map(|capture| self.grammar.rules.get(capture.rule))
            .flat_map(|r| r.name.iter());
        let end = object
            .begin
            .as_ref()
            .and_then(|_| object.until.as_deref().or(object.end.as_deref()));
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
                    .filter_map(|capture| self.grammar.rules.get(capture.rule))
                    .flat_map(|r| r.name.iter());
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
    pub(super) fn register_match(
        &mut self,
        rule: RuleId,
        id: &str,
        regex: String,
        scope_sub: Option<(usize, &str)>,
    ) -> Result<usize, GenerateError> {
        if let Some(known) = self.known(id, &regex, Act::Match)? {
            return Ok(known);
        }
        let captures = self
            .grammar
            .rules
            .get(rule)
            .and_then(|r| r.captures.as_deref());
        let (index, cap_rules) = if self.capture_lists_mode == CaptureLists::OwnerNamed {
            let index = self.put(id.to_owned(), regex, Act::Match)?;
            let cap_rules = self.captures(captures, id)?;
            (index, cap_rules)
        } else {
            let cap_rules = self.captures(captures, id)?;
            let index = self.put(id.to_owned(), regex, Act::Match)?;
            (index, cap_rules)
        };
        let name = self
            .grammar
            .rules
            .get(rule)
            .map_or_else(Vec::new, |r| scope_parts(&r.name, scope_sub));
        let cap_scopes = capture_scopes(self.grammar, captures, scope_sub);
        let hand_nested = self.hand_captures(captures);
        self.set_pattern_meta(index, name, cap_scopes, cap_rules, hand_nested);
        let named = captures.unwrap_or_default().iter().any(|capture| {
            self.grammar
                .rules
                .get(capture.rule)
                .is_some_and(|object| !object.name.is_empty() || !object.patterns.is_empty())
        });
        if named {
            self.named_captures.insert(index);
        }
        Ok(index)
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
    pub(super) fn register(
        &mut self,
        rule: RuleId,
        id: &str,
        variant: Option<String>,
    ) -> Result<Option<usize>, GenerateError> {
        self.register_with(
            rule,
            id,
            RegisterOpts {
                variant,
                ..RegisterOpts::default()
            },
        )
    }

    /// Registers `rule` under `id`, applying any overrides in `opts`.
    pub(super) fn register_with(
        &mut self,
        rule: RuleId,
        id: &str,
        opts: RegisterOpts<'_>,
    ) -> Result<Option<usize>, GenerateError> {
        let RegisterOpts {
            variant,
            end_override,
            shared_end_id,
            inner_context,
            scope_sub,
        } = opts;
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
        let no_act = || GenerateError::NoAct { id: id.to_owned() };
        let object: &'a UnlinkedRule = self.grammar.rules.get(rule).ok_or_else(no_act)?;
        if let Some(matched) = &object.matched {
            let regex = variant.unwrap_or_else(|| matched.to_string());
            let index = self.register_match(rule, id, regex, scope_sub)?;
            self.record_content(content, Some(index));
            Ok(Some(index))
        } else {
            let begin = object.begin.as_ref().ok_or_else(no_act)?;
            let close = close_spec(object, end_override, id)?;
            let begin = variant.unwrap_or_else(|| begin.to_string());
            if let Some(known) = self.known(id, &begin, Act::Begin)? {
                return Ok(Some(known));
            }
            let sentinel = self.begin_content(content.as_ref());
            let (rules_before, opened, index) = match self.open_begin(modes::BeginOpen {
                rule,
                id,
                begin,
                close: &close,
                shared_end_id,
                scope_sub,
                content,
                sentinel,
            })? {
                OpenBegin::Reused(known) => return Ok(Some(known)),
                OpenBegin::Opened {
                    rules_before,
                    opened,
                    index,
                } => (rules_before, opened, index),
            };
            let list_context = inner_context.unwrap_or(id);
            self.push_opened(index, &object.patterns, list_context);
            let saved_dropped = mem::replace(&mut self.dropped_missing, false);
            let (patterns, trace) =
                self.with_trace(|walk| walk.rule_list(&object.patterns, list_context))?;
            let child_dropped = mem::replace(&mut self.dropped_missing, saved_dropped);
            let own_includes: Vec<(&str, External)> = object
                .patterns
                .iter()
                .filter_map(|&pattern| {
                    let inc = self.grammar.rules.get(pattern)?.include.as_deref()?;
                    Some((inc, self.external(inc)?))
                })
                .collect();
            let embeds = own_includes.iter().any(|&(_, ext)| ext == External::Embeds);
            let missing = own_includes
                .iter()
                .any(|&(_, ext)| ext == External::Missing);
            if !embeds && patterns.is_empty() && (missing || child_dropped) {
                if rules_before != index {
                    return Err(GenerateError::DroppedBeginCaptures { id: id.to_owned() });
                }
                self.drop_begin(opened, index);
                self.resolve_sentinel(sentinel, None);
                return Ok(None);
            }
            self.resolve_sentinel(sentinel, Some(opened));
            let embed_scope = own_includes
                .iter()
                .find_map(|&(inc, ext)| (ext == External::Embeds).then_some(inc))
                .or_else(|| {
                    own_includes
                        .iter()
                        .find_map(|&(inc, ext)| (ext == External::AddsNothing).then_some(inc))
                });
            let end_backref = (embeds && close.act == Act::End && one_backref(&close.regex))
                .then_some(close.regex.as_str());
            self.finish_begin_patterns(
                index,
                id,
                object,
                embed_scope,
                end_backref,
                patterns,
                trace,
            )?;
            Ok(Some(opened))
        }
    }

    /// Records an opened begin/end rule for pass 2 of
    /// [`crate::unstable::codegen::tables::Reentry::WithinWalk`].
    pub(super) fn push_opened(&mut self, rule: usize, list: &'a [RuleId], id: &str) {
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
            rule,
            grammar,
            prefix,
            capture_lists_mode: *capture_lists_mode,
            capture_names_mode: *capture_names_mode,
            list,
            id: id.to_owned(),
            repositories: repositories.clone(),
        });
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
            (Identity::Id, _, _)
            | (Identity::Content | Identity::ContentWithEnds, Some(_), None) => None,
            (Identity::Content | Identity::ContentWithEnds, begin_ov, end_ov) => {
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
    pub(super) fn record_content(
        &mut self,
        content: Option<(Vec<usize>, String)>,
        resolved: Option<usize>,
    ) {
        if let Some(key) = content {
            self.contents.insert(key, ContentSlot::Ready(resolved));
        }
    }

    /// Patches `sentinel` in rule pattern lists only when it was handed out.
    pub(super) fn resolve_sentinel(&mut self, sentinel: Option<usize>, resolved: Option<usize>) {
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
        #[expect(
            clippy::iter_over_hash_type,
            reason = "order-independent in-place reset of ready slots"
        )]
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
    pub(super) fn made_begin(
        &mut self,
        id: &str,
        begin: &str,
        end: &str,
        embed: Option<&str>,
    ) -> Result<usize, GenerateError> {
        if let Some(known) = self.known(id, begin, Act::Begin)? {
            return Ok(known);
        }
        let opened = self.put(id.to_owned(), begin.to_owned(), Act::Begin)?;
        let closed = self.put(format!("{id}End"), end.to_owned(), Act::End)?;
        let rule = self.put_rule(id, Some(closed), None, None)?;
        if let Some(entry) = self.tables.rules.get_mut(rule) {
            entry.embed = embed.map(str::to_owned);
        }
        Ok(opened)
    }
}
