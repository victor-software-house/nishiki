//! Deterministic LZ4-block encoder and decoder matching
//! `crates/nishiki-grammars/src/lz.rs`.

/// Compresses `src` with LZ4-block coding prefixed by a 4-byte LE uncompressed
/// length.
pub(super) fn compress(src: &[u8]) -> Vec<u8> {
    let len_u32 = u32::try_from(src.len()).unwrap_or(u32::MAX);
    let mut out = Vec::with_capacity(src.len() / 2 + 16);
    out.extend_from_slice(&len_u32.to_le_bytes());

    let mut table = [u32::MAX; 16_384];
    let mut anchor = 0_usize;
    let mut pos = 0_usize;
    let limit = src.len().saturating_sub(5);

    while pos < limit {
        let word = u32::from_le_bytes([src[pos], src[pos + 1], src[pos + 2], src[pos + 3]]);
        let hash = usize::try_from(word.wrapping_mul(2_654_435_761) >> 18).unwrap_or(0) & 16_383;
        let prev = table[hash];
        table[hash] = u32::try_from(pos).unwrap_or(u32::MAX);

        if let Some(prev_usize) = (prev != u32::MAX)
            .then(|| usize::try_from(prev).ok())
            .flatten()
            && pos - prev_usize <= usize::from(u16::MAX)
            && src[prev_usize..prev_usize + 4] == src[pos..pos + 4]
        {
            let mut match_len = 4_usize;
            while pos + match_len < src.len() && src[prev_usize + match_len] == src[pos + match_len]
            {
                match_len += 1;
            }
            let lit_len = pos - anchor;
            let offset = u16::try_from(pos - prev_usize).unwrap_or(u16::MAX);
            let lit_tok = u8::try_from(lit_len.min(15)).unwrap_or(15);
            let match_extra = match_len - 4;
            let match_tok = u8::try_from(match_extra.min(15)).unwrap_or(15);
            out.push((lit_tok << 4) | match_tok);
            if lit_len >= 15 {
                push_extra(&mut out, lit_len - 15);
            }
            out.extend_from_slice(&src[anchor..pos]);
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
        out.extend_from_slice(&src[anchor..]);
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

/// Decompresses a payload produced by [`compress`] or
/// `oracle/bundle-grammars.ts`.
pub(super) fn decompress(src: &[u8]) -> Option<Vec<u8>> {
    let header = src.get(..4)?;
    let expected = usize::try_from(u32::from_le_bytes([
        header[0], header[1], header[2], header[3],
    ]))
    .ok()?;
    let mut out = Vec::with_capacity(expected);
    let mut pos = 4_usize;

    while let Some(&token) = src.get(pos) {
        pos += 1;
        let mut lit_len = usize::from(token >> 4);
        if lit_len == 15 {
            lit_len = read_extra(src, &mut pos, lit_len)?;
        }
        let lit_end = pos.checked_add(lit_len)?;
        let literals = src.get(pos..lit_end)?;
        out.extend_from_slice(literals);
        pos = lit_end;

        if pos == src.len() {
            break;
        }
        let off_bytes = src.get(pos..pos.checked_add(2)?)?;
        pos += 2;
        let offset = usize::from(u16::from_le_bytes([off_bytes[0], off_bytes[1]]));
        if offset == 0 || offset > out.len() {
            return None;
        }
        let match_base = usize::from(token & 0x0f);
        let mut match_len = match_base.checked_add(4)?;
        if match_base == 15 {
            match_len = read_extra(src, &mut pos, match_len)?;
        }
        let copy_start = out.len() - offset;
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
