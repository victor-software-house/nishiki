//! Per-rule trace for transitive `External::Embeds` includes and `$base` slots.

use std::collections::HashSet;

use nishiki_textmate::__internal::compile::{RuleId, UnlinkedRule};

use super::{RegisterOpts, Walk, text::worded};
use crate::unstable::codegen::{error::GenerateError, split::Variant, tables::SplitIds};

/// Per-rule trace collected while flattening one rule's pattern list.
#[derive(Debug, Default)]
pub(super) struct RuleTrace {
    /// First `External::Embeds` scope seen and count of emitted patterns before
    /// it.
    pub(super) embed: Option<(String, usize)>,
    /// Total leaf patterns emitted into this rule so far.
    pub(super) emitted: usize,
    /// Nesting depth of active `$base` expansions.
    pub(super) base_depth: usize,
    /// Whether any `$base` include appeared in this rule.
    pub(super) saw_base: bool,
    /// Flattened pattern list with each top-level `$base` replaced by
    /// `usize::MAX`.
    pub(super) base_patterns: Vec<usize>,
}

impl Walk<'_> {
    /// Records one emitted leaf pattern index in the active [`RuleTrace`].
    pub(super) fn trace_pattern(&mut self, index: usize) {
        if let Some(trace) = self.trace.as_mut() {
            trace.emitted += 1;
            if self.language.base_slots && trace.base_depth == 0 {
                trace.base_patterns.push(index);
            }
        }
    }

    /// Records an [`crate::unstable::codegen::tables::External::Embeds`]
    /// include in the active [`RuleTrace`].
    pub(super) fn trace_embed(&mut self, scope: &str) {
        if let Some(trace) = self.trace.as_mut()
            && trace.embed.is_none()
        {
            trace.embed = Some((scope.to_owned(), trace.emitted));
        }
    }

    /// Runs `body` under a fresh [`RuleTrace`], restoring any enclosing trace
    /// before returning.
    pub(super) fn with_trace<T>(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<T, GenerateError>,
    ) -> Result<(T, RuleTrace), GenerateError> {
        let saved = self.trace.replace(RuleTrace::default());
        let result = body(self);
        let finished = self.trace.take().unwrap_or_default();
        self.trace = saved;
        Ok((result?, finished))
    }

    /// Writes transitive embed and `$base`-slot metadata from `trace` onto
    /// rule `rule_idx`.
    /// Leaves direct [`crate::unstable::codegen::tables::Rule::embed`]
    /// unchanged and skips `Root`.
    pub(super) fn apply_trace(&mut self, rule_idx: usize, trace: RuleTrace) {
        let Some(rule) = self.tables.rules.get_mut(rule_idx) else {
            return;
        };
        if let Some((scope, first_pos)) = trace.embed
            && rule.id != "Root"
        {
            let matches_direct =
                rule.embed.is_none() || rule.embed.as_deref() == Some(scope.as_str());
            rule.transitive_embed = Some(scope);
            if matches_direct {
                rule.embeds_after_own = trace.emitted > first_pos;
            }
        }
        rule.base_patterns = (self.language.base_slots && trace.saw_base && rule.end.is_some())
            .then_some(trace.base_patterns);
    }

    /// Assigns `patterns` to rule `index`, or replaces them with an embedded
    /// body rule when an [`crate::unstable::codegen::tables::External::Embeds`]
    /// rule repeats a begin capture.
    #[expect(
        clippy::too_many_arguments,
        reason = "internal helper of register_with"
    )]
    pub(super) fn finish_begin_patterns(
        &mut self,
        index: usize,
        id: &str,
        object: &UnlinkedRule,
        embed_scope: Option<&str>,
        end_backref: Option<&str>,
        patterns: Vec<usize>,
        trace: RuleTrace,
    ) -> Result<(), GenerateError> {
        if let Some(end_regex) = end_backref {
            if !patterns.is_empty() {
                return Err(GenerateError::EmbedsBesidePatterns { id: id.to_owned() });
            }
            let body = self.made_begin(
                &format!("{id}Body"),
                "\\G",
                &format!("(?={end_regex})"),
                embed_scope,
            )?;
            if let Some(rule) = self.tables.rules.get_mut(index) {
                rule.patterns = vec![body];
            }
            self.opened.retain(|opened| opened.rule != index);
            return Ok(());
        }
        if let Some(rule) = self.tables.rules.get_mut(index) {
            if let Some(scope) = embed_scope {
                let siblings: Vec<String> = object
                    .patterns
                    .iter()
                    .filter_map(|&pattern| self.grammar.rules.get(pattern)?.include.as_deref())
                    .filter(|&inc| inc != scope)
                    .map(str::to_owned)
                    .collect();
                rule.embed = Some(scope.to_owned());
                rule.sibling_includes = siblings;
            }
            rule.patterns = patterns;
        }
        self.apply_trace(index, trace);
        Ok(())
    }

    /// Replaces `usize::MAX` `$base` slot sentinels in every rule's
    /// `base_patterns` with `base_idx`.
    pub(super) fn patch_base_slots(&mut self, base_idx: usize) {
        for rule in &mut self.tables.rules {
            if let Some(slots) = rule.base_patterns.as_mut() {
                for slot in slots {
                    if *slot == usize::MAX {
                        *slot = base_idx;
                    }
                }
            }
        }
    }

    /// Rewrites capture group indices on `pat` using `remap` (`(old, new)`
    /// pairs), dropping entries for groups absent from a split variant.
    pub(super) fn remap_variant_captures(&mut self, pat: usize, remap: Option<&[(u8, u8)]>) {
        let Some(remap) = remap else {
            return;
        };
        let lookup = |old: u8| {
            remap
                .iter()
                .find_map(|&(from, to)| (from == old).then_some(to))
        };
        let Some(pattern) = self.tables.patterns.get_mut(pat) else {
            return;
        };
        pattern.captures.retain_mut(|(group, _)| {
            let Some(new_group) = lookup(*group) else {
                return false;
            };
            *group = new_group;
            true
        });
        pattern.nested.retain_mut(|(group, _)| {
            let Some(new_group) = lookup(*group) else {
                return false;
            };
            *group = new_group;
            true
        });
        pattern.hand_nested.retain_mut(|entry| {
            let Some(new_group) = lookup(entry.group) else {
                return false;
            };
            entry.group = new_group;
            true
        });
    }

    /// Registers split `variants` of an inline list entry, returning the added
    /// pattern indices and the next list index.
    pub(super) fn list_variants(
        &mut self,
        rule: RuleId,
        context: &str,
        mut index: usize,
        variants: Vec<Variant>,
    ) -> Result<(Vec<usize>, usize), GenerateError> {
        let mut out = Vec::with_capacity(variants.len());
        match self.language.split_ids {
            SplitIds::Positions => {
                for variant in variants {
                    let id = self.inline_id(context, index);
                    self.register_split_variant(rule, &id, &id, variant, &mut out)?;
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
                    self.register_split_variant(rule, &named, &id, variant, &mut out)?;
                }
                index += 1;
            }
        }
        Ok((out, index))
    }

    fn register_split_variant(
        &mut self,
        rule: RuleId,
        pat_id: &str,
        inner_base: &str,
        variant: Variant,
        out: &mut Vec<usize>,
    ) -> Result<(), GenerateError> {
        let sub = variant
            .scope_sub
            .as_ref()
            .map(|(group, text)| (*group, text.as_str()));
        let shared_end = variant.shared_end_id.as_deref();
        let inner_ctx = shared_end.map(|_| inner_base);
        if let Some(pat) = self.within(rule, pat_id, |walk| {
            walk.register_with(
                rule,
                pat_id,
                RegisterOpts {
                    variant: Some(variant.regex),
                    shared_end_id: shared_end,
                    inner_context: inner_ctx,
                    scope_sub: sub,
                    ..RegisterOpts::default()
                },
            )
        })? {
            self.remap_variant_captures(pat, variant.capture_remap.as_deref());
            self.trace_pattern(pat);
            out.push(pat);
        }
        Ok(())
    }
}
