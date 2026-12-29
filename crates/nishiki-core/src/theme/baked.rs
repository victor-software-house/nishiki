//! Pre-baked static theme tables for zero-parse, zero-allocation theme loading.
//!
//! `codegen` runs [`Theme::new`](super::Theme::new) once at generation time.
//! It serializes the finalized trie into packed little-endian byte tables in
//! `.rodata` (one `.bin` per theme plus a shared UTF-8 string pool).
//! [`StaticTheme::apply`] walks those bytes directly with zero heap allocation
//! and zero `unsafe` code, matching [`Trie::apply`] color-for-color.

use std::{collections::HashMap, error::Error, fmt};

use super::{
    Color, ColorScheme, FontStyle, Style, apply_uncached_chain_with,
    explain::{self, explain_scope_step},
    trie::{
        Combinator, Trie,
        children::{EMPTY, Keys, MAX_PROBE, home},
        css::RuleColor,
        match_ancestor, walk_scope_parts,
    },
};
use crate::{arena::Arena, bytes};

/// Top bit reserved for deterministic compile-time ids of static themes so they
/// can never collide with dynamic [`Theme::new`](super::Theme::new) ids.
pub const STATIC_THEME_ID_BIT: u64 = 1_u64 << 63;

/// Fixed byte stride of one packed trie node:
/// `[part_off: u24, part_len: u8, rule_start: u16, rule_len: u16]`.
const NODE_BYTES: usize = 8;

/// Fixed byte stride of one packed specificity-ordered rule:
/// `[parent_start: u16, parent_len: u8, flags_and_font: u8, fg: [u8; 4], bg:
/// [u8; 4]]`.
const RULE_BYTES: usize = 12;

/// Fixed byte stride of one packed parent selector reference into `strings`:
/// `[off: u24, len: u8]`.
const PARENT_BYTES: usize = 4;

/// Fixed byte stride of one packed open-addressed child-lookup slot:
/// `[hash: u64, parent: u16, child: u16]`.
const SLOT_BYTES: usize = 12;

/// Sentinel child index marking an empty slot in the packed hash table.
const EMPTY_SLOT_U16: u16 = u16::MAX;

/// Bit flags in a packed rule's `flags_and_font` byte.
/// Bits `4..=7` carry the 4-bit [`FontStyle`] mask.
const FLAG_FG: u8 = 0x01;
const FLAG_BG: u8 = 0x02;
const FLAG_FONT: u8 = 0x04;

/// Pre-baked static representation of a hex-only [`Theme`](super::Theme).
///
/// The single byte slice `bytes` packs four contiguous sections in order:
///
/// - `0..nodes_end`: trie nodes (8 bytes each);
/// - `nodes_end..rules_end`: specificity-ordered rules (12 bytes each);
/// - `rules_end..parents_end`: parent selector refs (4 bytes each);
/// - `parents_end..`: power-of-two open-addressed slots (12 bytes each).
#[derive(Clone, Copy, Debug)]
pub struct StaticTheme {
    /// Deterministic id (combined with [`STATIC_THEME_ID_BIT`] on wrap).
    pub id: u64,
    /// Theme name; empty string represents `None`.
    pub name: &'static str,
    /// Light or dark color scheme.
    pub color_scheme: ColorScheme,
    /// Default style for tokens no rule matches.
    pub defaults: Style,
    /// Three hash keys for the open-addressed child table.
    pub keys: [u64; 3],
    /// Shared UTF-8 string pool that stores scope parts and parent selectors.
    pub strings: &'static str,
    /// Packed binary sections (`nodes | rules | parents | slots`).
    pub bytes: &'static [u8],
    /// Byte offset where the nodes section ends and rules begin.
    pub nodes_end: usize,
    /// Byte offset where the rules section ends and parents begin.
    pub rules_end: usize,
    /// Byte offset where the parents section ends and slots begin.
    pub parents_end: usize,
}

impl StaticTheme {
    /// Applies each uncached stack in `uncached` (innermost first) onto
    /// `style`, caching each intermediate ancestor into `by_stack`.
    ///
    /// Kept out of line so `style_miss` stays compact for owned themes.
    #[inline(never)]
    pub(super) fn apply_uncached_chain(
        &self,
        arena: &Arena,
        uncached: &[u32],
        style: &mut Style,
        by_stack: &mut [Style],
    ) {
        apply_uncached_chain_with(arena, uncached, style, by_stack, |scope, outer, s| {
            self.apply_scope(scope, &outer, s);
        });
    }

    /// Applies the rules for `scope` with enclosing scopes `outer` (innermost
    /// first) onto `style`.
    pub(super) fn apply_scope<'a>(
        &self,
        scope: &str,
        outer: &(impl Iterator<Item = &'a str> + Clone),
        style: &mut Style,
    ) {
        let index = walk_scope_parts(scope, |node, part| self.find(node, part));
        let Some((rule_start, rule_len)) = self.node_rules(index) else {
            return;
        };
        for offset in 0..rule_len {
            let Some(rule) = self.rule(rule_start + offset) else {
                break;
            };
            let matched = rule.parent_len == 0
                || self.rule_matches(rule.parent_start, rule.parent_len, outer.clone());
            if matched {
                if rule.flags & FLAG_FONT != 0 {
                    style.font = FontStyle::from_raw_bits(rule.flags >> 4);
                }
                if rule.flags & FLAG_FG != 0 {
                    style.foreground = rule.fg;
                }
                if rule.flags & FLAG_BG != 0 {
                    style.background = rule.bg;
                }
                break;
            }
        }
    }

    /// Resolves `path` (outermost first) into `out`, recording the winning
    /// `TextMate` selector for each visual attribute.
    pub(super) fn explain(&self, path: &[&str], out: &mut super::StyleMatch) {
        let Some((scope, outer)) = path.split_last() else {
            return;
        };
        let outer = outer.iter().rev().copied();
        explain_scope_step(
            scope,
            |node, part| self.find(node, part),
            |node| {
                let (rule_start, rule_len) = self.node_rules(node)?;
                for offset in 0..rule_len {
                    let rule = self.rule(rule_start + offset)?;
                    let matched = rule.parent_len == 0
                        || self.rule_matches(rule.parent_start, rule.parent_len, outer.clone());
                    if matched {
                        let mut parents = Vec::with_capacity(rule.parent_len);
                        for idx in 0..rule.parent_len {
                            if let Some(p) = self.parent_str(rule.parent_start + idx) {
                                parents.push(p);
                            }
                        }
                        return Some(explain::RuleView {
                            parents,
                            foreground: (rule.flags & FLAG_FG != 0).then_some(rule.fg),
                            background: (rule.flags & FLAG_BG != 0).then_some(rule.bg),
                            font: (rule.flags & FLAG_FONT != 0)
                                .then(|| FontStyle::from_raw_bits(rule.flags >> 4)),
                        });
                    }
                }
                None
            },
            |fg, style| style.foreground = fg,
            |bg, style| style.background = bg,
            out,
        );
    }

    fn find(&self, parent: usize, part: &str) -> Option<usize> {
        let slots = self.bytes.get(self.parents_end..)?;
        let count = slots.len() / SLOT_BYTES;
        if count == 0 || !count.is_power_of_two() {
            return None;
        }
        let parent_u16 = u16::try_from(parent).ok()?;
        let hash = Keys::from_raw(self.keys).hash(parent, part);
        let mask = count - 1;
        let home_slot = home(hash, mask);
        for probe in 0..MAX_PROBE {
            let at = (home_slot + probe) & mask;
            let base = at.checked_mul(SLOT_BYTES)?;
            let &[h0, h1, h2, h3, h4, h5, h6, h7, p0, p1, c0, c1] =
                slots.get(base..base + SLOT_BYTES)?
            else {
                return None;
            };
            let child = u16::from_le_bytes([c0, c1]);
            if child == EMPTY_SLOT_U16 {
                return None;
            }
            let slot_hash = u64::from_le_bytes([h0, h1, h2, h3, h4, h5, h6, h7]);
            let slot_parent = u16::from_le_bytes([p0, p1]);
            if slot_hash == hash && slot_parent == parent_u16 {
                let child_idx = usize::from(child);
                if self
                    .node_part(child_idx)
                    .is_some_and(|node_part| bytes::same(node_part.as_bytes(), part.as_bytes()))
                {
                    return Some(child_idx);
                }
            }
        }
        None
    }

    fn node_slice(&self, index: usize) -> Option<&'static [u8]> {
        let nodes = self.bytes.get(..self.nodes_end)?;
        let start = index.checked_mul(NODE_BYTES)?;
        nodes.get(start..start + NODE_BYTES)
    }

    fn node_part(&self, index: usize) -> Option<&'static str> {
        let &[b0, b1, b2, len, ..] = self.node_slice(index)? else {
            return None;
        };
        self.string_ref(b0, b1, b2, len)
    }

    fn node_rules(&self, index: usize) -> Option<(usize, usize)> {
        let &[_, _, _, _, s0, s1, l0, l1] = self.node_slice(index)? else {
            return None;
        };
        let start = usize::from(u16::from_le_bytes([s0, s1]));
        let len = usize::from(u16::from_le_bytes([l0, l1]));
        Some((start, len))
    }

    fn rule(&self, index: usize) -> Option<PackedRule> {
        let rules = self.bytes.get(self.nodes_end..self.rules_end)?;
        let start = index.checked_mul(RULE_BYTES)?;
        let &[
            ps0,
            ps1,
            parent_len,
            flags,
            fr,
            fg,
            fb,
            fa,
            bg_r,
            bg_g,
            bg_b,
            bg_a,
        ] = rules.get(start..start + RULE_BYTES)?
        else {
            return None;
        };
        Some(PackedRule {
            parent_start: usize::from(u16::from_le_bytes([ps0, ps1])),
            parent_len: usize::from(parent_len),
            flags,
            fg: Color {
                r: fr,
                g: fg,
                b: fb,
                a: fa,
            },
            bg: Color {
                r: bg_r,
                g: bg_g,
                b: bg_b,
                a: bg_a,
            },
        })
    }

    fn parent_str(&self, index: usize) -> Option<&'static str> {
        let parents = self.bytes.get(self.rules_end..self.parents_end)?;
        let start = index.checked_mul(PARENT_BYTES)?;
        let &[b0, b1, b2, len] = parents.get(start..start + PARENT_BYTES)? else {
            return None;
        };
        self.string_ref(b0, b1, b2, len)
    }

    fn string_ref(&self, b0: u8, b1: u8, b2: u8, len: u8) -> Option<&'static str> {
        let off = usize::try_from(u32::from_le_bytes([b0, b1, b2, 0])).ok()?;
        let end = off.checked_add(usize::from(len))?;
        self.strings.get(off..end)
    }

    fn rule_matches<'a>(
        &self,
        parent_start: usize,
        parent_len: usize,
        mut scopes: impl Iterator<Item = &'a str>,
    ) -> bool {
        let mut idx = 0;
        while idx < parent_len {
            let Some(mut selector) = self.parent_str(parent_start + idx) else {
                return false;
            };
            idx += 1;
            let combinator = if selector == ">" {
                let Some(next) = (idx < parent_len)
                    .then(|| self.parent_str(parent_start + idx))
                    .flatten()
                else {
                    return false;
                };
                idx += 1;
                selector = next;
                Combinator::Child
            } else {
                Combinator::Descendant
            };
            if !match_ancestor(&mut scopes, selector, combinator) {
                return false;
            }
        }
        true
    }
}

struct PackedRule {
    parent_start: usize,
    parent_len: usize,
    flags: u8,
    fg: Color,
    bg: Color,
}

/// Error returned when a built theme cannot be serialized into [`StaticTheme`]
/// tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BakeError {
    /// The theme is already static rather than owned.
    AlreadyStatic,
    /// The theme contains non-hex CSS colour strings not supported in static
    /// tables.
    HasCssColors,
    /// A scope part or parent selector exceeded 255 bytes.
    StringTooLong,
    /// The shared string pool exceeded the 24-bit byte offset limit.
    PoolOverflow,
    /// The theme exceeded a `u16` index or count bound (`nodes`, `rules`, or
    /// `parents`).
    IndexOverflow,
}

impl fmt::Display for BakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyStatic => f.write_str("theme is already static"),
            Self::HasCssColors => f.write_str("static themes do not support non-hex CSS colours"),
            Self::StringTooLong => f.write_str("scope part or selector exceeds 255 bytes"),
            Self::PoolOverflow => f.write_str("shared string pool exceeds 24-bit offset"),
            Self::IndexOverflow => f.write_str("theme table exceeds u16 index limit"),
        }
    }
}

impl Error for BakeError {}

/// Deduplicated UTF-8 string pool shared across baked static themes.
#[derive(Clone, Debug, Default)]
pub struct StringPool {
    buffer: String,
    offsets: HashMap<String, (u32, u8)>,
}

impl StringPool {
    /// Creates an empty string pool.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Interns `text` into the pool, returning its `(offset, len)` reference.
    ///
    /// # Errors
    ///
    /// Returns [`BakeError::StringTooLong`] when `text.len() > 255` or
    /// [`BakeError::PoolOverflow`] when the offset exceeds 24 bits.
    pub fn intern(&mut self, text: &str) -> Result<(u32, u8), BakeError> {
        if let Some(&entry) = self.offsets.get(text) {
            return Ok(entry);
        }
        #[expect(
            clippy::map_err_ignore,
            reason = "BakeError::StringTooLong encodes the u8 overflow"
        )]
        let len = u8::try_from(text.len()).map_err(|_| BakeError::StringTooLong)?;
        #[expect(
            clippy::map_err_ignore,
            reason = "BakeError::PoolOverflow encodes the 24-bit offset overflow"
        )]
        let offset = u32::try_from(self.buffer.len()).map_err(|_| BakeError::PoolOverflow)?;
        if offset >= (1_u32 << 24) {
            return Err(BakeError::PoolOverflow);
        }
        self.buffer.push_str(text);
        self.offsets.insert(text.to_owned(), (offset, len));
        Ok((offset, len))
    }

    /// Returns the concatenated UTF-8 backing string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.buffer
    }
}

/// Serialized sections produced by theme baking for code generation.
#[derive(Clone, Debug)]
pub struct BakedTheme {
    /// Three hash keys for the open-addressed child table.
    pub keys: [u64; 3],
    /// Packed binary sections (`nodes | rules | parents | slots`).
    pub bytes: Vec<u8>,
    /// Byte offset where the nodes section ends and rules begin.
    pub nodes_end: usize,
    /// Byte offset where the rules section ends and parents begin.
    pub rules_end: usize,
    /// Byte offset where the parents section ends and slots begin.
    pub parents_end: usize,
}

impl BakedTheme {
    /// Returns `[nodes_end, rules_end, parents_end]`.
    #[cfg(test)]
    pub(crate) const fn section_ends(&self) -> [usize; 3] {
        [self.nodes_end, self.rules_end, self.parents_end]
    }
}

/// Serializes `trie` into packed [`BakedTheme`], interning every scope
/// part and parent selector into `pool`.
///
/// # Errors
///
/// Returns [`BakeError`] when the trie uses non-hex CSS colours or exceeds
/// packed index bounds.
pub(super) fn bake_trie(trie: &Trie, pool: &mut StringPool) -> Result<BakedTheme, BakeError> {
    let (nodes, keys, slots, has_css) = trie.raw_parts();
    if has_css {
        return Err(BakeError::HasCssColors);
    }
    if nodes.len() >= usize::from(EMPTY_SLOT_U16) {
        return Err(BakeError::IndexOverflow);
    }
    let mut node_bytes = Vec::with_capacity(nodes.len() * NODE_BYTES);
    let mut rule_bytes = Vec::new();
    let mut parent_bytes = Vec::new();
    let mut rule_count = 0_usize;
    let mut parent_count = 0_usize;
    for node in nodes {
        let (part_off, part_len) = pool.intern(&node.part)?;
        let rule_start = to_u16(rule_count)?;
        let rule_len = to_u16(node.ordered.len())?;
        push_str_ref(&mut node_bytes, part_off, part_len);
        node_bytes.extend_from_slice(&rule_start.to_le_bytes());
        node_bytes.extend_from_slice(&rule_len.to_le_bytes());
        for rule in &node.ordered {
            let parent_start = to_u16(parent_count)?;
            #[expect(
                clippy::map_err_ignore,
                reason = "BakeError::IndexOverflow encodes parent count overflow"
            )]
            let parent_len =
                u8::try_from(rule.parents.len()).map_err(|_| BakeError::IndexOverflow)?;
            for parent in &rule.parents {
                let (p_off, p_len) = pool.intern(parent)?;
                push_str_ref(&mut parent_bytes, p_off, p_len);
            }
            parent_count += rule.parents.len();
            let mut flags = 0_u8;
            let fg = match rule.colors.foreground {
                Some(RuleColor::Hex(color)) => {
                    flags |= FLAG_FG;
                    color
                }
                Some(RuleColor::Css(_)) => return Err(BakeError::HasCssColors),
                None => ZERO_COLOR,
            };
            let bg = match rule.colors.background {
                Some(RuleColor::Hex(color)) => {
                    flags |= FLAG_BG;
                    color
                }
                Some(RuleColor::Css(_)) => return Err(BakeError::HasCssColors),
                None => ZERO_COLOR,
            };
            if let Some(font) = rule.font_style {
                flags |= FLAG_FONT | ((font.bits() & 0x0f) << 4);
            }
            rule_bytes.extend_from_slice(&parent_start.to_le_bytes());
            rule_bytes.push(parent_len);
            rule_bytes.push(flags);
            rule_bytes.extend_from_slice(&[fg.r, fg.g, fg.b, fg.a]);
            rule_bytes.extend_from_slice(&[bg.r, bg.g, bg.b, bg.a]);
            rule_count += 1;
        }
    }
    let mut slot_bytes = Vec::with_capacity(slots.len() * SLOT_BYTES);
    for slot in slots {
        if slot.child == EMPTY {
            slot_bytes.extend_from_slice(&0_u64.to_le_bytes());
            slot_bytes.extend_from_slice(&0_u16.to_le_bytes());
            slot_bytes.extend_from_slice(&EMPTY_SLOT_U16.to_le_bytes());
        } else {
            let parent = to_u16(slot.parent)?;
            let child = to_u16(slot.child)?;
            if child == EMPTY_SLOT_U16 {
                return Err(BakeError::IndexOverflow);
            }
            slot_bytes.extend_from_slice(&slot.hash.to_le_bytes());
            slot_bytes.extend_from_slice(&parent.to_le_bytes());
            slot_bytes.extend_from_slice(&child.to_le_bytes());
        }
    }
    let nodes_end = node_bytes.len();
    let rules_end = nodes_end + rule_bytes.len();
    let parents_end = rules_end + parent_bytes.len();
    let mut data = Vec::with_capacity(parents_end + slot_bytes.len());
    data.extend_from_slice(&node_bytes);
    data.extend_from_slice(&rule_bytes);
    data.extend_from_slice(&parent_bytes);
    data.extend_from_slice(&slot_bytes);
    Ok(BakedTheme {
        keys: keys.to_raw(),
        bytes: data,
        nodes_end,
        rules_end,
        parents_end,
    })
}

const ZERO_COLOR: Color = Color {
    r: 0,
    g: 0,
    b: 0,
    a: 0,
};

fn to_u16(value: usize) -> Result<u16, BakeError> {
    #[expect(
        clippy::map_err_ignore,
        reason = "BakeError::IndexOverflow encodes the u16 bound failure"
    )]
    u16::try_from(value).map_err(|_| BakeError::IndexOverflow)
}

fn push_str_ref(out: &mut Vec<u8>, offset: u32, len: u8) {
    let [b0, b1, b2, _] = offset.to_le_bytes();
    out.extend_from_slice(&[b0, b1, b2, len]);
}
