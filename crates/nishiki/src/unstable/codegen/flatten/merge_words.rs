//! Merging leading pure-word match patterns of `Root` into one combined
//! match pattern, as in Assembly.

use std::{mem, ptr};

use super::{Walk, text::words};
use crate::unstable::codegen::{
    error::GenerateError,
    tables::{Act, MergedWords, Pattern},
};

impl Walk<'_> {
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
    pub(super) fn merge_words(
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
        (!lead.is_empty())
            .then_some(())
            .ok_or_else(|| not_words(merged.id))?;
        let mut bodies = Vec::with_capacity(lead.len());
        for &index in &lead {
            let Some(pattern) = self.tables.patterns.get(index) else {
                return Err(not_words(merged.id));
            };
            match words(pattern) {
                Some(body) if !self.named_captures.contains(&index) => bodies.push(body),
                _ => return Err(not_words(&pattern.id)),
            }
        }
        let regex = format!(r"(?i)\b(?:{})\b", bodies.join("|"));
        if let Some(&next) = root.get(lead.len())
            && let Some(pattern) = self.tables.patterns.get(next)
            && words(pattern).is_some()
        {
            return Err(GenerateError::WordsFollow {
                id: pattern.id.clone(),
            });
        }
        (!self.patterns.contains_key(merged.id))
            .then_some(())
            .ok_or_else(|| GenerateError::IdTaken {
                id: merged.id.to_owned(),
            })?;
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
            nested: Vec::new(),
            hand_nested: Vec::new(),
            from_included: None,
            split_word: None,
            split_source: None,
            begin_rule: None,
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
            places
                .get(index)
                .copied()
                .flatten()
                .ok_or_else(|| GenerateError::MergedElsewhere {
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
}
