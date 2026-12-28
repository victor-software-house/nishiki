//! Candidate lookup table construction and per-rule table cache.

use std::sync::OnceLock;

use nishiki_core::__internal::arena::IdMap;

use super::super::state::Rule;
use super::definitions::build;
use super::starts::Start;
use super::{Pattern, RuleDefinition};

/// Number of `u64` words in a rule's pattern bitmask.
pub(super) const MASK_WORDS: usize = 3;

/// Maximum number of patterns a rule's bitmask covers.
#[cfg(test)]
pub(super) const MASK_BITS: usize = MASK_WORDS * 64;

type Mask = [u64; MASK_WORDS];

#[inline]
fn set_bit(mask: &mut Mask, index: usize) {
    if let Some(word) = mask.get_mut(index / 64) {
        *word |= 1_u64 << (index % 64);
    }
}

#[inline]
fn mask_or(a: Mask, b: Mask) -> Mask {
    [a[0] | b[0], a[1] | b[1], a[2] | b[2]]
}

struct StartMasks {
    by_byte: [Mask; 256],
    any: Mask,
    anchored: Mask,
    bol: Mask,
    zero: [Mask; 8],
    has_any: bool,
}

fn build_start_masks(
    order: &[Pattern],
    zero_width: &[(Pattern, &'static [u8])],
    end_literal: &[u8],
) -> StartMasks {
    let mut out = StartMasks {
        by_byte: [[0; MASK_WORDS]; 256],
        any: [0; MASK_WORDS],
        anchored: [0; MASK_WORDS],
        bol: [0; MASK_WORDS],
        zero: [[0; MASK_WORDS]; 8],
        has_any: false,
    };
    for (index, &pattern) in order.iter().enumerate() {
        if pattern.anchored() {
            set_bit(&mut out.anchored, index);
        }
        if pattern.at_line_start() {
            set_bit(&mut out.bol, index);
        }
        match pattern.start() {
            Start::Bytes(set) => {
                for &b in set {
                    if let Some(mask) = out.by_byte.get_mut(usize::from(b)) {
                        set_bit(mask, index);
                    }
                }
            }
            Start::Class(test) => {
                for b in 0..=u8::MAX {
                    if test(b)
                        && let Some(mask) = out.by_byte.get_mut(usize::from(b))
                    {
                        set_bit(mask, index);
                    }
                }
            }
            Start::After(_) => {
                if let Some(slot) = zero_width.iter().position(|&(p, _)| p == pattern)
                    && let Some(mask) = out.zero.get_mut(slot.min(7))
                {
                    set_bit(mask, index);
                }
            }
            Start::Any => {
                out.has_any = true;
                set_bit(&mut out.any, index);
            }
            Start::Never => {
                if let Some(&b) = end_literal
                    .first()
                    .filter(|_| pattern == Pattern::EndLiteral)
                    && let Some(mask) = out.by_byte.get_mut(usize::from(b))
                {
                    set_bit(mask, index);
                }
            }
        }
    }
    out
}

fn append_mask_patterns(key: Mask, order: &[Pattern], arena: &mut Vec<Pattern>) -> (usize, usize) {
    let start = arena.len();
    for (word_index, &(mut word)) in key.iter().enumerate() {
        let offset = word_index * 64;
        while word != 0 {
            let bit = usize::try_from(word.trailing_zeros()).unwrap_or(0);
            if let Some(&pattern) = order.get(offset + bit) {
                arena.push(pattern);
            }
            word &= word - 1;
        }
    }
    (start, arena.len() - start)
}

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
/// What each pattern needs is computed once into bitmasks, so the lookup table
/// only combines masks and expands each unique mask once.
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
        let slot = masks.iter().position(|&m| m == mask).unwrap_or_else(|| {
            masks.push(mask);
            masks.len() - 1
        });
        if let Some(cell) = definition.after.get_mut(usize::from(b)) {
            *cell = u8::try_from(slot).unwrap_or_default();
        }
    }
    let start_masks = build_start_masks(&order, &zero_width, definition.end_literal);
    let mut known: IdMap<Mask, (usize, usize)> = IdMap::default();
    definition.index.reserve(4 * masks.len() * 256);
    for variant in 0..4_usize {
        let mut variant_base = start_masks.any;
        if variant & 1 != 0 {
            variant_base = mask_or(variant_base, start_masks.anchored);
        }
        if variant & 2 != 0 {
            variant_base = mask_or(variant_base, start_masks.bol);
        }
        for &mask in &masks {
            let mut base = variant_base;
            let mut bits = mask;
            while bits != 0 {
                let slot = usize::try_from(bits.trailing_zeros()).unwrap_or(0);
                if let Some(&zero) = start_masks.zero.get(slot) {
                    base = mask_or(base, zero);
                }
                bits &= bits - 1;
            }
            for &byte_mask in &start_masks.by_byte {
                let key = mask_or(base, byte_mask);
                let place = *known
                    .entry(key)
                    .or_insert_with(|| append_mask_patterns(key, &order, &mut definition.arena));
                definition.index.push(place);
            }
        }
    }
    definition.skip_blanks = !start_masks.has_any;
    definition.order = order.into_boxed_slice();
    definition
}

/// Every rule's table, indexed by [`Rule::index`], built when first needed.
static TABLE: [OnceLock<RuleDefinition>; Rule::ALL.len()] =
    [const { OnceLock::new() }; Rule::ALL.len()];

/// The definition of `rule`.
pub(crate) fn rule_definition(rule: Rule) -> &'static RuleDefinition {
    let [first, ..] = &TABLE;
    TABLE
        .get(rule.index())
        .unwrap_or(first)
        .get_or_init(move || with_tables(build(rule)))
}
