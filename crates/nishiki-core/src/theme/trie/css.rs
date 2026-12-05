//! Non-hex CSS colour validation, interning, and rule application for theme
//! tries.

use std::num::NonZeroU16;

use super::Found;
use crate::theme::style::CssPair;
use crate::theme::{Color, Style};

/// Interns distinct non-hex CSS colour strings (such as `var(--...)` or
/// `color(display-p3 ...)`) for a single [`Theme`](crate::Theme).
///
/// Hex-only themes leave this empty and allocate nothing. Reusing the same
/// `Found<'a>` map type (`HashMap<(usize, &'a str), usize>`) already compiled
/// for [`Trie::build`](super::Trie::build) keeps lookups O(1) and hash-flood
/// safe without adding a second `HashMap` monomorphization to minimal builds.
pub(super) struct CssInterner<'a, 'b> {
    list: Vec<Box<str>>,
    by_text: &'b mut Found<'a>,
}

impl<'a, 'b> CssInterner<'a, 'b> {
    pub(super) fn new(by_text: &'b mut Found<'a>) -> Self {
        Self {
            list: Vec::new(),
            by_text,
        }
    }

    #[cold]
    #[inline(never)]
    pub(super) fn intern(&mut self, text: &'a str) -> Option<NonZeroU16> {
        if let Some(&id) = self.by_text.get(&(0, text)) {
            return u16::try_from(id).ok().and_then(NonZeroU16::new);
        }
        let next = self.list.len().checked_add(1)?;
        let next_u16 = u16::try_from(next).ok()?;
        if next_u16 > CssPair::MAX_ID {
            return None;
        }
        let id = NonZeroU16::new(next_u16)?;
        self.list.push(text.into());
        self.by_text.insert((0, text), next);
        Some(id)
    }

    pub(super) fn finish(self) -> Vec<Box<str>> {
        self.list
    }
}

/// A colour specified by a theme rule: either a parsed sRGB hex [`Color`] or
/// an interned 1-based non-hex CSS handle (stored as little-endian `[u8; 2]`
/// with alignment 1 so `Option<RuleColor>` stays 5 bytes, matching
/// `Option<Color>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::theme) enum RuleColor {
    Hex(Color),
    Css([u8; 2]),
}

const _: () = assert!(
    size_of::<Option<RuleColor>>() == 5,
    "Option<RuleColor> must stay 5 bytes via niche optimization"
);

/// Foreground and background colours parsed from one theme rule.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::theme) struct RuleColors {
    pub(in crate::theme) foreground: Option<RuleColor>,
    pub(in crate::theme) background: Option<RuleColor>,
}

/// CSS colour, variable, and math functions permitted inside non-hex theme
/// values (outermost and nested), separated by null bytes to avoid pointer
/// tables in `.data.rel.ro`.
const ALLOWED_CSS_FUNCTIONS: [&[u8]; 2] = [
    b"var\0rgb\0rgba\0hsl\0hsla\0hwb\0lab\0lch\0oklab\0oklch",
    b"color\0color-mix\0light-dark\0calc\0min\0max\0clamp",
];

#[inline(never)]
fn is_allowed_css_fn(name: &[u8]) -> bool {
    for group in ALLOWED_CSS_FUNCTIONS {
        let mut start = 0;
        for (index, &byte) in group.iter().enumerate() {
            if byte == 0 {
                if group
                    .get(start..index)
                    .is_some_and(|item| name.eq_ignore_ascii_case(item))
                {
                    return true;
                }
                start = index + 1;
            }
        }
        if group
            .get(start..)
            .is_some_and(|item| name.eq_ignore_ascii_case(item))
        {
            return true;
        }
    }
    false
}

/// Returns the identifier immediately preceding `(` in `prefix` (after trimming
/// trailing ASCII whitespace), or `None` when `(` starts a grouping expression.
fn trailing_css_fn(prefix: &[u8]) -> Option<&[u8]> {
    let mut end = prefix.len();
    while end > 0 && prefix.get(end - 1).is_some_and(u8::is_ascii_whitespace) {
        end -= 1;
    }
    let mut start = end;
    while start > 0
        && prefix
            .get(start - 1)
            .is_some_and(|&b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        start -= 1;
    }
    (start < end).then(|| prefix.get(start..end).unwrap_or_default())
}

/// Maximum accepted byte length of a non-hex CSS colour string.
const MAX_CSS_COLOR_LEN: usize = 256;

/// Whether `text` is a supported non-hex CSS colour value: an allowlisted CSS
/// colour/variable/math function (`var(--...)`, `color(display-p3 ...)`,
/// `oklch(...)`, `rgb(...)`, `color-mix(...)`, `light-dark(...)`, etc.) or a
/// CSS colour keyword (`transparent`, `currentColor`).
///
/// Rejects values over [`MAX_CSS_COLOR_LEN`] bytes, non-allowlisted functions
/// such as `url(...)`, `expression(...)`, or `attr(...)` (top-level or
/// nested), CSS/HTML injection delimiters, comment markers, control
/// characters, and unbalanced or trailing tokens outside the outermost
/// parentheses.
fn is_css_color(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() > MAX_CSS_COLOR_LEN {
        return false;
    }
    if bytes.eq_ignore_ascii_case(b"transparent") || bytes.eq_ignore_ascii_case(b"currentcolor") {
        return true;
    }
    let mut depth = 0_u32;
    let mut seen_open = false;
    let mut prev = 0_u8;
    for (index, &byte) in bytes.iter().enumerate() {
        match byte {
            b'(' => {
                let prefix = bytes.get(..index).unwrap_or_default();
                if !seen_open {
                    if !is_allowed_css_fn(prefix) {
                        return false;
                    }
                    seen_open = true;
                } else if let Some(ident) = trailing_css_fn(prefix)
                    && !is_allowed_css_fn(ident)
                {
                    return false;
                }
                depth += 1;
            }
            b')' => {
                let Some(next) = depth.checked_sub(1) else {
                    return false;
                };
                depth = next;
                if depth == 0 && index + 1 != bytes.len() {
                    return false;
                }
            }
            b';' | b':' | b'{' | b'}' | b'<' | b'>' | b'"' | b'\'' | b'\\' | b'`' | b'&' => {
                return false;
            }
            b if b.is_ascii_control() => return false,
            b'*' | b'/' if prev == b'/' => return false,
            _ => {}
        }
        prev = byte;
    }
    seen_open && depth == 0
}

/// Parses one theme colour string as either an sRGB hex [`Color`] or an
/// interned non-hex CSS colour string.
///
/// Malformed `#...` strings, blank strings, unsafe injection payloads, and
/// unrecognised bare words such as `"foo"`, `"none"`, or CSS named colours
/// (`"red"`) produce `None` so inherited parent colours stay intact.
#[inline(never)]
pub(super) fn parse_color<'a>(text: &'a str, css: &mut CssInterner<'a, '_>) -> Option<RuleColor> {
    if let Some(color) = Color::from_hex(text) {
        return Some(RuleColor::Hex(color));
    }
    let trimmed = text.trim();
    if !is_css_color(trimmed) {
        return None;
    }
    css.intern(trimmed)
        .map(|id| RuleColor::Css(id.get().to_le_bytes()))
}

#[cold]
#[inline(never)]
pub(super) fn apply_rule_colors(colors: &RuleColors, style: &mut Style) {
    match colors.foreground {
        Some(RuleColor::Hex(color)) => style.set_foreground_hex(color),
        Some(RuleColor::Css(bytes)) => {
            if let Some(id) = NonZeroU16::new(u16::from_le_bytes(bytes)) {
                style.set_foreground_css(id);
            }
        }
        None => {}
    }
    match colors.background {
        Some(RuleColor::Hex(color)) => style.set_background_hex(color),
        Some(RuleColor::Css(bytes)) => {
            if let Some(id) = NonZeroU16::new(u16::from_le_bytes(bytes)) {
                style.set_background_css(id);
            }
        }
        None => {}
    }
}
