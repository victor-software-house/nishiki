//! Container flattening and capture hand-off reachability for [`Builder`].

use std::collections::HashSet;

use super::{Builder, Entry, LinkError, MAX_FLATTEN_STEPS, PendingRule};
use crate::textmate::grammar::{Matching, NONE};

impl Builder<'_> {
    /// Replaces each container in a list with its own list's rules,
    /// each container once, so only rules that match are left.
    ///
    /// It fails past [`MAX_FLATTEN_STEPS`] entries visited.
    pub(super) fn flatten(&mut self) -> Result<(), LinkError> {
        let mut budget = MAX_FLATTEN_STEPS;
        let mut flat = Vec::with_capacity(self.rules.len());
        for (id, rule) in self.rules.iter().enumerate() {
            let mut out = Vec::new();
            let mut seen = HashSet::from([id]);
            expand(
                &self.rules,
                &rule.patterns,
                &mut out,
                &mut seen,
                &mut budget,
            )?;
            flat.push(out);
        }
        for (rule, patterns) in self.rules.iter_mut().zip(flat) {
            rule.patterns = patterns;
        }
        Ok(())
    }

    /// Whether a rule reachable from `start` through the lists contains a
    /// hand-off.
    fn reaches_hand_off(&self, start: usize) -> bool {
        let mut seen = HashSet::new();
        let mut stack = vec![start];
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            for entry in self.rules.get(id).map_or_default(|r| r.patterns.as_slice()) {
                match *entry {
                    Entry::HandOff(_) => return true,
                    Entry::Rule(rule) => stack.push(rule),
                }
            }
        }
        false
    }

    /// The rules of the capture groups whose text can reach a hand-off,
    /// sorted.
    pub(super) fn handing_captures(&self) -> Vec<usize> {
        let mut handing = Vec::new();
        let mut seen = HashSet::new();
        for pending in &self.rules {
            for capture in pending.captures.iter().chain(&pending.end_captures) {
                if capture.retokenize != NONE && seen.insert(capture.retokenize) {
                    handing.push(capture.retokenize);
                }
            }
        }
        handing.retain(|&rule| self.reaches_hand_off(rule));
        handing.sort_unstable();
        handing
    }
}

/// Appends the rules of `list` to `out`, with each container's own rules in
/// its place, unless `seen` already contains it.
///
/// Each entry visited takes one step from `budget`.
/// It fails when the budget runs out.
///
/// It walks with a stack of its own.
/// Containers can nest as deep as a repository chains entries.
/// [`MAX_DEPTH`](super::MAX_DEPTH) does not bound that.
/// A chain whose entries are compiled from the far end stays shallow while
/// it compiles.
fn expand(
    rules: &[PendingRule<'_>],
    list: &[Entry],
    out: &mut Vec<Entry>,
    seen: &mut HashSet<usize>,
    budget: &mut usize,
) -> Result<(), LinkError> {
    let mut stack: Vec<(&[Entry], usize)> = vec![(list, 0)];
    while let Some(top) = stack.last_mut() {
        let (entries, at) = *top;
        let Some(&entry) = entries.get(at) else {
            stack.pop();
            continue;
        };
        top.1 += 1;
        *budget = budget.checked_sub(1).ok_or(LinkError::TooLarge)?;
        match entry {
            Entry::Rule(id)
                if rules
                    .get(id)
                    .is_some_and(|rule| rule.matching == Matching::Container) =>
            {
                if seen.insert(id)
                    && let Some(rule) = rules.get(id)
                {
                    stack.push((&rule.patterns, 0));
                }
            }
            Entry::Rule(_) | Entry::HandOff(_) => out.push(entry),
        }
    }
    Ok(())
}
