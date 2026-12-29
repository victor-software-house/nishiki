//! Fast line splitting and interning into compact `u32` IDs.

use memchr::memchr_iter;

use crate::options::WhitespaceMode;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const EMPTY_SLOT: u32 = u32::MAX;

/// Splits `text` into lines using `memchr` on `\n`, stripping trailing `\n`
/// and optional `\r`.
#[must_use]
pub(crate) fn split_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;

    for nl in memchr_iter(b'\n', bytes) {
        if let Some(raw) = text.get(start..nl) {
            lines.push(raw.strip_suffix('\r').unwrap_or(raw));
        }
        start = nl + 1;
    }

    if start < text.len()
        && let Some(raw) = text.get(start..)
    {
        lines.push(raw.strip_suffix('\r').unwrap_or(raw));
    }

    lines
}

/// Computes FNV-1a 64-bit hash of `line` under `mode`.
#[inline]
#[must_use]
pub(crate) fn hash_line(line: &str, mode: WhitespaceMode) -> u64 {
    match mode {
        WhitespaceMode::Exact => fnv1a_bytes(line.as_bytes()),
        WhitespaceMode::IgnoreTrailing => fnv1a_bytes(trim_trailing_ws(line.as_bytes())),
        WhitespaceMode::IgnoreAll => {
            let mut hash = FNV_OFFSET_BASIS;
            for &byte in line.as_bytes() {
                if !is_horizontal_ws(byte) {
                    hash ^= u64::from(byte);
                    hash = hash.wrapping_mul(FNV_PRIME);
                }
            }
            hash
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

#[inline]
fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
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
struct InternedEntry<'a> {
    hash: u64,
    text: &'a str,
}

/// Open-addressed line interner mapping normalized lines to dense `u32` IDs.
#[derive(Debug)]
pub(crate) struct LineInterner<'a> {
    mode: WhitespaceMode,
    entries: Vec<InternedEntry<'a>>,
    slots: Vec<u32>,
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
            slots: vec![EMPTY_SLOT; cap],
        }
    }

    /// Interns `line` and returns its compact `u32` ID.
    pub(crate) fn intern(&mut self, line: &'a str) -> u32 {
        if self.entries.len().saturating_mul(2) >= self.slots.len() {
            self.grow();
        }
        let hash = hash_line(line, self.mode);
        let mask = self.slots.len().saturating_sub(1);
        let mut slot_idx = hash_to_slot(hash, mask);

        loop {
            match self.slots.get(slot_idx).copied() {
                None => return 0,
                Some(EMPTY_SLOT) => {
                    let new_id = u32::try_from(self.entries.len()).unwrap_or(u32::MAX - 1);
                    self.entries.push(InternedEntry { hash, text: line });
                    if let Some(slot) = self.slots.get_mut(slot_idx) {
                        *slot = new_id;
                    }
                    return new_id;
                }
                Some(existing) => {
                    let matched = usize::try_from(existing)
                        .ok()
                        .and_then(|idx| self.entries.get(idx))
                        .is_some_and(|entry| {
                            entry.hash == hash && lines_equal(entry.text, line, self.mode)
                        });
                    if matched {
                        return existing;
                    }
                    slot_idx = (slot_idx + 1) & mask;
                }
            }
        }
    }

    /// Interns every line in `lines` into a vector of `u32` IDs.
    #[must_use]
    pub(crate) fn intern_all(&mut self, lines: &[&'a str]) -> Vec<u32> {
        let mut ids = Vec::with_capacity(lines.len());
        for &line in lines {
            ids.push(self.intern(line));
        }
        ids
    }

    fn grow(&mut self) {
        let new_cap = self.slots.len().saturating_mul(2).max(64);
        let mask = new_cap.saturating_sub(1);
        let mut new_slots = vec![EMPTY_SLOT; new_cap];

        for (idx, entry) in self.entries.iter().enumerate() {
            let id = u32::try_from(idx).unwrap_or(u32::MAX - 1);
            let mut slot_idx = hash_to_slot(entry.hash, mask);
            while new_slots.get(slot_idx).is_some_and(|&v| v != EMPTY_SLOT) {
                slot_idx = (slot_idx + 1) & mask;
            }
            if let Some(slot) = new_slots.get_mut(slot_idx) {
                *slot = id;
            }
        }
        self.slots = new_slots;
    }
}

#[inline]
fn hash_to_slot(hash: u64, mask: usize) -> usize {
    let mask_u64 = u64::try_from(mask).unwrap_or(u64::MAX);
    usize::try_from(hash & mask_u64).unwrap_or(0)
}
