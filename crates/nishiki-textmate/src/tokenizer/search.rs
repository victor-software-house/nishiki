//! Pattern searches, rule-list scanning, injections, and dynamic end patterns.

use std::mem;

use nishiki_core::Limit;

use super::super::regex::{self, Context, PATTERN_TOO_LARGE, Programs, Regex};
use super::super::scanner::Scanner;
use super::captures::fill_backrefs;
use super::frames::{FIRST, MAX_END};
use super::scratch::{CompiledSlot, NO_MATCH};
use super::{DocStart, GroupSpans, Tokenizer};

/// The match that starts first so far.
#[derive(Clone, Copy)]
pub(super) struct Best {
    pub(super) start: usize,
    /// The rule it opens, or `None` for the `end` pattern.
    pub(super) rule: Option<usize>,
    /// Its place in the order the rules are tried: the `end` pattern first,
    /// then the list, or last with `applyEndPatternLast`.
    pub(super) tier: u8,
    pub(super) order: usize,
    pub(super) pat: SearchPattern,
    /// Whether its groups are in the `best` scratch.
    pub(super) groups_kept: bool,
}

/// What a search runs.
#[derive(Clone, Copy)]
pub(super) enum SearchPattern {
    /// A pattern of the grammar.
    Table(usize),
    /// A pattern built from a match, in
    /// [`Scratch::dynamic`](super::Scratch::dynamic).
    Built(usize),
}

/// The span of each group of a search, in `into`.
pub(super) fn read_caps(scratch: &regex::Scratch, into: &mut Vec<Option<(usize, usize)>>) {
    into.clear();
    into.extend((0..scratch.group_count()).map(|index| scratch.group(index)));
}

impl Tokenizer<'_> {
    /// Where `pat` next matches at or after `from`, and whether the search
    /// ran now, leaving its groups in `cur`.
    ///
    /// A pattern that reads nothing but the text gives the same match from
    /// every position up to its start. When it found none, it finds none from
    /// any later position either. The answer is therefore kept for the rest
    /// of the line.
    pub(super) fn probe(
        &mut self,
        pat: SearchPattern,
        from: usize,
        end: usize,
        anchor: usize,
        allow_a: DocStart,
    ) -> (Option<usize>, bool) {
        let slot = match pat {
            SearchPattern::Table(index)
                if end == self.s.text.len()
                    && self.cells.regex(index).is_some_and(Regex::context_free) =>
            {
                Some(index)
            }
            SearchPattern::Table(_) | SearchPattern::Built(_) => None,
        };
        if let Some(index) = slot
            && let Some(&(epoch, start)) = self.s.current.found.get(index)
            && epoch == self.s.current.epoch
        {
            if start == NO_MATCH {
                return (None, false);
            }
            if let Ok(start) = usize::try_from(start)
                && start >= from
            {
                return (Some(start), false);
            }
        }
        let found = self.search(pat, from, end, anchor, allow_a);
        let start = found.then(|| self.s.cur.group(0).map_or(from, |g| g.0));
        if let Some(index) = slot
            && !self.stopped
            && let Some(entry) = self.s.current.found.get_mut(index)
        {
            let stored = match start {
                None => Some(NO_MATCH),
                Some(at) => u32::try_from(at).ok(),
            };
            if let Some(stored) = stored {
                *entry = (self.s.current.epoch, stored);
            }
        }
        (start, true)
    }

    /// Keeps `start` as the best match if it starts before the best so far
    /// (the earlier rule wins a tie).
    pub(super) fn consider(
        &mut self,
        (start, fresh): (Option<usize>, bool),
        rule: Option<usize>,
        (pat, tier, order): (SearchPattern, u8, usize),
        best: &mut Option<Best>,
    ) {
        let Some(start) = start else { return };
        if best.is_none_or(|b| (start, tier, order) < (b.start, b.tier, b.order)) {
            if fresh {
                read_caps(&self.s.cur, &mut self.s.best);
            }
            *best = Some(Best {
                start,
                rule,
                tier,
                order,
                pat,
                groups_kept: fresh,
            });
        }
    }

    /// The number of an `end` or `while` pattern built from a match, or 0
    /// when the grammar's own serves.
    ///
    /// Out of line, it cost a call once a step.
    #[expect(
        clippy::inline_always,
        reason = "`line_until`, a second caller, kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    pub(super) fn built_end(&mut self, pattern: usize, caps: &GroupSpans) -> u32 {
        let Some(slot) = self.grammar.patterns.get(pattern) else {
            return 0;
        };
        if !slot.backrefs {
            return 0;
        }
        let mut filled = mem::take(&mut self.s.filled);
        fill_backrefs(slot.source, &self.s.text, caps, &mut filled);
        let interned = self.arena.intern(&filled);
        self.s.filled = filled;
        match interned {
            None => {
                self.report.record(Limit::Nodes);
                0
            }
            Some(id) if id <= FIRST || id > MAX_END => {
                self.report.record(Limit::EndPatterns);
                0
            }
            Some(id) => {
                if !self.s.end_pattern_ids.contains_key(&id) {
                    if self
                        .limits
                        .max_end_patterns
                        .is_some_and(|max| self.s.end_pattern_ids.len() >= max)
                    {
                        self.report.record(Limit::EndPatterns);
                        return 0;
                    }
                    self.s.end_pattern_ids.insert(id, ());
                }
                id
            }
        }
    }

    /// Cold path for a static pattern absent from `Cells`: checks whether it
    /// failed due to `MAX_INSTRUCTIONS`, and recompiles when the caller raised
    /// or disabled `max_regex_instructions`.
    #[cold]
    #[inline(never)]
    fn ensure_over_limit(&mut self, index: usize) -> (usize, u8) {
        let key = (index, u8::from(self.cells.programs == Programs::Full));
        if self.s.current.over_limit.contains_key(&key) {
            return key;
        }
        let slot = match self.grammar.patterns.get(index) {
            Some(pattern) => {
                match Regex::for_grammar_with_limit(
                    pattern.source,
                    self.cells.programs,
                    self.limits.max_regex_instructions,
                ) {
                    Ok(regex) => CompiledSlot::Compiled(regex),
                    Err(error) if error.0 == PATTERN_TOO_LARGE => CompiledSlot::TooLarge,
                    Err(_) => CompiledSlot::Other,
                }
            }
            None => CompiledSlot::Other,
        };
        self.s.current.over_limit.insert(key, slot);
        key
    }

    /// The search of `pat` from `from` in the text up to `end`.
    pub(super) fn search(
        &mut self,
        pat: SearchPattern,
        from: usize,
        end: usize,
        anchor: usize,
        allow_a: DocStart,
    ) -> bool {
        let context = Context {
            search: (anchor != usize::MAX).then_some(anchor),
            text_start: allow_a == DocStart::Open,
        };
        let found = match pat {
            SearchPattern::Table(index) => {
                if let Some(regex) = self.cells.regex(index) {
                    if self
                        .limits
                        .max_regex_instructions
                        .is_some_and(|max| regex.instruction_count() > max)
                    {
                        self.report.record(Limit::RegexInstructions);
                        return false;
                    }
                    let Some(text) = self.s.text.get(..end) else {
                        return false;
                    };
                    regex.find(&mut self.s.cur, text, from, context, &mut self.steps)
                } else {
                    let key = self.ensure_over_limit(index);
                    let Some(text) = self.s.text.get(..end) else {
                        return false;
                    };
                    match self.s.current.over_limit.get(&key) {
                        Some(CompiledSlot::Compiled(regex)) => {
                            regex.find(&mut self.s.cur, text, from, context, &mut self.steps)
                        }
                        Some(CompiledSlot::TooLarge) => {
                            self.report.record(Limit::RegexInstructions);
                            return false;
                        }
                        Some(CompiledSlot::Other) | None => return false,
                    }
                }
            }
            SearchPattern::Built(index) => {
                let Some(text) = self.s.text.get(..end) else {
                    return false;
                };
                match self.s.dynamic.get(index) {
                    Some(CompiledSlot::Compiled(regex)) => {
                        regex.find(&mut self.s.cur, text, from, context, &mut self.steps)
                    }
                    Some(CompiledSlot::TooLarge) => {
                        self.report.record(Limit::RegexInstructions);
                        return false;
                    }
                    Some(CompiledSlot::Other) | None => return false,
                }
            }
        };
        if self.s.cur.call_limit_hit() {
            self.report.record(Limit::RegexCalls);
        }
        if self.steps == 0 && !found {
            self.stopped = true;
            self.report.record(Limit::Work);
        }
        found
    }

    /// The pattern of an `end` or `while`: the table's, or the built one.
    ///
    /// Never inlined: measured at one codegen unit, inlining its map lookup
    /// into `tokenize_string` cost that loop registers on every step.
    #[inline(never)]
    pub(super) fn end_pat(&mut self, pattern: usize, end: u32) -> SearchPattern {
        if end == 0 {
            return SearchPattern::Table(pattern);
        }
        if let Some(&index) = self.s.dynamic_ids.get(&end) {
            return SearchPattern::Built(index);
        }
        SearchPattern::Built(self.build_end(end))
    }

    /// Compiles the `end` or `while` pattern built from a match, keeps it,
    /// and gives its index. Out of line, because a line compiles one rarely
    /// and looks one up often. The compile's registers would otherwise widen
    /// every lookup's call.
    #[cold]
    #[inline(never)]
    fn build_end(&mut self, end: u32) -> usize {
        let slot = match Regex::for_grammar_with_limit(
            self.arena.string(end),
            Programs::Full,
            self.limits.max_regex_instructions,
        ) {
            Ok(regex) => CompiledSlot::Compiled(regex),
            Err(error) if error.0 == PATTERN_TOO_LARGE => CompiledSlot::TooLarge,
            Err(_) => CompiledSlot::Other,
        };
        self.s.dynamic.push(slot);
        let index = self.s.dynamic.len() - 1;
        self.s.dynamic_ids.insert(end, index);
        index
    }

    /// Offers the rules of the injections that apply to the scopes of `stack`
    /// to `best`. One that starts earlier than the rules of the open rule
    /// wins. So does one with `L:` that starts where they do. The others lose
    /// a tie.
    ///
    /// Out of line, it cost a call once a step.
    #[expect(
        clippy::inline_always,
        reason = "`line_until`, a second caller, kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    pub(super) fn scan_injections(
        &mut self,
        stack: u32,
        cursor: (usize, usize, usize, DocStart),
        best: &mut Option<Best>,
    ) {
        let mut hits = mem::take(&mut self.s.hits);
        hits.clear();
        if let Some(known) = self.s.current.injected_at.get(&stack) {
            hits.extend_from_slice(known);
        } else {
            let mut names: Vec<&str> = self.arena.scopes(stack).collect();
            names.reverse();
            hits.extend(
                self.s
                    .current
                    .injected
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| entry.expr.matches(&names))
                    .map(|(index, _)| index),
            );
            self.s.current.injected_at.insert(stack, hits.clone());
        }
        for &index in &hits {
            if self.stopped {
                break;
            }
            let entry = &self.s.current.injected[index];
            let (list, tier) = (entry.list, if entry.priority < 0 { 0 } else { 2 });
            self.scan_list(list, cursor, (tier, (index + 1) << 24), best);
        }
        self.s.hits = hits;
    }

    /// Offers every rule of a list to `best`, through the list's scanner
    /// unless the scanners are off.
    pub(super) fn scan_list(
        &mut self,
        list_id: usize,
        (pos, end, anchor, allow_a): (usize, usize, usize, DocStart),
        (tier, base): (u8, usize),
        best: &mut Option<Best>,
    ) {
        let decided = |best: &Option<Best>, order: usize| {
            best.is_some_and(|b| b.start == pos && (b.tier, b.order) < (tier, base + order))
        };
        if self.s.no_scanner {
            let Some(list) = self.grammar.lists.get(list_id) else {
                return;
            };
            for (index, &id) in list.rules.iter().enumerate() {
                if self.stopped || decided(best, index + 1) {
                    return;
                }
                let pat = SearchPattern::Table(self.grammar.rules[id].begin);
                let probed = self.probe(pat, pos, end, anchor, allow_a);
                self.consider(probed, Some(id), (pat, tier, base + index + 1), best);
            }
            return;
        }
        let Some(scanner) = self.cells.scanner(list_id) else {
            return;
        };
        for &index in &scanner.residual {
            if self.stopped || decided(best, index + 1) {
                break;
            }
            let id = scanner.rules[index];
            let pat = SearchPattern::Table(self.grammar.rules[id].begin);
            let probed = self.probe(pat, pos, end, anchor, allow_a);
            self.consider(probed, Some(id), (pat, tier, base + index + 1), best);
        }
        if self.stopped || decided(best, 1) {
            return;
        }
        let (found, fresh) = self.winner(list_id, scanner, pos, end);
        if let Some((start, index)) = found {
            let id = scanner.rules[index];
            let pat = SearchPattern::Table(self.grammar.rules[id].begin);
            self.consider(
                (Some(start), fresh),
                Some(id),
                (pat, tier, base + index + 1),
                best,
            );
        }
    }

    /// The first rule of a list the scanner covers that matches at or after
    /// `from`.
    ///
    /// It gives where the rule starts and its place in the list, and whether
    /// the search ran now, leaving its groups in `cur`. Kept for the rest
    /// of the line like a pattern's match.
    fn winner(
        &mut self,
        list_id: usize,
        scanner: &'static Scanner,
        from: usize,
        end: usize,
    ) -> (Option<(usize, usize)>, bool) {
        let cacheable = end == self.s.text.len();
        if cacheable
            && let Some(&(epoch, start, index)) = self.s.current.list_found.get(list_id)
            && epoch == self.s.current.epoch
        {
            if start == NO_MATCH {
                return (None, false);
            }
            if let (Ok(start), Ok(index)) = (usize::try_from(start), usize::try_from(index))
                && start >= from
            {
                return (Some((start, index)), false);
            }
        }
        let found = self.scan(list_id, scanner, from, end);
        if cacheable
            && !self.stopped
            && let Some(entry) = self.s.current.list_found.get_mut(list_id)
        {
            let stored = match found {
                None => Some((NO_MATCH, 0)),
                Some((start, index)) => u32::try_from(start).ok().zip(u32::try_from(index).ok()),
            };
            if let Some((start, index)) = stored {
                *entry = (self.s.current.epoch, start, index);
            }
        }
        (found, true)
    }

    /// Runs the automaton from `from`, and the exact machine at each place it
    /// finds, until a pattern really matches.
    ///
    /// The automaton reads every byte it passes, and the work limit counts
    /// them. A line of candidates that each read to its end would otherwise
    /// cost the square of its length.
    ///
    /// The list's automaton cache stays in its slot, borrowed for each search.
    /// Moving it out and back would copy the whole cache on every call.
    fn scan(
        &mut self,
        list_id: usize,
        scanner: &'static Scanner,
        from: usize,
        end: usize,
    ) -> Option<(usize, usize)> {
        let slot = self.s.current.meta_caches.get_mut(list_id)?;
        if slot.is_none() {
            *slot = Some(scanner.take_cache()?);
        }
        let mut at = from;
        let mut found = None;
        while at < end && !self.stopped {
            let (Some(text), Some(Some(cache))) = (
                self.s.text.get(..end),
                self.s.current.meta_caches.get_mut(list_id),
            ) else {
                break;
            };
            let candidate = scanner.candidate(cache, text, at);
            let read = candidate
                .map_or(end, |(_, _, stop)| stop)
                .saturating_sub(at);
            self.charge(u64::try_from(read + 1).unwrap_or(u64::MAX));
            let Some((start, first, _)) = candidate else {
                break;
            };
            if self.stopped {
                break;
            }
            let Some(&byte) = self.s.text.get(start) else {
                break;
            };
            for index in scanner.starting_with(byte, first) {
                let pat = SearchPattern::Table(self.grammar.rules[scanner.rules[index]].begin);
                if self.match_at(pat, start, end) {
                    found = Some((start, index));
                    break;
                }
                if self.stopped {
                    break;
                }
            }
            if found.is_some() {
                break;
            }
            at = start + 1;
            while self.s.text.get(at).is_some_and(|&b| b & 0xc0 == 0x80) {
                at += 1;
            }
        }
        found
    }

    /// Spends `amount` steps of the line's work, and ends the line when none
    /// are left.
    pub(super) fn charge(&mut self, amount: u64) {
        self.steps = self.steps.saturating_sub(amount);
        if self.steps == 0 && !self.stopped {
            self.stopped = true;
            self.report.record(Limit::Work);
        }
    }

    /// Whether `pat`, a pattern of the grammar that reads only the text,
    /// matches exactly at `at`, leaving its groups in `cur`.
    fn match_at(&mut self, pat: SearchPattern, at: usize, end: usize) -> bool {
        let context = Context {
            search: None,
            text_start: false,
        };
        let found = match pat {
            SearchPattern::Table(index) => {
                if let Some(regex) = self.cells.regex(index) {
                    if self
                        .limits
                        .max_regex_instructions
                        .is_some_and(|max| regex.instruction_count() > max)
                    {
                        self.report.record(Limit::RegexInstructions);
                        return false;
                    }
                    let Some(text) = self.s.text.get(..end) else {
                        return false;
                    };
                    regex.match_at(&mut self.s.cur, text, at, context, &mut self.steps)
                } else {
                    let key = self.ensure_over_limit(index);
                    let Some(text) = self.s.text.get(..end) else {
                        return false;
                    };
                    match self.s.current.over_limit.get(&key) {
                        Some(CompiledSlot::Compiled(regex)) => {
                            regex.match_at(&mut self.s.cur, text, at, context, &mut self.steps)
                        }
                        Some(CompiledSlot::TooLarge) => {
                            self.report.record(Limit::RegexInstructions);
                            return false;
                        }
                        Some(CompiledSlot::Other) | None => return false,
                    }
                }
            }
            SearchPattern::Built(index) => {
                let Some(text) = self.s.text.get(..end) else {
                    return false;
                };
                match self.s.dynamic.get(index) {
                    Some(CompiledSlot::Compiled(regex)) => {
                        regex.match_at(&mut self.s.cur, text, at, context, &mut self.steps)
                    }
                    Some(CompiledSlot::TooLarge) => {
                        self.report.record(Limit::RegexInstructions);
                        return false;
                    }
                    Some(CompiledSlot::Other) | None => return false,
                }
            }
        };
        if self.s.cur.call_limit_hit() {
            self.report.record(Limit::RegexCalls);
        }
        if self.steps == 0 && !found {
            self.stopped = true;
            self.report.record(Limit::Work);
        }
        found
    }
}
