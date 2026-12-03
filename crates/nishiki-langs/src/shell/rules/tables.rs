//! Candidate lookup table construction and per-rule table cache.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::super::state::Rule;
use super::definitions::build;
use super::starts::Start;
use super::{Pattern, RuleDefinition};

/// Builds the candidate tables of `definition`.
/// For each byte at a position and each byte before it, they list the
/// patterns that can match there.
/// Positions whose list is empty are skipped without trying anything.
///
/// The zero-width patterns that depend on the previous byte are listed in
/// order.
/// Each byte before a position activates a set of them, a bit each.
/// There are at most eight such patterns and at most 256 distinct sets.
///
/// `every_rule_fits_its_tables` checks both, so the fallbacks never apply.
/// What each pattern needs is computed once, so the lists only look it up.
fn with_tables(mut definition: RuleDefinition) -> RuleDefinition {
    let mut order: Vec<Pattern> = Vec::new();
    if let Some(end) = definition.end
        && !definition.end_last
    {
        order.push(end);
    }
    order.extend(definition.order.iter().copied());
    if let Some(end) = definition.end
        && definition.end_last
    {
        order.push(end);
    }
    let mut zero_width: Vec<(Pattern, &'static [u8])> = Vec::new();
    for &pattern in &order {
        if let Start::After(set) = pattern.start() {
            zero_width.push((pattern, set));
        }
    }
    let mut masks: Vec<u8> = vec![0];
    for b in 0..=u8::MAX {
        let mut mask = 0_u8;
        for (index, (_, set)) in zero_width.iter().enumerate() {
            if set.contains(&b) {
                mask |= 1 << index.min(7);
            }
        }
        let slot = if let Some(slot) = masks.iter().position(|&m| m == mask) {
            slot
        } else {
            masks.push(mask);
            masks.len() - 1
        };
        definition.after[usize::from(b)] = u8::try_from(slot).unwrap_or_default();
    }
    let classes: Vec<([bool; 256], Option<usize>)> = order
        .iter()
        .map(|&pattern| {
            let mut class = [false; 256];
            let mut zero = None;
            match pattern.start() {
                Start::Bytes(set) => {
                    for &b in set {
                        class[usize::from(b)] = true;
                    }
                }
                Start::Class(test) => {
                    for b in 0..=u8::MAX {
                        class[usize::from(b)] = test(b);
                    }
                }
                Start::After(_) => zero = zero_width.iter().position(|&(p, _)| p == pattern),
                Start::Any => class = [true; 256],
                Start::Never => {
                    if let Some(&b) = definition
                        .end_literal
                        .first()
                        .filter(|_| pattern == Pattern::EndLiteral)
                    {
                        class[usize::from(b)] = true;
                    }
                }
            }
            (class, zero)
        })
        .collect();
    let mut known: HashMap<Vec<Pattern>, (usize, usize)> = HashMap::new();
    for variant in 0..4_usize {
        let (first, bol) = (variant & 1 != 0, variant & 2 != 0);
        for &mask in &masks {
            for b in 0..=u8::MAX {
                let list: Vec<Pattern> = order
                    .iter()
                    .zip(&classes)
                    .filter(|&(&pattern, &(class, zero))| {
                        class[usize::from(b)]
                            || zero.is_some_and(|index| mask & (1 << index.min(7)) != 0)
                            || (first && pattern.anchored())
                            || (bol && pattern.at_line_start())
                    })
                    .map(|(&pattern, _)| pattern)
                    .collect();
                let place = if let Some(&place) = known.get(&list) {
                    place
                } else {
                    let place = (definition.arena.len(), list.len());
                    definition.arena.extend_from_slice(&list);
                    known.insert(list, place);
                    place
                };
                definition.index.push(place);
            }
        }
    }
    definition.skip_blanks = !order
        .iter()
        .any(|pattern| matches!(pattern.start(), Start::Any));
    definition.order = order.into_boxed_slice();
    definition
}

/// Every rule's table, indexed by [`Rule::index`], built when first needed.
static TABLE: [OnceLock<RuleDefinition>; Rule::ALL.len()] =
    [const { OnceLock::new() }; Rule::ALL.len()];

/// The definition of `rule`.
pub(crate) fn rule_definition(rule: Rule) -> &'static RuleDefinition {
    TABLE[rule.index()].get_or_init(move || with_tables(build(rule)))
}
