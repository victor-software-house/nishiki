//! Resolved colours and font styles for [`Theme`](super::Theme).

use std::num::NonZeroU16;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};
use std::str::FromStr;
use std::{error, fmt};

#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize, de};

/// Error returned when [`Color::from_str`] cannot parse a hex colour string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ParseColorError;

impl fmt::Display for ParseColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid hex colour (expected #rgb, #rgba, #rrggbb, or #rrggbbaa)")
    }
}

impl error::Error for ParseColorError {}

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
    pub fn from_hex(text: &str) -> Option<Color> {
        let digits = text.strip_prefix('#')?.as_bytes();
        let nibble = |byte: u8| {
            char::from(byte)
                .to_digit(16)
                .and_then(|value| u8::try_from(value).ok())
        };
        let short = |index: usize| nibble(digits[index]).map(|value| value * 17);
        let long = |index: usize| Some(nibble(digits[index])? * 16 + nibble(digits[index + 1])?);
        let [r, g, b, a] = match digits.len() {
            3 => [short(0)?, short(1)?, short(2)?, 255],
            4 => [short(0)?, short(1)?, short(2)?, short(3)?],
            6 => [long(0)?, long(2)?, long(4)?, 255],
            8 => [long(0)?, long(2)?, long(4)?, long(6)?],
            _ => return None,
        };
        Some(Color { r, g, b, a })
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
        Color::from_hex(text).ok_or(ParseColorError)
    }
}

/// A set of font styles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct FontStyle(u8);

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for FontStyle {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bits = u8::deserialize(deserializer)?;
        if bits & !0x0f != 0 {
            return Err(de::Error::custom("unknown font style bits"));
        }
        Ok(FontStyle(bits))
    }
}

impl FontStyle {
    /// No style.
    pub const NONE: FontStyle = FontStyle(0);
    /// Italic.
    pub const ITALIC: FontStyle = FontStyle(1);
    /// Bold.
    pub const BOLD: FontStyle = FontStyle(2);
    /// Underline.
    pub const UNDERLINE: FontStyle = FontStyle(4);
    /// Strikethrough.
    pub const STRIKETHROUGH: FontStyle = FontStyle(8);

    /// The styles a theme's `fontStyle` names, such as `"italic bold"`;
    /// unknown words are ignored and `""` is no style.
    #[must_use]
    pub fn parse(text: &str) -> FontStyle {
        text.split(' ')
            .fold(FontStyle::NONE, |style, word| match word {
                "italic" => style | FontStyle::ITALIC,
                "bold" => style | FontStyle::BOLD,
                "underline" => style | FontStyle::UNDERLINE,
                "strikethrough" => style | FontStyle::STRIKETHROUGH,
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
    pub fn contains(self, other: FontStyle) -> bool {
        self.0 & other.0 == other.0
    }

    /// The styles as Shiki numbers them: italic 1, bold 2, underline 4,
    /// strikethrough 8.
    #[inline]
    #[must_use]
    pub fn bits(self) -> u8 {
        self.0
    }
}

impl BitOr for FontStyle {
    type Output = FontStyle;

    #[inline]
    fn bitor(self, other: FontStyle) -> FontStyle {
        FontStyle(self.0 | other.0)
    }
}

impl BitOrAssign for FontStyle {
    #[inline]
    fn bitor_assign(&mut self, other: FontStyle) {
        self.0 |= other.0;
    }
}

impl BitAnd for FontStyle {
    type Output = FontStyle;

    #[inline]
    fn bitand(self, other: FontStyle) -> FontStyle {
        FontStyle(self.0 & other.0)
    }
}

impl BitAndAssign for FontStyle {
    #[inline]
    fn bitand_assign(&mut self, other: FontStyle) {
        self.0 &= other.0;
    }
}

impl fmt::LowerHex for FontStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::LowerHex::fmt(&self.0, f)
    }
}

impl fmt::UpperHex for FontStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::UpperHex::fmt(&self.0, f)
    }
}

impl fmt::Octal for FontStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Octal::fmt(&self.0, f)
    }
}

impl fmt::Binary for FontStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Binary::fmt(&self.0, f)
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

/// The style a theme gives a token.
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
    /// Interned index (+1) into [`Theme`](super::Theme)'s non-hex CSS colour
    /// table for foreground, or `None` when the foreground is an sRGB hex
    /// colour.
    #[cfg_attr(feature = "serde", serde(skip))]
    foreground_css: Option<NonZeroU16>,
    /// Interned index (+1) into [`Theme`](super::Theme)'s non-hex CSS colour
    /// table for background, or `None` when the background is an sRGB hex
    /// colour.
    #[cfg_attr(feature = "serde", serde(skip))]
    background_css: Option<NonZeroU16>,
}

const _: () = assert!(size_of::<Style>() <= 16);

impl Style {
    /// Creates a style from explicit foreground, background, and font flags.
    #[inline]
    #[must_use]
    pub const fn new(foreground: Color, background: Color, font: FontStyle) -> Self {
        Self {
            foreground,
            background,
            font,
            foreground_css: None,
            background_css: None,
        }
    }

    /// Whether this style carries a non-hex CSS foreground colour resolved via
    /// [`Theme::foreground_css`](super::Theme::foreground_css).
    #[inline]
    #[must_use]
    pub const fn has_css_foreground(self) -> bool {
        self.foreground_css.is_some()
    }

    /// Whether this style carries a non-hex CSS background colour resolved via
    /// [`Theme::background_css`](super::Theme::background_css).
    #[inline]
    #[must_use]
    pub const fn has_css_background(self) -> bool {
        self.background_css.is_some()
    }

    #[inline]
    pub(super) const fn foreground_css_id(self) -> Option<NonZeroU16> {
        self.foreground_css
    }

    #[inline]
    pub(super) const fn background_css_id(self) -> Option<NonZeroU16> {
        self.background_css
    }

    #[inline]
    pub(super) fn set_foreground_hex(&mut self, color: Color) {
        self.foreground = color;
        self.foreground_css = None;
    }

    #[inline]
    pub(super) fn set_background_hex(&mut self, color: Color) {
        self.background = color;
        self.background_css = None;
    }

    #[inline]
    pub(super) fn set_foreground_css(&mut self, id: NonZeroU16) {
        self.foreground_css = Some(id);
    }

    #[inline]
    pub(super) fn set_background_css(&mut self, id: NonZeroU16) {
        self.background_css = Some(id);
    }
}
