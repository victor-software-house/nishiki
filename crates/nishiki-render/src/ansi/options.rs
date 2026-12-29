//! Options and builder for [`AnsiRenderer`](super::AnsiRenderer).

/// Terminal colour capability targeted by
/// [`AnsiRenderer`](super::AnsiRenderer).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ColorDepth {
    /// Standard 16 ANSI colours (`30..=37`, `90..=97`, `40..=47`, `100..=107`).
    Ansi16,
    /// xterm 256-colour palette (`38;5;<n>`, `48;5;<n>`).
    Ansi256,
    /// 24-bit RGB truecolor (`38;2;<r>;<g>;<b>`, `48;2;<r>;<g>;<b>`).
    #[default]
    TrueColor,
}

/// How [`AnsiRenderer`](super::AnsiRenderer) emits ANSI background colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AnsiBackground {
    /// Emit no ANSI background sequences so the terminal's background shows
    /// through.
    #[default]
    None,
    /// Emit ANSI background colours only when a token sets a background that
    /// differs from the theme's editor background.
    Token,
    /// Emit the theme's editor background and append `\x1b[K` before each line
    /// ending so background colour fills to the right margin of the terminal.
    FillLine,
}

/// Whether whole-document renders wrap output in `DEC 2026` synchronized
/// update framing (`\x1b[?2026h` ... `\x1b[?2026l`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SyncFrame {
    /// Emit no synchronized update framing.
    #[default]
    None,
    /// Wrap whole-document renders in `DEC 2026` synchronized output frames.
    Dec2026,
}

/// How [`AnsiRenderer`](super::AnsiRenderer) styles unstable tail bytes of
/// [`Freshness::Provisional`](nishiki_core::Freshness::Provisional).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ProvisionalStyle {
    /// Render provisional bytes identically to stable bytes.
    Plain,
    /// Visually dim provisional bytes: blends toward the background in
    /// [`ColorDepth::TrueColor`] or emits SGR faint (`\x1b[2m`) in 16- and
    /// 256-colour modes.
    #[default]
    Dim,
}

/// Whether [`AnsiRenderer`](super::AnsiRenderer) appends `\x1b[0m` at line end
/// whenever any SGR attribute is active.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LineEndReset {
    /// Keep active SGR state across line endings and emit one reset at stream
    /// end.
    Keep,
    /// Append `\x1b[0m` at line end whenever any SGR attribute is active.
    #[default]
    Reset,
}

/// Configuration for [`AnsiRenderer`](super::AnsiRenderer).
///
/// Construct with [`AnsiOptions::new`], [`AnsiOptions::builder`], or consuming
/// `with_*` methods.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, bok::Builder, bok::With)]
#[bok(
    builder(const, default, overwritable, exact, no_setter_prefix),
    with(const, exact)
)]
#[non_exhaustive]
pub struct AnsiOptions {
    /// Terminal colour depth (`Ansi16`, `Ansi256`, or `TrueColor`).
    #[bok(default = ColorDepth::TrueColor)]
    pub color_depth: ColorDepth,
    /// How ANSI background colours and line fills are emitted.
    #[bok(default = AnsiBackground::None)]
    pub background: AnsiBackground,
    /// Whether whole-document renders wrap output in `DEC 2026` synchronized
    /// update framing.
    #[bok(default = SyncFrame::None)]
    pub sync_frame: SyncFrame,
    /// How unstable tail bytes of
    /// [`Freshness::Provisional`](nishiki_core::Freshness::Provisional) are
    /// styled.
    #[bok(default = ProvisionalStyle::Dim)]
    pub provisional: ProvisionalStyle,
    /// Whether `\x1b[0m` is appended at line end whenever any SGR attribute is
    /// active.
    #[bok(default = LineEndReset::Reset)]
    pub line_end_reset: LineEndReset,
}

impl AnsiOptions {
    /// Creates default ANSI rendering options (`TrueColor`, delta SGR,
    /// provisional dimming on, reset at line end on).
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            color_depth: ColorDepth::TrueColor,
            background: AnsiBackground::None,
            sync_frame: SyncFrame::None,
            provisional: ProvisionalStyle::Dim,
            line_end_reset: LineEndReset::Reset,
        }
    }
}
