//! Fast line splitting and interning into compact `u32` IDs.

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
use core::iter;

use memchr::memchr_iter;

use crate::options::WhitespaceMode;

const FX_SEED: u64 = 0x517c_c1b7_2722_0a95;
const EMPTY_SLOT: u32 = u32::MAX;

/// Whether a line ended with a trailing `\n` in its source text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrailingNewline {
    /// Line was terminated by `\n` (or source was empty).
    Present,
    /// Final line of the source lacked a trailing `\n`.
    Missing,
}

impl TrailingNewline {
    #[inline]
    pub(crate) const fn from_text(text: &str) -> Self {
        if matches!(text.as_bytes().last(), None | Some(&b'\n')) {
            Self::Present
        } else {
            Self::Missing
        }
    }

    #[inline]
    pub(crate) const fn is_present(self) -> bool {
        matches!(self, Self::Present)
    }
}

/// Splits `text` into lines using `memchr` on `\n`, preserving any `\r` bytes.
#[must_use]
pub(crate) fn split_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    let bytes = text.as_bytes();
    let est_lines = (bytes.len() / 32).max(16);
    let mut lines = Vec::with_capacity(est_lines);
    let mut start = 0;

    for nl in memchr_iter(b'\n', bytes) {
        if let Some(raw) = text.get(start..nl) {
            lines.push(raw);
        }
        start = nl + 1;
    }

    if start < text.len()
        && let Some(raw) = text.get(start..)
    {
        lines.push(raw);
    }

    lines
}

/// Checks whether `line` starts with `prefix` under `mode`.
#[inline]
#[must_use]
fn line_starts_with(line: &str, prefix: &str, mode: WhitespaceMode) -> bool {
    match mode {
        WhitespaceMode::Exact => line.starts_with(prefix),
        WhitespaceMode::IgnoreTrailing => {
            trim_trailing_ws(line.as_bytes()).starts_with(trim_trailing_ws(prefix.as_bytes()))
        }
        WhitespaceMode::IgnoreAll => {
            let mut left = line.bytes().filter(|&b| !is_horizontal_ws(b));
            prefix
                .bytes()
                .filter(|&b| !is_horizontal_ws(b))
                .all(|b| left.next() == Some(b))
        }
    }
}

/// Checks whether two lines are equal under `mode`.
#[inline]
#[must_use]
pub(crate) fn lines_equal(lhs: &str, rhs: &str, mode: WhitespaceMode) -> bool {
    match mode {
        WhitespaceMode::Exact => lhs == rhs,
        WhitespaceMode::IgnoreTrailing => {
            trim_trailing_ws(lhs.as_bytes()) == trim_trailing_ws(rhs.as_bytes())
        }
        WhitespaceMode::IgnoreAll => {
            let left = lhs.bytes().filter(|&b| !is_horizontal_ws(b));
            let mut right = rhs.bytes().filter(|&b| !is_horizontal_ws(b));
            left.eq(right.by_ref())
        }
    }
}

/// Fast 64-bit non-cryptographic hash of `bytes`, reading eight bytes at a
/// time.
#[inline]
fn fxhash_bytes(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0;
    let (chunks, mut rem) = bytes.as_chunks::<8>();
    for &chunk in chunks {
        let word = u64::from_ne_bytes(chunk);
        hash = (hash.rotate_left(5) ^ word).wrapping_mul(FX_SEED);
    }
    if let Some((head, tail)) = rem.split_at_checked(4) {
        let word = match head {
            &[b0, b1, b2, b3] => u64::from(u32::from_ne_bytes([b0, b1, b2, b3])),
            _ => 0,
        };
        hash = (hash.rotate_left(5) ^ word).wrapping_mul(FX_SEED);
        rem = tail;
    }
    if let Some((head, tail)) = rem.split_at_checked(2) {
        let word = match head {
            &[b0, b1] => u64::from(u16::from_ne_bytes([b0, b1])),
            _ => 0,
        };
        hash = (hash.rotate_left(5) ^ word).wrapping_mul(FX_SEED);
        rem = tail;
    }
    if let Some(&byte) = rem.first() {
        hash = (hash.rotate_left(5) ^ u64::from(byte)).wrapping_mul(FX_SEED);
    }
    finalize_fxhash(hash)
}

#[inline]
const fn finalize_fxhash(hash: u64) -> u64 {
    // Fold, multiply, and fold again so differences confined to the top bits
    // of the last word reach the low bits used for table masking.
    let mixed = (hash ^ (hash >> 32)).wrapping_mul(FX_SEED);
    mixed ^ (mixed >> 32)
}

#[inline]
fn hash_line_normalized(line: &str, mode: WhitespaceMode) -> u64 {
    match mode {
        WhitespaceMode::Exact => fxhash_bytes(line.as_bytes()),
        WhitespaceMode::IgnoreTrailing => fxhash_bytes(trim_trailing_ws(line.as_bytes())),
        WhitespaceMode::IgnoreAll => {
            let mut hash: u64 = 0;
            for &byte in line.as_bytes() {
                if !is_horizontal_ws(byte) {
                    hash = (hash.rotate_left(5) ^ u64::from(byte)).wrapping_mul(FX_SEED);
                }
            }
            finalize_fxhash(hash)
        }
    }
}

#[inline]
const fn is_horizontal_ws(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r')
}

#[inline]
fn trim_trailing_ws(mut bytes: &[u8]) -> &[u8] {
    while let Some((&last, rest)) = bytes.split_last() {
        if is_horizontal_ws(last) {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

#[derive(Clone, Copy, Debug)]
struct Slot {
    hash_hi: u32,
    id: u32,
}

impl Slot {
    const EMPTY: Self = Self {
        hash_hi: 0,
        id: EMPTY_SLOT,
    };
}

/// Open-addressed line interner mapping normalized lines to dense `u32` IDs.
#[derive(Debug)]
pub(crate) struct LineInterner<'a> {
    mode: WhitespaceMode,
    entries: Vec<&'a str>,
    slots: Vec<Slot>,
    /// Tracks a single missing-EOF line in `Exact` mode (at most one per side).
    missing_eof: Option<(&'a str, u32)>,
}

impl<'a> LineInterner<'a> {
    /// Creates an interner with pre-allocated capacity for `expected_unique`
    /// distinct lines.
    #[must_use]
    pub(crate) fn with_capacity(mode: WhitespaceMode, expected_unique: usize) -> Self {
        let cap = expected_unique
            .saturating_mul(2)
            .next_power_of_two()
            .max(64);
        Self {
            mode,
            entries: Vec::with_capacity(expected_unique),
            slots: iter::repeat_n(Slot::EMPTY, cap).collect(),
            missing_eof: None,
        }
    }

    /// Number of distinct token IDs allocated so far (`0..num_tokens()`).
    #[inline]
    #[must_use]
    pub(crate) const fn num_tokens(&self) -> usize {
        self.entries.len()
    }

    /// Interns `line` assuming a trailing newline is present.
    #[inline]
    pub(crate) fn intern(&mut self, line: &'a str) -> u32 {
        if self.mode == WhitespaceMode::Exact {
            self.intern_exact(line)
        } else {
            self.intern_normalized(line)
        }
    }

    /// Interns `line` with its [`TrailingNewline`] state and returns its
    /// compact `u32` ID.
    #[inline]
    pub(crate) fn intern_with_eof(&mut self, line: &'a str, trailing: TrailingNewline) -> u32 {
        if self.mode == WhitespaceMode::Exact {
            if trailing == TrailingNewline::Missing {
                return self.intern_missing_eof(line);
            }
            self.intern_exact(line)
        } else {
            self.intern_normalized(line)
        }
    }

    fn intern_missing_eof(&mut self, line: &'a str) -> u32 {
        if let Some((prev, id)) = self.missing_eof
            && prev == line
        {
            return id;
        }
        let new_id = u32::try_from(self.entries.len()).unwrap_or(u32::MAX - 1);
        self.entries.push(line);
        if self.missing_eof.is_none() {
            self.missing_eof = Some((line, new_id));
        }
        new_id
    }

    #[inline]
    fn intern_exact(&mut self, line: &'a str) -> u32 {
        if self.entries.len().saturating_mul(2) >= self.slots.len() {
            self.grow();
        }
        let hash = fxhash_bytes(line.as_bytes());
        let hash_hi = hash_tag(hash);
        let mask = self.slots.len().saturating_sub(1);
        let mut slot_idx = hash_to_slot(hash, mask);

        loop {
            match self.slots.get(slot_idx).copied() {
                None => return 0,
                Some(slot) if slot.id == EMPTY_SLOT => {
                    let new_id = u32::try_from(self.entries.len()).unwrap_or(u32::MAX - 1);
                    self.entries.push(line);
                    if let Some(dst) = self.slots.get_mut(slot_idx) {
                        *dst = Slot {
                            hash_hi,
                            id: new_id,
                        };
                    }
                    return new_id;
                }
                Some(slot)
                    if slot.hash_hi == hash_hi
                        && usize::try_from(slot.id)
                            .ok()
                            .and_then(|idx| self.entries.get(idx))
                            .is_some_and(|&existing| existing == line) =>
                {
                    return slot.id;
                }
                Some(_) => {
                    slot_idx = (slot_idx + 1) & mask;
                }
            }
        }
    }

    fn intern_normalized(&mut self, line: &'a str) -> u32 {
        if self.entries.len().saturating_mul(2) >= self.slots.len() {
            self.grow();
        }
        let hash = hash_line_normalized(line, self.mode);
        let hash_hi = hash_tag(hash);
        let mask = self.slots.len().saturating_sub(1);
        let mut slot_idx = hash_to_slot(hash, mask);

        loop {
            match self.slots.get(slot_idx).copied() {
                None => return 0,
                Some(slot) if slot.id == EMPTY_SLOT => {
                    let new_id = u32::try_from(self.entries.len()).unwrap_or(u32::MAX - 1);
                    self.entries.push(line);
                    if let Some(dst) = self.slots.get_mut(slot_idx) {
                        *dst = Slot {
                            hash_hi,
                            id: new_id,
                        };
                    }
                    return new_id;
                }
                Some(slot)
                    if slot.hash_hi == hash_hi
                        && usize::try_from(slot.id)
                            .ok()
                            .and_then(|idx| self.entries.get(idx))
                            .is_some_and(|&existing| lines_equal(existing, line, self.mode)) =>
                {
                    return slot.id;
                }
                Some(_) => {
                    slot_idx = (slot_idx + 1) & mask;
                }
            }
        }
    }

    /// Interns every line in `lines`, applying `last_trailing` to the final
    /// line.
    #[must_use]
    pub(crate) fn intern_all(
        &mut self,
        lines: &[&'a str],
        last_trailing: TrailingNewline,
    ) -> Vec<u32> {
        let mut ids = Vec::with_capacity(lines.len());
        let Some((&last, init)) = lines.split_last() else {
            return ids;
        };

        if self.mode == WhitespaceMode::Exact {
            for &line in init {
                ids.push(self.intern_exact(line));
            }
            ids.push(self.intern_with_eof(last, last_trailing));
        } else {
            for &line in lines {
                ids.push(self.intern_normalized(line));
            }
        }
        ids
    }

    /// Yields all interned token IDs matching `line` by prefix
    /// (`git diff --anchored=<text>` semantics) or whitespace-normalized
    /// equality.
    pub(crate) fn lookup_matching(&self, line: &str) -> impl Iterator<Item = u32> {
        let mode = self.mode;
        self.entries
            .iter()
            .enumerate()
            .filter(move |(_, existing)| {
                line_starts_with(existing, line, mode) || lines_equal(existing, line, mode)
            })
            .filter_map(|(idx, _)| u32::try_from(idx).ok())
    }

    fn grow(&mut self) {
        let new_cap = self.slots.len().saturating_mul(2).max(64);
        let mask = new_cap.saturating_sub(1);
        let mut new_slots: Vec<Slot> = iter::repeat_n(Slot::EMPTY, new_cap).collect();
        let missing_id = self.missing_eof.map(|(_, id)| id);

        for (idx, &text) in self.entries.iter().enumerate() {
            let id = u32::try_from(idx).unwrap_or(u32::MAX - 1);
            if Some(id) == missing_id {
                continue;
            }
            let hash = hash_line_normalized(text, self.mode);
            let hash_hi = hash_tag(hash);
            let mut slot_idx = hash_to_slot(hash, mask);
            while new_slots.get(slot_idx).is_some_and(|s| s.id != EMPTY_SLOT) {
                slot_idx = (slot_idx + 1) & mask;
            }
            if let Some(dst) = new_slots.get_mut(slot_idx) {
                *dst = Slot { hash_hi, id };
            }
        }
        self.slots = new_slots;
    }
}

#[inline]
fn hash_tag(hash: u64) -> u32 {
    u32::try_from(hash >> 32).unwrap_or(0)
}

#[inline]
fn hash_to_slot(hash: u64, mask: usize) -> usize {
    let mask_u64 = u64::try_from(mask).unwrap_or(u64::MAX);
    usize::try_from(hash & mask_u64).unwrap_or(0)
}
