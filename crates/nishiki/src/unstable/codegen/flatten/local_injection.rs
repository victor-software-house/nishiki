//! Post-pass for a grammar's own injection copied onto every rule reachable
//! from its target scope, with unreachable rules and unused patterns pruned.

use std::collections::{HashMap, HashSet};

use nishiki_textmate::__internal::compile::{RuleId, UnlinkedGrammar};

use crate::unstable::codegen::{
    error::GenerateError,
    tables::{Act, AddedRule, LocalInjection, Pattern, Rule, Tables},
};

/// Copies every rule reachable from the rule carrying `injection.target_scope`
/// with `repeat` prepended and `injection.suffix` appended, then prunes
/// unreachable rules and unused patterns.
pub(super) fn apply(
    tables: &mut Tables,
    rule_origins: &[Option<(&UnlinkedGrammar, RuleId)>],
    pattern_captures: &mut HashMap<usize, Vec<usize>>,
    added_rules: &[AddedRule],
    repeat: &[usize],
    injection: LocalInjection,
) -> Result<(), GenerateError> {
    let failed = || GenerateError::LocalInjection {
        selector: injection.selector.to_owned(),
    };
    let for_rule = find_target_rule(rule_origins, injection.target_scope).ok_or_else(failed)?;
    let reach = reachable_rules(tables, for_rule);
    let reach_set: HashSet<usize> = reach.iter().copied().collect();
    let rule_by_id: HashMap<String, usize> = tables
        .rules
        .iter()
        .enumerate()
        .map(|(index, rule)| (rule.id.clone(), index))
        .collect();
    let in_for_begin = copy_begins(
        tables,
        &rule_by_id,
        &reach_set,
        for_rule,
        injection.suffix,
        pattern_captures,
    );
    let deleted = copy_rules(
        tables,
        &reach,
        for_rule,
        repeat,
        &in_for_begin,
        injection,
        pattern_captures,
    )?;
    prune(tables, &deleted, pattern_captures, added_rules);
    Ok(())
}

/// The unique rule index whose grammar origin has exact scope `[target_scope]`.
fn find_target_rule(
    rule_origins: &[Option<(&UnlinkedGrammar, RuleId)>],
    target_scope: &str,
) -> Option<usize> {
    let mut found = None;
    for (index, origin) in rule_origins.iter().enumerate() {
        let Some((grammar, rule)) = *origin else {
            continue;
        };
        if let Some(origin_rule) = grammar.rules.get(rule)
            && origin_rule.name.len() == 1
            && origin_rule.name.first().map(AsRef::as_ref) == Some(target_scope)
        {
            if found.is_some() {
                return None;
            }
            found = Some(index);
        }
    }
    found
}

/// Maps every rule id in `tables` to its rule index.
fn rule_index_by_id(tables: &Tables) -> HashMap<&str, usize> {
    tables
        .rules
        .iter()
        .enumerate()
        .map(|(index, rule)| (rule.id.as_str(), index))
        .collect()
}

/// Returns the target rule index when `pat_idx` is an `Act::Begin` pattern.
fn begin_target(
    tables: &Tables,
    pat_idx: usize,
    rule_by_id: &HashMap<&str, usize>,
) -> Option<usize> {
    let pattern = tables.patterns.get(pat_idx)?;
    (pattern.act == Act::Begin)
        .then(|| rule_by_id.get(pattern.id.as_str()).copied())
        .flatten()
}

/// Rules reachable from `start` via `Act::Begin` edges, in stack order.
fn reachable_rules(tables: &Tables, start: usize) -> Vec<usize> {
    let rule_by_id = rule_index_by_id(tables);
    let mut reach = Vec::new();
    let mut seen = HashSet::new();
    let mut stack = vec![start];
    while let Some(rule_idx) = stack.pop() {
        if !seen.insert(rule_idx) {
            continue;
        }
        reach.push(rule_idx);
        if let Some(rule) = tables.rules.get(rule_idx) {
            for &pat_idx in &rule.patterns {
                if let Some(target) = begin_target(tables, pat_idx, &rule_by_id) {
                    stack.push(target);
                }
            }
        }
    }
    reach
}

/// Rules live from `starts`, following both `Act::Begin` edges and capture-list
/// rules owned by live patterns.
fn live_rules(
    tables: &Tables,
    starts: &[usize],
    deleted: &HashSet<usize>,
    pattern_captures: &HashMap<usize, Vec<usize>>,
) -> HashSet<usize> {
    let rule_by_id = rule_index_by_id(tables);
    let mut seen = HashSet::new();
    let mut stack = starts.to_vec();
    while let Some(rule_idx) = stack.pop() {
        if !seen.insert(rule_idx) {
            continue;
        }
        let Some(rule) = tables.rules.get(rule_idx) else {
            continue;
        };
        if let Some(end_idx) = rule.end
            && !deleted.contains(&end_idx)
            && let Some(caps) = pattern_captures.get(&end_idx)
        {
            stack.extend(caps.iter().copied());
        }
        for &pat_idx in &rule.patterns {
            if deleted.contains(&pat_idx) {
                continue;
            }
            if let Some(target) = begin_target(tables, pat_idx, &rule_by_id) {
                stack.push(target);
            }
            if let Some(caps) = pattern_captures.get(&pat_idx) {
                stack.extend(caps.iter().copied());
            }
        }
    }
    seen
}

/// Appends `<id><suffix>` copies for every begin targeting a rule in
/// `reach_set` other than `for_rule`, returning `original_pattern_idx ->
/// copied_pattern_idx`.
fn copy_begins(
    tables: &mut Tables,
    rule_by_id: &HashMap<String, usize>,
    reach_set: &HashSet<usize>,
    for_rule: usize,
    suffix: &str,
    pattern_captures: &mut HashMap<usize, Vec<usize>>,
) -> HashMap<usize, usize> {
    let mut copied = HashMap::new();
    let original_len = tables.patterns.len();
    for pat_idx in 0..original_len {
        let Some(pat) = tables.patterns.get(pat_idx) else {
            continue;
        };
        if pat.act != Act::Begin {
            continue;
        }
        let Some(&target) = rule_by_id.get(pat.id.as_str()) else {
            continue;
        };
        if target != for_rule && reach_set.contains(&target) {
            let Pattern {
                id,
                regex,
                act: _,
                name,
                captures,
                nested,
                hand_nested,
                from_included,
                split_word,
                split_source,
                begin_rule,
            } = pat;
            let copy = Pattern {
                id: format!("{id}{suffix}"),
                regex: regex.clone(),
                act: Act::Begin,
                name: name.clone(),
                captures: captures.clone(),
                nested: nested.clone(),
                hand_nested: hand_nested.clone(),
                from_included: from_included.clone(),
                split_word: split_word.clone(),
                split_source: split_source.clone(),
                begin_rule: begin_rule.clone(),
            };
            let new_idx = tables.patterns.len();
            tables.patterns.push(copy);
            if let Some(caps) = pattern_captures.get(&pat_idx).cloned() {
                pattern_captures.insert(new_idx, caps);
            }
            copied.insert(pat_idx, new_idx);
        }
    }
    copied
}

/// Appends `<end><suffix>` ends and `<rule><suffix>` rules for each rule in
/// `reach`, updating `for_rule` in place and returning deleted pattern indices.
fn copy_rules(
    tables: &mut Tables,
    reach: &[usize],
    for_rule: usize,
    repeat: &[usize],
    in_for_begin: &HashMap<usize, usize>,
    injection: LocalInjection,
    pattern_captures: &mut HashMap<usize, Vec<usize>>,
) -> Result<HashSet<usize>, GenerateError> {
    let mut deleted = HashSet::new();
    for &rule_idx in reach {
        let missing = || GenerateError::LocalInjection {
            selector: injection.selector.to_owned(),
        };
        let end_idx = tables
            .rules
            .get(rule_idx)
            .and_then(|rule| rule.end)
            .ok_or_else(missing)?;
        let Pattern {
            id,
            regex,
            act,
            name,
            captures,
            nested,
            hand_nested,
            from_included,
            split_word,
            split_source,
            begin_rule,
        } = tables.patterns.get(end_idx).ok_or_else(missing)?;
        let end_copy = Pattern {
            id: format!("{id}{}", injection.suffix),
            regex: regex.clone(),
            act: *act,
            name: name.clone(),
            captures: captures.clone(),
            nested: nested.clone(),
            hand_nested: hand_nested.clone(),
            from_included: from_included.clone(),
            split_word: split_word.clone(),
            split_source: split_source.clone(),
            begin_rule: begin_rule.clone(),
        };
        let end_copy_idx = tables.patterns.len();
        tables.patterns.push(end_copy);
        if let Some(caps) = pattern_captures.get(&end_idx).cloned() {
            pattern_captures.insert(end_copy_idx, caps);
        }
        if rule_idx == for_rule {
            deleted.insert(end_idx);
        }
        let src_rule = tables.rules.get(rule_idx).ok_or_else(missing)?;
        let mut patterns = repeat.to_vec();
        for &pat_idx in &src_rule.patterns {
            patterns.push(in_for_begin.get(&pat_idx).copied().unwrap_or(pat_idx));
        }
        let base_patterns = src_rule.base_patterns.as_ref().map(|base| {
            let mut out = repeat.to_vec();
            out.extend(
                base.iter()
                    .map(|p| in_for_begin.get(p).copied().unwrap_or(*p)),
            );
            out
        });
        if rule_idx == for_rule {
            if let Some(rule) = tables.rules.get_mut(rule_idx) {
                rule.end = Some(end_copy_idx);
                rule.patterns = patterns;
                rule.base_patterns = base_patterns;
            }
        } else {
            let Rule {
                id,
                name,
                content,
                apply_end_last,
                embed,
                transitive_embed,
                embeds_after_own,
                sibling_includes,
                end: _,
                patterns: _,
                base_patterns: _,
            } = src_rule;
            let rule_copy = Rule {
                id: format!("{id}{}", injection.suffix),
                name: name.clone(),
                content: content.clone(),
                end: Some(end_copy_idx),
                apply_end_last: *apply_end_last,
                embed: embed.clone(),
                transitive_embed: transitive_embed.clone(),
                embeds_after_own: *embeds_after_own,
                sibling_includes: sibling_includes.clone(),
                patterns,
                base_patterns,
            };
            tables.rules.push(rule_copy);
        }
    }
    Ok(deleted)
}

/// Drops rules unreachable from `Root` or [`AddedRule`] roots (following both
/// `Act::Begin` and capture-list edges), and patterns unused by surviving
/// rules.
fn prune(
    tables: &mut Tables,
    deleted: &HashSet<usize>,
    pattern_captures: &HashMap<usize, Vec<usize>>,
    added_rules: &[AddedRule],
) {
    let Some(root_idx) = tables.rules.iter().position(|rule| rule.id == "Root") else {
        return;
    };
    let mut seeds = vec![root_idx];
    for added in added_rules {
        if let Some(index) = tables.rules.iter().position(|rule| rule.id == added.id) {
            seeds.push(index);
        }
    }
    let live = live_rules(tables, &seeds, deleted, pattern_captures);
    let mut rule_remap = vec![None; tables.rules.len()];
    let mut kept_rules = Vec::with_capacity(live.len());
    for (index, rule) in tables.rules.drain(..).enumerate() {
        if live.contains(&index) {
            if let Some(slot) = rule_remap.get_mut(index) {
                *slot = Some(kept_rules.len());
            }
            kept_rules.push(rule);
        }
    }
    tables.rules = kept_rules;
    let mut used = HashSet::new();
    for rule in &tables.rules {
        if let Some(end) = rule.end
            && !deleted.contains(&end)
        {
            used.insert(end);
        }
        for &pat_idx in &rule.patterns {
            if !deleted.contains(&pat_idx) {
                used.insert(pat_idx);
            }
        }
    }
    let mut remap = vec![None; tables.patterns.len()];
    let mut kept_patterns = Vec::with_capacity(used.len());
    for (index, mut pattern) in tables.patterns.drain(..).enumerate() {
        if used.contains(&index) {
            pattern.nested.retain_mut(|&mut (_, ref mut rule_idx)| {
                rule_remap
                    .get(*rule_idx)
                    .copied()
                    .flatten()
                    .is_some_and(|new_idx| {
                        *rule_idx = new_idx;
                        true
                    })
            });
            if let Some(slot) = remap.get_mut(index) {
                *slot = Some(kept_patterns.len());
            }
            kept_patterns.push(pattern);
        }
    }
    tables.patterns = kept_patterns;
    for rule in &mut tables.rules {
        rule.end = rule.end.and_then(|end| remap.get(end).copied().flatten());
        rule.patterns.retain_mut(|pat_idx| {
            remap
                .get(*pat_idx)
                .copied()
                .flatten()
                .is_some_and(|new_idx| {
                    *pat_idx = new_idx;
                    true
                })
        });
    }
}
