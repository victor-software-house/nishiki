//! On-demand search of an embedding grammar's root patterns for a handed-off
//! language whose grammar includes `$base` (Objective-C and Objective-C++).

use std::cell::{Cell, RefCell};

use nishiki_core::__internal::context::{Halt, RootStart};

use super::super::super::regex::Context;
use super::super::DocStart;
use super::super::scratch::{NO_MATCH, Scratch};
use crate::scanner::Scanner;
use crate::table::{Cells, Grammar};

/// Whether `scope` is a handed-off language whose grammar includes `$base`.
pub(super) fn has_base_slots(scope: &str) -> bool {
    matches!(scope, "source.objc" | "source.objcpp")
}

/// Halts for a handed-off language's `after` list that remember whether
/// [`Halt::first`] matched at the queried position.
pub(super) struct TrackedStarts<'a> {
    pub(super) starts: &'a [usize],
    pub(super) hit: Cell<Option<usize>>,
}

impl Halt for TrackedStarts<'_> {
    fn first(&self, _: &[u8], from: usize, to: usize) -> Option<usize> {
        let at = self.starts.partition_point(|&start| start < from);
        let found = self.starts.get(at).copied().filter(|&start| start <= to);
        if found.is_some() {
            self.hit.set(found);
        }
        found
    }
}

/// On-demand search of the embedding grammar's root list for a `$base` slot.
pub(super) struct RootQuery<'a> {
    pub(super) grammar: &'static Grammar,
    pub(super) cells: &'static Cells,
    pub(super) s: &'a mut Scratch,
    pub(super) line_len: usize,
    pub(super) end: usize,
    pub(super) allow_a: DocStart,
    pub(super) steps: u64,
    pub(super) stopped: bool,
    /// Greatest `from` searched in the current cache epoch.
    /// Every cached result in the current epoch was searched from an origin
    /// `<= last_origin`, so a smaller `from` invalidates the epoch before
    /// reading or writing cache entries.
    pub(super) last_origin: usize,
}

impl RootQuery<'_> {
    /// First match of the embedding grammar's root list at or after `from`.
    fn first_root_start(
        &mut self,
        s: &[u8],
        nl: bool,
        from: usize,
        anchor: Option<usize>,
    ) -> Option<usize> {
        if self.stopped {
            return None;
        }
        let text_end = if nl && s.len() == self.line_len {
            self.end
        } else {
            s.len().min(self.s.text.len())
        };
        if text_end == self.s.text.len() {
            if from < self.last_origin {
                self.s.current.next_epoch();
            }
            self.last_origin = from;
        }
        let allow_a = if from == 0 && nl && s.len() == self.line_len {
            self.allow_a
        } else {
            DocStart::Passed
        };
        let root_list = self.grammar.rules[self.grammar.root].list;
        let anchor_pos = anchor.unwrap_or(usize::MAX);
        self.scan_root_list(root_list, from, text_end, anchor_pos, allow_a)
    }

    /// Scans `list_id` for the earliest match at or after `pos`.
    fn scan_root_list(
        &mut self,
        list_id: usize,
        pos: usize,
        end: usize,
        anchor: usize,
        allow_a: DocStart,
    ) -> Option<usize> {
        let mut best: Option<usize> = None;
        if self.s.no_scanner {
            let list = self.grammar.lists.get(list_id)?;
            for &id in list.rules {
                if self.stopped || best == Some(pos) {
                    break;
                }
                let pat = self.grammar.rules[id].begin;
                if let Some(start) = self.probe_root(pat, pos, end, anchor, allow_a) {
                    best = Some(best.map_or(start, |prev| prev.min(start)));
                }
            }
            return best;
        }
        let scanner = self.cells.scanner(list_id)?;
        for &index in &scanner.residual {
            if self.stopped || best == Some(pos) {
                break;
            }
            let pat = self.grammar.rules[scanner.rules[index]].begin;
            if let Some(start) = self.probe_root(pat, pos, end, anchor, allow_a) {
                best = Some(best.map_or(start, |prev| prev.min(start)));
            }
        }
        if self.stopped || best == Some(pos) {
            return best;
        }
        if let Some(start) = self.winner_root(list_id, scanner, pos, end) {
            best = Some(best.map_or(start, |prev| prev.min(start)));
        }
        best
    }

    /// Next match of table pattern `index` at or after `from`.
    fn probe_root(
        &mut self,
        index: usize,
        from: usize,
        end: usize,
        anchor: usize,
        allow_a: DocStart,
    ) -> Option<usize> {
        let regex = self.cells.regex(index)?;
        let cacheable = end == self.s.text.len() && regex.context_free();
        if cacheable
            && let Some(&(epoch, start)) = self.s.current.found.get(index)
            && epoch == self.s.current.epoch
        {
            if start == NO_MATCH {
                return None;
            }
            if let Ok(start) = usize::try_from(start)
                && start >= from
            {
                return Some(start);
            }
        }
        let text = self.s.text.get(..end)?;
        let context = Context {
            search: (anchor != usize::MAX).then_some(anchor),
            text_start: allow_a == DocStart::Open,
        };
        let found = regex.find(&mut self.s.cur, text, from, context, &mut self.steps);
        if self.steps == 0 && !found {
            self.stopped = true;
        }
        let start = found.then(|| self.s.cur.group(0).map_or(from, |g| g.0));
        if cacheable
            && !self.stopped
            && let Some(entry) = self.s.current.found.get_mut(index)
            && let Some(stored) = match start {
                None => Some(NO_MATCH),
                Some(at) => u32::try_from(at).ok(),
            }
        {
            *entry = (self.s.current.epoch, stored);
        }
        start
    }

    /// Earliest scanner-covered match of `list_id` at or after `from`.
    fn winner_root(
        &mut self,
        list_id: usize,
        scanner: &'static Scanner,
        from: usize,
        end: usize,
    ) -> Option<usize> {
        let cacheable = end == self.s.text.len();
        if cacheable
            && let Some(&(epoch, start, _)) = self.s.current.list_found.get(list_id)
            && epoch == self.s.current.epoch
        {
            if start == NO_MATCH {
                return None;
            }
            if let Ok(start) = usize::try_from(start)
                && start >= from
            {
                return Some(start);
            }
        }
        let found = self.scan_root(list_id, scanner, from, end);
        if cacheable
            && !self.stopped
            && let Some(entry) = self.s.current.list_found.get_mut(list_id)
            && let Some(stored) = match found {
                None => Some((NO_MATCH, 0)),
                Some((start, index)) => u32::try_from(start).ok().zip(u32::try_from(index).ok()),
            }
        {
            *entry = (self.s.current.epoch, stored.0, stored.1);
        }
        found.map(|(start, _)| start)
    }

    /// Runs `scanner` over `from..end` to find the first matching rule.
    fn scan_root(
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
            self.steps = self
                .steps
                .saturating_sub(u64::try_from(read + 1).unwrap_or(u64::MAX));
            if self.steps == 0 {
                self.stopped = true;
                break;
            }
            let Some((start, first, _)) = candidate else {
                break;
            };
            let Some(&byte) = self.s.text.get(start) else {
                break;
            };
            for index in scanner.starting_with(byte, first) {
                let pat = self.grammar.rules[scanner.rules[index]].begin;
                let Some(regex) = self.cells.regex(pat) else {
                    continue;
                };
                let context = Context {
                    search: None,
                    text_start: false,
                };
                let matched =
                    regex.match_at(&mut self.s.cur, text, start, context, &mut self.steps);
                if self.steps == 0 && !matched {
                    self.stopped = true;
                    break;
                }
                if matched {
                    return Some((start, index));
                }
            }
            at = start + 1;
            while self.s.text.get(at).is_some_and(|&b| b & 0xc0 == 0x80) {
                at += 1;
            }
        }
        None
    }
}

/// `before` halts paired with the embedding grammar's root patterns for a
/// handed-off language whose grammar includes `$base`.
pub(super) struct RootStarts<'a> {
    pub(super) before: &'a [usize],
    pub(super) hit_before: Cell<Option<usize>>,
    pub(super) hit_root: Cell<Option<(usize, Option<usize>)>>,
    pub(super) query: RefCell<RootQuery<'a>>,
}

impl Halt for RootStarts<'_> {
    fn first(&self, _: &[u8], from: usize, to: usize) -> Option<usize> {
        let at = self.before.partition_point(|&start| start < from);
        let found = self.before.get(at).copied().filter(|&start| start <= to);
        if found.is_some() {
            self.hit_before.set(found);
        }
        found
    }

    fn root(&self) -> Option<&dyn RootStart> {
        Some(self)
    }
}

impl RootStart for RootStarts<'_> {
    fn first(&self, s: &[u8], nl: bool, from: usize, anchor: Option<usize>) -> Option<usize> {
        let found = self
            .query
            .borrow_mut()
            .first_root_start(s, nl, from, anchor);
        self.hit_root.set(found.map(|at| (at, anchor)));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::compile;
    use crate::compile::link::link;

    #[test]
    fn range_queries_record_before_and_after_hits() {
        let starts = [5, 12];
        let tracked = TrackedStarts {
            starts: &starts,
            hit: Cell::new(None),
        };
        assert_eq!(tracked.first(b"0123456789abcdef", 0, 10), Some(5));
        assert_eq!(tracked.hit.get(), Some(5));
    }

    #[test]
    fn root_query_invalidates_cache_when_from_moves_backward() {
        let json = r#"{
            "scopeName": "text.host",
            "patterns": [
                { "name": "markup.tag.host", "match": "TAG" }
            ]
        }"#;
        let unlinked = Box::leak(Box::new(compile(json).unwrap()));
        let grammar = link(unlinked, &[], None, &[]).unwrap();
        let mut scratch = Scratch::default();
        let line = "xxTAGyyyyyyyyyy";
        let cells = scratch.open_line(grammar, line.as_bytes());
        let mut query = RootQuery {
            grammar,
            cells,
            s: &mut scratch,
            line_len: line.len(),
            end: line.len() + 1,
            allow_a: DocStart::Open,
            steps: 10_000,
            stopped: false,
            last_origin: 0,
        };
        assert_eq!(
            query.first_root_start(line.as_bytes(), true, 10, None),
            None
        );
        assert_eq!(
            query.first_root_start(line.as_bytes(), true, 0, None),
            Some(2)
        );
    }
}
