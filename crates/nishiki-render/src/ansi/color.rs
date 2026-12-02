//! Integer sRGB-to-ANSI16/256 quantization, provisional blending, and
//! allocation-free SGR delta formatting.

use nishiki_core::{Color, FontStyle};

use super::ColorDepth;

/// Standard 16 ANSI colours in `(r, g, b)` order: normal 0..8, bright 8..16.
const ANSI16_RGB: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (128, 0, 0),
    (0, 128, 0),
    (128, 128, 0),
    (0, 0, 128),
    (128, 0, 128),
    (0, 128, 128),
    (192, 192, 192),
    (128, 128, 128),
    (255, 0, 0),
    (0, 255, 0),
    (255, 255, 0),
    (0, 0, 255),
    (255, 0, 255),
    (0, 255, 255),
    (255, 255, 255),
];

const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

#[inline]
fn dist_sq(a: (u8, u8, u8), b: (u8, u8, u8)) -> u32 {
    let dr = u32::from(a.0.abs_diff(b.0));
    let dg = u32::from(a.1.abs_diff(b.1));
    let db = u32::from(a.2.abs_diff(b.2));
    dr * dr + dg * dg + db * db
}

/// Maps an sRGB [`Color`] to the nearest 16-colour ANSI palette index
/// (`0..16`).
#[must_use]
pub(super) fn to_ansi16(color: Color) -> u8 {
    let rgb = (color.r, color.g, color.b);
    let mut best_idx = 0_u8;
    let mut best_dist = u32::MAX;
    for (idx, &entry) in ANSI16_RGB.iter().enumerate() {
        let d = dist_sq(rgb, entry);
        if d < best_dist {
            best_dist = d;
            best_idx = u8::try_from(idx).unwrap_or(0);
        }
    }
    best_idx
}

#[inline]
fn nearest_cube(channel: u8) -> u8 {
    let mut best = 0_u8;
    let mut best_diff = 255_u8;
    for (idx, &level) in CUBE_LEVELS.iter().enumerate() {
        let diff = channel.abs_diff(level);
        if diff < best_diff {
            best_diff = diff;
            best = u8::try_from(idx).unwrap_or(0);
        }
    }
    best
}

/// Maps an sRGB [`Color`] to the nearest xterm 256-colour palette index
/// (`16..=255`), comparing the 6x6x6 colour cube against the 24-step greyscale
/// ramp.
#[must_use]
pub(super) fn to_ansi256(color: Color) -> u8 {
    let rgb = (color.r, color.g, color.b);
    let cr = nearest_cube(color.r);
    let cg = nearest_cube(color.g);
    let cb = nearest_cube(color.b);
    let cube_idx = 16 + 36 * cr + 6 * cg + cb;
    let cube_rgb = (
        CUBE_LEVELS[usize::from(cr)],
        CUBE_LEVELS[usize::from(cg)],
        CUBE_LEVELS[usize::from(cb)],
    );
    let cube_dist = dist_sq(rgb, cube_rgb);

    // 24-step greyscale ramp: levels 8, 18, ..., 238 at indices 232..=255.
    let avg = (u16::from(color.r) + u16::from(color.g) + u16::from(color.b)) / 3;
    let grey_step = if avg < 8 {
        0_u8
    } else if avg > 238 {
        23_u8
    } else {
        u8::try_from((avg - 8 + 5) / 10).unwrap_or(23).min(23)
    };
    let grey_val = 8 + grey_step * 10;
    let grey_dist = dist_sq(rgb, (grey_val, grey_val, grey_val));

    if grey_dist < cube_dist {
        232 + grey_step
    } else {
        cube_idx
    }
}

/// Blends `fg` 50% toward `bg` for provisional streaming tails in truecolor.
#[inline]
#[must_use]
pub(super) fn blend_toward_bg(fg: Color, bg: Color) -> Color {
    Color {
        r: u8::try_from((u16::from(fg.r) + u16::from(bg.r)) / 2).unwrap_or(fg.r),
        g: u8::try_from((u16::from(fg.g) + u16::from(bg.g)) / 2).unwrap_or(fg.g),
        b: u8::try_from((u16::from(fg.b) + u16::from(bg.b)) / 2).unwrap_or(fg.b),
        a: fg.a,
    }
}

/// Quantized colour representation stored in the active SGR state tracker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum TermColor {
    Ansi16(u8),
    Ansi256(u8),
    Rgb(u8, u8, u8),
}

impl TermColor {
    #[inline]
    pub(super) fn from_srgb(color: Color, depth: ColorDepth) -> Self {
        match depth {
            ColorDepth::Ansi16 => Self::Ansi16(to_ansi16(color)),
            ColorDepth::Ansi256 => Self::Ansi256(to_ansi256(color)),
            ColorDepth::TrueColor => Self::Rgb(color.r, color.g, color.b),
        }
    }
}

/// Active terminal SGR attributes tracked across consecutive runs on one line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ActiveSgr {
    pub(super) fg: Option<TermColor>,
    pub(super) bg: Option<TermColor>,
    pub(super) font: FontStyle,
    pub(super) faint: bool,
}

impl ActiveSgr {
    pub(super) const fn default_const() -> Self {
        Self {
            fg: None,
            bg: None,
            font: FontStyle::NONE,
            faint: false,
        }
    }

    #[inline]
    pub(super) const fn is_active(self) -> bool {
        self.fg.is_some() || self.bg.is_some() || !self.font.is_empty() || self.faint
    }
}

/// Appends decimal `value` (`0..=255`) into `out` without allocating.
#[inline]
fn push_u8(value: u8, out: &mut String) {
    let mut buf = [0_u8; 3];
    let len = if value >= 100 {
        buf[0] = b'0' + value / 100;
        buf[1] = b'0' + (value / 10) % 10;
        buf[2] = b'0' + value % 10;
        3
    } else if value >= 10 {
        buf[0] = b'0' + value / 10;
        buf[1] = b'0' + value % 10;
        2
    } else {
        buf[0] = b'0' + value;
        1
    };
    if let Ok(text) = str::from_utf8(&buf[..len]) {
        out.push_str(text);
    }
}

#[inline]
fn push_fg_params(color: TermColor, out: &mut String) {
    match color {
        TermColor::Ansi16(idx) => {
            let code = if idx < 8 { 30 + idx } else { 90 + (idx - 8) };
            push_u8(code, out);
        }
        TermColor::Ansi256(idx) => {
            out.push_str("38;5;");
            push_u8(idx, out);
        }
        TermColor::Rgb(r, g, b) => {
            out.push_str("38;2;");
            push_u8(r, out);
            out.push(';');
            push_u8(g, out);
            out.push(';');
            push_u8(b, out);
        }
    }
}

#[inline]
fn push_bg_params(color: TermColor, out: &mut String) {
    match color {
        TermColor::Ansi16(idx) => {
            let code = if idx < 8 { 40 + idx } else { 100 + (idx - 8) };
            push_u8(code, out);
        }
        TermColor::Ansi256(idx) => {
            out.push_str("48;5;");
            push_u8(idx, out);
        }
        TermColor::Rgb(r, g, b) => {
            out.push_str("48;2;");
            push_u8(r, out);
            out.push(';');
            push_u8(g, out);
            out.push(';');
            push_u8(b, out);
        }
    }
}

/// Emits the minimal SGR escape sequence transitioning `current` to `target`
/// and updates `*current = target`.
pub(super) fn push_sgr_transition(current: &mut ActiveSgr, target: ActiveSgr, out: &mut String) {
    if *current == target {
        return;
    }
    if !target.is_active() {
        out.push_str("\x1b[0m");
        *current = target;
        return;
    }

    let mut started = false;
    let open = |started: &mut bool, dst: &mut String| {
        if *started {
            dst.push(';');
        } else {
            dst.push_str("\x1b[");
            *started = true;
        }
    };

    // Bold (1) and faint (2) share SGR off code 22.
    let cur_bold = current.font.contains(FontStyle::BOLD);
    let tgt_bold = target.font.contains(FontStyle::BOLD);
    let turn_off_22 = (cur_bold && !tgt_bold) || (current.faint && !target.faint);
    if turn_off_22 {
        open(&mut started, out);
        out.push_str("22");
    }
    if tgt_bold && (!cur_bold || turn_off_22) {
        open(&mut started, out);
        out.push('1');
    }
    if target.faint && (!current.faint || turn_off_22) {
        open(&mut started, out);
        out.push('2');
    }

    let cur_italic = current.font.contains(FontStyle::ITALIC);
    let tgt_italic = target.font.contains(FontStyle::ITALIC);
    if cur_italic != tgt_italic {
        open(&mut started, out);
        out.push_str(if tgt_italic { "3" } else { "23" });
    }

    let cur_ul = current.font.contains(FontStyle::UNDERLINE);
    let tgt_ul = target.font.contains(FontStyle::UNDERLINE);
    if cur_ul != tgt_ul {
        open(&mut started, out);
        out.push_str(if tgt_ul { "4" } else { "24" });
    }

    let cur_strike = current.font.contains(FontStyle::STRIKETHROUGH);
    let tgt_strike = target.font.contains(FontStyle::STRIKETHROUGH);
    if cur_strike != tgt_strike {
        open(&mut started, out);
        out.push_str(if tgt_strike { "9" } else { "29" });
    }

    if current.fg != target.fg {
        open(&mut started, out);
        match target.fg {
            Some(color) => push_fg_params(color, out),
            None => out.push_str("39"),
        }
    }

    if current.bg != target.bg {
        open(&mut started, out);
        match target.bg {
            Some(color) => push_bg_params(color, out),
            None => out.push_str("49"),
        }
    }

    if started {
        out.push('m');
    }
    *current = target;
}
