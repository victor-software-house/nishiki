//! O(1) ANSI SGR cell state tracking and recolor-flicker diagnostics for
//! `stream-sim`.

use nishiki::Freshness;

/// Compact O(1) parsed SGR state per visible cell, avoiding string growth
/// under delta-minimized ANSI output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SgrState {
    fg: u32,
    bg: u32,
    attrs: u8,
}

impl SgrState {
    /// Applies one semicolon-separated CSI `m` parameter string.
    pub fn apply(&mut self, params: &str) {
        if params.is_empty() || params == "0" {
            *self = Self::default();
            return;
        }
        let mut iter = params.split(';').filter_map(|p| p.parse::<u32>().ok());
        while let Some(code) = iter.next() {
            match code {
                0 => *self = Self::default(),
                1 => self.attrs |= 1,
                2 => self.attrs |= 2,
                3 => self.attrs |= 4,
                4 => self.attrs |= 8,
                9 => self.attrs |= 16,
                22 => self.attrs &= !(1 | 2),
                23 => self.attrs &= !4,
                24 => self.attrs &= !8,
                29 => self.attrs &= !16,
                30..=37 | 90..=97 => self.fg = code,
                39 => self.fg = 0,
                40..=47 | 100..=107 => self.bg = code,
                49 => self.bg = 0,
                38 => self.fg = parse_ext_color(&mut iter),
                48 => self.bg = parse_ext_color(&mut iter),
                _ => {}
            }
        }
    }
}

fn parse_ext_color(iter: &mut impl Iterator<Item = u32>) -> u32 {
    match iter.next() {
        Some(5) => 0x0100_0000 | iter.next().unwrap_or(0),
        Some(2) => {
            let r = iter.next().unwrap_or(0) & 0xff;
            let g = iter.next().unwrap_or(0) & 0xff;
            let b = iter.next().unwrap_or(0) & 0xff;
            0x0200_0000 | (r << 16) | (g << 8) | b
        }
        _ => 0,
    }
}

/// Concrete diagnostic describing committed cells that changed color on one
/// line during incremental streaming.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlickerEvent {
    /// Stability mode label (`"fast"`, `"balanced"`, `"zero-flicker"`).
    pub side: &'static str,
    /// 1-based chunk index where the recolor occurred.
    pub chunk: usize,
    /// 1-based line number in the document.
    pub line: usize,
    /// Number of committed non-whitespace cells that changed SGR styling.
    pub cells: usize,
    /// Up to 24 characters that changed color.
    pub text: String,
    /// Trimmed preview of the line (up to 72 characters).
    pub preview: String,
}

/// Extracts `(char, SgrState)` for each visible non-whitespace character in an
/// ANSI line in O(n) time so consecutive frames can detect recolor flickers.
#[must_use]
pub fn styled_cells(ansi_line: &str) -> Vec<(char, SgrState)> {
    let mut cells = Vec::new();
    let mut state = SgrState::default();
    let mut chars = ansi_line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            let _ = chars.next();
            let mut params = String::new();
            for seq in chars.by_ref() {
                if seq.is_ascii_alphabetic() {
                    if seq == 'm' {
                        state.apply(&params);
                    }
                    break;
                }
                params.push(seq);
            }
            continue;
        }
        if !ch.is_whitespace() {
            cells.push((ch, state));
        }
    }
    cells
}

/// Counts committed non-whitespace cells in `line_text` up to its `freshness`
/// stability boundary so provisional tail dimming is not miscounted as flicker.
#[must_use]
pub fn committed_cell_count(line_text: &str, freshness: Freshness) -> usize {
    let limit = if let Freshness::Provisional { stable } = freshness {
        stable.min(line_text.len())
    } else {
        line_text.len()
    };
    line_text
        .get(..limit)
        .unwrap_or(line_text)
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .count()
}

/// Counts non-whitespace cells that kept the same character in `next` but
/// changed committed ANSI styling compared to `prev`, returning `(count,
/// sample)`.
#[must_use]
pub fn diff_flickers(prev: &[(char, SgrState)], next: &[(char, SgrState)]) -> (usize, String) {
    let mut count = 0usize;
    let mut sample = String::new();
    for ((pc, ps), (nc, ns)) in prev.iter().zip(next) {
        if pc == nc && ps != ns {
            count += 1;
            if sample.chars().count() < 24 {
                sample.push(*nc);
            }
        }
    }
    (count, sample)
}

/// Truncates `text` to at most `max_chars` trimmed display characters.
#[must_use]
pub fn line_preview(text: &str, max_chars: usize) -> String {
    text.trim().chars().take(max_chars).collect()
}
