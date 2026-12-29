//! Pure-Rust, zero-dependency LZ4-block decompressor for bundled grammar
//! payloads.
//!
//! Format:
//!
//! - `[uncompressed_len: u32 LE]` (4 bytes);
//! - sequence stream until input ends:
//!   - `token: u8` (`lit_len = token >> 4`, `match_base = token & 0x0f`);
//!   - extended `lit_len` bytes when `lit_len == 15`;
//!   - `lit_len` raw literal bytes;
//!   - if input remains: `offset: u16 LE` (`1..=out.len()`), extended
//!     `match_len` bytes when `match_base == 15`, then copy `match_base + 4`
//!     bytes from `out.len() - offset`.

/// Hard cap on any single decompressed grammar payload (16 MiB) so malformed
/// inputs cannot trigger unbounded allocation.
const MAX_OUTPUT_BYTES: usize = 16 * 1024 * 1024;

/// Decompresses an LZ4-block payload produced by `codegen/src/grammars.rs`.
///
/// Returns `None` when the input is truncated, corrupted, or exceeds
/// [`MAX_OUTPUT_BYTES`].
#[must_use]
pub(crate) fn decompress(src: &[u8]) -> Option<Vec<u8>> {
    let &[h0, h1, h2, h3] = src.get(..4)? else {
        return None;
    };
    let expected = usize::try_from(u32::from_le_bytes([h0, h1, h2, h3])).ok()?;
    if expected > MAX_OUTPUT_BYTES {
        return None;
    }
    let mut out = Vec::with_capacity(expected);
    let mut pos = 4_usize;

    while let Some(&token) = src.get(pos) {
        pos += 1;
        let mut lit_len = usize::from(token >> 4);
        if lit_len == 15 {
            lit_len = read_extra(src, &mut pos, lit_len)?;
        }
        let lit_end = pos.checked_add(lit_len)?;
        let literals = src.get(pos..lit_end).filter(|lit| {
            out.len()
                .checked_add(lit.len())
                .is_some_and(|n| n <= expected)
        })?;
        out.extend_from_slice(literals);
        pos = lit_end;

        if pos == src.len() {
            break;
        }
        let offset_bytes: [u8; 2] = src.get(pos..pos.checked_add(2)?)?.try_into().ok()?;
        pos += 2;
        let offset = usize::from(u16::from_le_bytes(offset_bytes));
        let copy_start = out.len().checked_sub(offset).filter(|_| offset != 0)?;
        let match_base = usize::from(token & 0x0f);
        let mut match_len = match_base.checked_add(4)?;
        if match_base == 15 {
            match_len = read_extra(src, &mut pos, match_len)?;
        }
        (out.len().checked_add(match_len)? <= expected).then_some(())?;
        for step in 0..match_len {
            let byte = *out.get(copy_start + step)?;
            out.push(byte);
        }
    }

    (out.len() == expected).then_some(out)
}

fn read_extra(src: &[u8], pos: &mut usize, mut total: usize) -> Option<usize> {
    loop {
        let byte = *src.get(*pos)?;
        *pos += 1;
        total = total.checked_add(usize::from(byte))?;
        if byte < 255 {
            return Some(total);
        }
    }
}
