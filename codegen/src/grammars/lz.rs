//! Deterministic LZ4-block encoder and decoder matching
//! `crates/nishiki-grammars/src/lz.rs`.

/// Compresses `src` with LZ4-block coding prefixed by a 4-byte LE uncompressed
/// length.
pub(super) fn compress(src: &[u8]) -> Vec<u8> {
    let len_u32 = u32::try_from(src.len()).unwrap_or(u32::MAX);
    let mut out = Vec::with_capacity(src.len() / 2 + 16);
    out.extend_from_slice(&len_u32.to_le_bytes());

    let mut table = vec![u32::MAX; 16_384];
    let mut anchor = 0_usize;
    let mut pos = 0_usize;
    let limit = src.len().saturating_sub(5);

    while pos < limit {
        let Some(bytes) = src
            .get(pos..pos + 4)
            .and_then(|window| <[u8; 4]>::try_from(window).ok())
        else {
            break;
        };
        let word = u32::from_le_bytes(bytes);
        let hash = usize::try_from(word.wrapping_mul(2_654_435_761) >> 18).unwrap_or(0) & 16_383;
        let Some(slot) = table.get_mut(hash) else {
            pos += 1;
            continue;
        };
        let prev = *slot;
        *slot = u32::try_from(pos).unwrap_or(u32::MAX);

        if let Some(prev_usize) = (prev != u32::MAX)
            .then(|| usize::try_from(prev).ok())
            .flatten()
            && let Ok(offset) = u16::try_from(pos - prev_usize)
            && src.get(prev_usize..prev_usize + 4) == Some(bytes.as_slice())
        {
            let mut match_len = 4_usize;
            while let (Some(a), Some(b)) =
                (src.get(prev_usize + match_len), src.get(pos + match_len))
                && a == b
            {
                match_len += 1;
            }
            let lit_len = pos - anchor;
            let lit_tok = u8::try_from(lit_len.min(15)).unwrap_or(15);
            let match_extra = match_len - 4;
            let match_tok = u8::try_from(match_extra.min(15)).unwrap_or(15);
            out.push((lit_tok << 4) | match_tok);
            if lit_len >= 15 {
                push_extra(&mut out, lit_len - 15);
            }
            if let Some(lit) = src.get(anchor..pos) {
                out.extend_from_slice(lit);
            }
            out.extend_from_slice(&offset.to_le_bytes());
            if match_extra >= 15 {
                push_extra(&mut out, match_extra - 15);
            }
            pos += match_len;
            anchor = pos;
        } else {
            pos += 1;
        }
    }

    let tail_len = src.len() - anchor;
    if tail_len > 0 || src.is_empty() {
        let lit_tok = u8::try_from(tail_len.min(15)).unwrap_or(15);
        out.push(lit_tok << 4);
        if tail_len >= 15 {
            push_extra(&mut out, tail_len - 15);
        }
        if let Some(tail) = src.get(anchor..) {
            out.extend_from_slice(tail);
        }
    }
    out
}

fn push_extra(out: &mut Vec<u8>, mut rem: usize) {
    while rem >= 255 {
        out.push(255);
        rem -= 255;
    }
    out.push(u8::try_from(rem).unwrap_or(255));
}

#[path = "../../../crates/nishiki-grammars/src/lz.rs"]
mod decode;

pub(super) use decode::decompress;
