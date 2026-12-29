//! Resolved colours and font styles for [`Theme`](super::Theme).

use std::error::Error as StdError;
use std::fmt;
use std::fmt::{Binary, LowerHex, Octal, UpperHex};
use std::num::NonZeroU16;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};
use std::str::FromStr;

#[cfg(feature = "serde")]
use serde::de::Error;
#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Error returned when [`Color::from_str`] cannot parse a hex colour string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ParseColorError;

impl fmt::Display for ParseColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid hex colour (expected #rgb, #rgba, #rrggbb, or #rrggbbaa)")
    }
}

impl StdError for ParseColorError {}

/// An sRGB colour with alpha.
///
/// This value type stays exhaustive because its four sRGB + alpha channels are
/// fixed by definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha, 255 for opaque.
    pub a: u8,
}

impl Color {
    /// The colour a hex string names: `#rgb`, `#rgba`, `#rrggbb` or
    /// `#rrggbbaa`, in either case. `None` for anything else, which a theme
    /// treats as no colour, as VS Code does.
    ///
    /// ```
    /// use nishiki_core::Color;
    ///
    /// assert_eq!(
    ///     Color::from_hex("#f97583"),
    ///     Some(Color {
    ///         r: 0xf9,
    ///         g: 0x75,
    ///         b: 0x83,
    ///         a: 0xff
    ///     })
    /// );
    /// assert_eq!(
    ///     Color::from_hex("#0f08"),
    ///     Some(Color {
    ///         r: 0,
    ///         g: 0xff,
    ///         b: 0,
    ///         a: 0x88
    ///     })
    /// );
    /// assert_eq!(Color::from_hex("red"), None);
    /// ```
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?.as_bytes();
        let nibble = |byte: u8| {
            char::from(byte)
                .to_digit(16)
                .and_then(|value| u8::try_from(value).ok())
        };
        let short = |byte: u8| nibble(byte).map(|value| value * 17);
        let long = |hi: u8, lo: u8| Some(nibble(hi)? * 16 + nibble(lo)?);
        let [r, g, b, a] = match *digits {
            [r, g, b] => [short(r)?, short(g)?, short(b)?, 255],
            [r, g, b, a] => [short(r)?, short(g)?, short(b)?, short(a)?],
            [r0, r1, g0, g1, b0, b1] => [long(r0, r1)?, long(g0, g1)?, long(b0, b1)?, 255],
            [r0, r1, g0, g1, b0, b1, a0, a1] => {
                [long(r0, r1)?, long(g0, g1)?, long(b0, b1)?, long(a0, a1)?]
            }
            _ => return None,
        };
        Some(Self { r, g, b, a })
    }
}

impl fmt::Display for Color {
    /// `#RRGGBB`, or `#RRGGBBAA` when the colour is not opaque.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)?;
        if self.a != 255 {
            write!(f, "{:02X}", self.a)?;
        }
        Ok(())
    }
}

impl FromStr for Color {
    type Err = ParseColorError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::from_hex(text).ok_or(ParseColorError)
    }
}

/// A set of font styles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FontStyle(u8);

#[cfg(feature = "serde")]
impl Serialize for FontStyle {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.0)
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for FontStyle {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bits = u8::deserialize(deserializer)?;
        if bits & !0x0f != 0 {
            return Err(Error::custom("unknown font style bits"));
        }
        Ok(Self(bits))
    }
}

impl FontStyle {
    /// Sentinel value used internally by the highlighter's style cache for an
    /// unpopulated slot; real `FontStyle` values only ever set bits `0..4`.
    pub(crate) const UNCACHED: Self = Self(0x80);

    /// No style.
    pub const NONE: Self = Self(0);
    /// Italic.
    pub const ITALIC: Self = Self(1);
    /// Bold.
    pub const BOLD: Self = Self(2);
    /// Underline.
    pub const UNDERLINE: Self = Self(4);
    /// Strikethrough.
    pub const STRIKETHROUGH: Self = Self(8);

    /// The styles a theme's `fontStyle` names, such as `"italic bold"`;
    /// unknown words are ignored and `""` is no style.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        text.split(' ').fold(Self::NONE, |style, word| match word {
            "italic" => style | Self::ITALIC,
            "bold" => style | Self::BOLD,
            "underline" => style | Self::UNDERLINE,
            "strikethrough" => style | Self::STRIKETHROUGH,
            _ => style,
        })
    }

    /// Whether no style flags are set.
    #[inline]
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Whether every style in `other` is in `self`.
    #[inline]
    #[must_use]
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// The styles as Shiki numbers them: italic 1, bold 2, underline 4,
    /// strikethrough 8.
    #[inline]
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    #[inline]
    pub(crate) const fn is_cached(self) -> bool {
        self.0 != Self::UNCACHED.0
    }

    #[inline]
    pub(crate) const fn from_raw_bits(bits: u8) -> Self {
        Self(bits & 0x0f)
    }
}

impl BitOr for FontStyle {
    type Output = Self;

    #[inline]
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for FontStyle {
    #[inline]
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for FontStyle {
    type Output = Self;

    #[inline]
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for FontStyle {
    #[inline]
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl LowerHex for FontStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        LowerHex::fmt(&self.0, f)
    }
}

impl UpperHex for FontStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        UpperHex::fmt(&self.0, f)
    }
}

impl Octal for FontStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Octal::fmt(&self.0, f)
    }
}

impl Binary for FontStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Binary::fmt(&self.0, f)
    }
}

/// Whether a theme is meant for a light or a dark background.
///
/// This value type stays exhaustive because Shiki themes distinguish only
/// light and dark schemes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ColorScheme {
    /// A light background.
    Light,
    /// A dark background, Shiki's default when a theme names neither.
    #[default]
    Dark,
}

/// Packed 12-bit 1-based handles into [`Theme`](super::Theme)'s non-hex CSS
/// colour table (`0` means hex / none, `1..=4095` indexes `id - 1`), keeping
/// [`Style`] at 12 bytes with alignment 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct CssPair([u8; 3]);

impl CssPair {
    pub(super) const NONE: Self = Self([0; 3]);
    pub(super) const MAX_ID: u16 = 0x0fff;

    #[inline]
    pub(super) const fn foreground(self) -> Option<NonZeroU16> {
        NonZeroU16::new(u16::from_le_bytes([self.0[0], self.0[1] & 0x0f]))
    }

    #[inline]
    pub(super) const fn background(self) -> Option<NonZeroU16> {
        NonZeroU16::new(u16::from_le_bytes([
            (self.0[1] >> 4) | (self.0[2] << 4),
            self.0[2] >> 4,
        ]))
    }

    #[inline]
    pub(super) fn set_foreground(&mut self, id: Option<NonZeroU16>) {
        let [low, high] = id.map_or(0, NonZeroU16::get).to_le_bytes();
        self.0[0] = low;
        self.0[1] = (self.0[1] & 0xf0) | (high & 0x0f);
    }

    #[inline]
    pub(super) fn set_background(&mut self, id: Option<NonZeroU16>) {
        let [low, high] = id.map_or(0, NonZeroU16::get).to_le_bytes();
        self.0[1] = (self.0[1] & 0x0f) | (low << 4);
        self.0[2] = (low >> 4) | (high << 4);
    }
}

/// The style a theme gives a token.
///
/// With the `serde` feature enabled, serialization covers the sRGB
/// `foreground`, `background`, and `font` fields; theme-local non-hex CSS
/// handles are skipped because they depend on the [`Theme`](super::Theme) that
/// interned them. Serialize resolved strings through
/// [`Theme::foreground_css`](super::Theme::foreground_css) and
/// [`Theme::background_css`](super::Theme::background_css) when preserving
/// CSS colour values across processes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct Style {
    /// The text colour.
    pub foreground: Color,
    /// The background colour.
    pub background: Color,
    /// Italic, bold, underline and strikethrough.
    pub font: FontStyle,
    /// Packed 12-bit 1-based handles into [`Theme`](super::Theme)'s non-hex
    /// CSS colour table (zero when the channel came from sRGB hex).
    #[cfg_attr(feature = "serde", serde(skip))]
    css: CssPair,
}

const _: () = assert!(
    size_of::<Style>() <= 12,
    "Style must fit within 12 bytes to stay cache-compact"
);

impl Style {
    /// Sentinel value for unpopulated entries in the highlighter's style cache.
    pub(crate) const UNCACHED: Self = Self {
        foreground: Color {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        },
        background: Color {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        },
        font: FontStyle::UNCACHED,
        css: CssPair::NONE,
    };

    #[inline]
    pub(crate) const fn is_cached(self) -> bool {
        self.font.is_cached()
    }
    /// Creates a style from explicit foreground, background, and font flags.
    #[inline]
    #[must_use]
    pub const fn new(foreground: Color, background: Color, font: FontStyle) -> Self {
        Self {
            foreground,
            background,
            font,
            css: CssPair::NONE,
        }
    }

    /// Whether this style carries a non-hex CSS foreground colour resolved via
    /// [`Theme::foreground_css`](super::Theme::foreground_css).
    #[inline]
    #[must_use]
    pub const fn has_css_foreground(self) -> bool {
        self.css.foreground().is_some()
    }

    /// Whether this style carries a non-hex CSS background colour resolved via
    /// [`Theme::background_css`](super::Theme::background_css).
    #[inline]
    #[must_use]
    pub const fn has_css_background(self) -> bool {
        self.css.background().is_some()
    }

    /// This style with the background of `source`, its CSS colour included.
    ///
    /// A renderer that draws no token backgrounds passes the theme defaults.
    #[inline]
    #[must_use]
    pub fn with_background_of(mut self, source: Self) -> Self {
        self.background = source.background;
        self.css.set_background(source.css.background());
        self
    }

    #[inline]
    pub(super) const fn foreground_css_id(self) -> Option<NonZeroU16> {
        self.css.foreground()
    }

    #[inline]
    pub(super) const fn background_css_id(self) -> Option<NonZeroU16> {
        self.css.background()
    }

    #[inline]
    pub(crate) const fn raw_css_bytes(self) -> [u8; 3] {
        self.css.0
    }

    #[inline]
    pub(super) fn set_foreground_hex(&mut self, color: Color) {
        self.foreground = color;
        self.css.set_foreground(None);
    }

    #[inline]
    pub(super) fn set_background_hex(&mut self, color: Color) {
        self.background = color;
        self.css.set_background(None);
    }

    #[inline]
    pub(super) fn set_foreground_css(&mut self, id: NonZeroU16) {
        self.css.set_foreground(Some(id));
    }

    #[inline]
    pub(super) fn set_background_css(&mut self, id: NonZeroU16) {
        self.css.set_background(Some(id));
    }
}
