//! Depth-first rule compilation and include resolution for [`Builder`].

use nishiki_core::HandOffTarget;

use super::{Builder, Entry, MAX_DEPTH, PendingCapture, PendingRule, Source};
use crate::{
    compile::{Repository, RuleId, UnlinkedCapture, UnlinkedGrammar},
    table::{Matching, NONE},
};

/// The repositories an include can name, innermost last.
type Repositories<'a> = [&'a Repository];

/// What a rule object is compiled for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RulePurpose {
    /// The patterns of a capture, whatever the rule matches.
    Capture,
    /// A rule of its own.
    Pattern,
}

impl<'a> Builder<'a> {
    /// The grammar of `source`.
    pub(super) fn grammar(&self, source: Source) -> &'a UnlinkedGrammar {
        match source {
            Source::Root => self.root,
            Source::Set(index) => self.set.get(index).copied().unwrap_or(self.root),
        }
    }

    /// The entry that stands in a list for a hand-off to `target`.
    fn hand_off(&mut self, target: HandOffTarget) -> Entry {
        if let Some(index) = self.hand_offs.iter().position(|&t| t == target) {
            return Entry::HandOff(index);
        }
        self.hand_offs.push(target);
        Entry::HandOff(self.hand_offs.len() - 1)
    }

    /// The number of the pattern `source`.
    fn pattern(&mut self, source: &'a str) -> usize {
        let next = self.patterns.len();
        let id = *self.pattern_ids.entry(source).or_insert(next);
        if id == next {
            self.patterns.push(source);
        }
        id
    }

    /// A new rule that matches as `matching`, with nothing in it.
    fn reserve(&mut self, matching: Matching) -> usize {
        self.rules.push(PendingRule {
            matching,
            name: &[],
            content_name: &[],
            begin: NONE,
            end: NONE,
            until: NONE,
            captures: Vec::new(),
            end_captures: Vec::new(),
            patterns: Vec::new(),
            apply_end_last: false,
            missing: false,
        });
        self.rules.len() - 1
    }

    /// The root rule of the grammar of `scope`, compiled on first use, or
    /// `None` when no grammar the link can reach whole has that scope.
    pub(super) fn root(&mut self, scope: &str) -> Option<usize> {
        if let Some(&id) = self.roots.get(scope) {
            return Some(id);
        }
        let source = self.docs.iter().find(|&&(s, _)| s == scope)?.1;
        if !self.descend() {
            return None;
        }
        let grammar = self.grammar(source);
        let id = self.reserve(Matching::Container);
        self.roots.insert(&*grammar.scope, id);
        let env = [&grammar.repository];
        let (patterns, missing) = self.list(source, &grammar.patterns, &env);
        if let Some(rule) = self.rules.get_mut(id) {
            rule.patterns = patterns;
            rule.missing = missing;
        }
        self.depth -= 1;
        Some(id)
    }

    /// The number of the rule object `rule` of `source`, compiled on first
    /// use, with the repositories of `env`.
    pub(super) fn entry(&mut self, source: Source, rule: RuleId, env: &Repositories<'a>) -> usize {
        if let Some(&id) = self.compiled.get(&(source, rule)) {
            return id;
        }
        let id = self.reserve(Matching::Container);
        self.compiled.insert((source, rule), id);
        self.rule(source, rule, Some(id), env, RulePurpose::Pattern);
        id
    }

    /// What an include of `target` from a rule of `source` stands for, or
    /// `None` when it resolves to nothing.
    fn include(
        &mut self,
        source: Source,
        target: &'a str,
        env: &Repositories<'a>,
    ) -> Option<Entry> {
        if let Some(&(_, language)) = self.handed.iter().find(|&&(s, _)| s == target) {
            return Some(self.hand_off(language));
        }
        match target {
            "$self" => {
                let scope = &*self.grammar(source).scope;
                self.root(scope).map(Entry::Rule)
            }
            "$base" => {
                let scope = &*self.root.scope;
                self.root(scope).map(Entry::Rule)
            }
            _ => {
                if let Some(name) = target.strip_prefix('#') {
                    let rule = env
                        .iter()
                        .rev()
                        .find_map(|repository| lookup(repository, name))?;
                    Some(Entry::Rule(self.entry(source, rule, env)))
                } else if let Some((other, name)) = target.split_once('#') {
                    let other = self
                        .docs
                        .iter()
                        .chain(&self.fragments)
                        .find(|&&(s, _)| s == other)?
                        .1;
                    let grammar = self.grammar(other);
                    let rule = lookup(&grammar.repository, name)?;
                    Some(Entry::Rule(self.entry(other, rule, &[&grammar.repository])))
                } else {
                    self.root(target).map(Entry::Rule)
                }
            }
        }
    }

    /// The entries of a list of rule objects, and whether the list lost any.
    ///
    /// An include that resolves to nothing leaves the list.
    /// A rule other than a match then leaves its own list too, when nothing
    /// is left in it, as vscode-textmate reads it.
    fn list(
        &mut self,
        source: Source,
        rules: &'a [RuleId],
        env: &Repositories<'a>,
    ) -> (Vec<Entry>, bool) {
        let grammar = self.grammar(source);
        let mut out = Vec::new();
        for &rule in rules {
            let Some(raw) = grammar.rules.get(rule) else {
                continue;
            };
            let id = match &raw.include {
                Some(target) => match self.include(source, target, env) {
                    None => continue,
                    Some(entry @ Entry::HandOff(_)) => {
                        out.push(entry);
                        continue;
                    }
                    Some(Entry::Rule(id)) => id,
                },
                None => self.rule(source, rule, None, env, RulePurpose::Pattern),
            };
            if self.rules.get(id).is_some_and(|r| {
                r.matching != Matching::Match && r.missing && r.patterns.is_empty()
            }) {
                continue;
            }
            out.push(Entry::Rule(id));
        }
        let missing = out.len() != rules.len();
        (out, missing)
    }

    /// The groups of `captures`, sorted by number, each with the rule that
    /// lexes its text again when it has patterns.
    fn captures(
        &mut self,
        source: Source,
        captures: Option<&'a [UnlinkedCapture]>,
        env: &Repositories<'a>,
    ) -> Vec<PendingCapture<'a>> {
        let grammar = self.grammar(source);
        let mut out = Vec::new();
        for capture in captures.unwrap_or_default() {
            let Some(raw) = grammar.rules.get(capture.rule) else {
                continue;
            };
            let retokenize = if raw.has_patterns {
                self.rule(source, capture.rule, None, env, RulePurpose::Capture)
            } else {
                NONE
            };
            out.push(PendingCapture {
                index: capture.index.unwrap_or(NONE),
                name: &raw.name,
                content_name: &raw.content_name,
                retokenize,
            });
        }
        out.sort_by_key(|capture| capture.index);
        out
    }

    /// Steps one rule deeper, or records that the link went too deep and
    /// returns `false`.
    fn descend(&mut self) -> bool {
        if self.depth >= MAX_DEPTH {
            self.too_deep = true;
            return false;
        }
        self.depth += 1;
        true
    }

    /// Compiles the rule object `rule` of `source` into the rule `into`, or a
    /// new one, and returns its number.
    /// A capture's rule is compiled as a container of its patterns.
    ///
    /// Past [`MAX_DEPTH`], it compiles nothing and the link fails.
    fn rule(
        &mut self,
        source: Source,
        rule: RuleId,
        into: Option<usize>,
        outer: &Repositories<'a>,
        purpose: RulePurpose,
    ) -> usize {
        if !self.descend() {
            return into.unwrap_or_else(|| self.reserve(Matching::Container));
        }
        let id = self.rule_inside(source, rule, into, outer, purpose);
        self.depth -= 1;
        id
    }

    /// [`Builder::rule`] one level deeper.
    fn rule_inside(
        &mut self,
        source: Source,
        rule: RuleId,
        into: Option<usize>,
        outer: &Repositories<'a>,
        purpose: RulePurpose,
    ) -> usize {
        let grammar = self.grammar(source);
        let Some(raw) = grammar.rules.get(rule) else {
            return into.unwrap_or_else(|| self.reserve(Matching::Container));
        };
        let matching = if purpose == RulePurpose::Capture {
            Matching::Container
        } else if raw.matched.is_some() {
            Matching::Match
        } else if raw.begin.is_some() {
            if raw.until.is_some() { Matching::BeginWhile } else { Matching::BeginEnd }
        } else {
            Matching::Container
        };
        let mut env = outer.to_vec();
        if matching == Matching::Container
            && let Some(repository) = &raw.repository
        {
            env.push(repository);
        }
        let id = into.unwrap_or_else(|| self.reserve(matching));
        if let Some(pending) = self.rules.get_mut(id) {
            pending.matching = matching;
            pending.name = &raw.name;
            pending.content_name = &raw.content_name;
            pending.apply_end_last = raw.apply_end_last;
        }
        let (mut begin, mut end, mut until) = (NONE, NONE, NONE);
        let (mut captures, mut end_captures) = (Vec::new(), Vec::new());
        match matching {
            Matching::Match => {
                begin = self.pattern(raw.matched.as_deref().unwrap_or_default());
                captures = self.captures(source, raw.captures.as_deref(), &env);
            }
            Matching::BeginEnd => {
                begin = self.pattern(raw.begin.as_deref().unwrap_or_default());
                let opening = raw.begin_captures.as_deref().or(raw.captures.as_deref());
                captures = self.captures(source, opening, &env);
                end = raw.end.as_deref().map_or(NONE, |end| self.pattern(end));
                let closing = raw.end_captures.as_deref().or(raw.captures.as_deref());
                end_captures = self.captures(source, closing, &env);
            }
            Matching::BeginWhile => {
                begin = self.pattern(raw.begin.as_deref().unwrap_or_default());
                let opening = raw.begin_captures.as_deref().or(raw.captures.as_deref());
                captures = self.captures(source, opening, &env);
                until = self.pattern(raw.until.as_deref().unwrap_or_default());
                let closing = raw.while_captures.as_deref().or(raw.captures.as_deref());
                end_captures = self.captures(source, closing, &env);
            }
            Matching::Container => {}
        }
        let (patterns, missing) = if matching == Matching::Match {
            (Vec::new(), false)
        } else {
            self.list(source, &raw.patterns, &env)
        };
        if let Some(pending) = self.rules.get_mut(id) {
            pending.begin = begin;
            pending.end = end;
            pending.until = until;
            pending.captures = captures;
            pending.end_captures = end_captures;
            if matching != Matching::Match {
                pending.patterns = patterns;
                pending.missing = missing;
            }
        }
        id
    }
}

/// The rule named `name` in `repository`.
fn lookup(repository: &Repository, name: &str) -> Option<RuleId> {
    let at = repository
        .binary_search_by(|(key, _)| (**key).cmp(name))
        .ok()?;
    repository.get(at).map(|&(_, rule)| rule)
}
