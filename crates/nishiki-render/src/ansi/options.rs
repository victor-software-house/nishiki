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

/// Configuration for [`AnsiRenderer`](super::AnsiRenderer).
///
/// Construct with [`AnsiOptions::new`] or [`AnsiOptions::builder`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct AnsiOptions {
    /// Terminal colour depth (`Ansi16`, `Ansi256`, or `TrueColor`).
    pub color_depth: ColorDepth,
    /// How ANSI background colours and line fills are emitted.
    pub background: AnsiBackground,
    /// Wrap whole-document renders in DEC 2026 synchronized update framing
    /// (`\x1b[?2026h` ... `\x1b[?2026l`).
    pub sync_frame: bool,
    /// Visually dim unstable tail bytes of
    /// [`Freshness::Provisional`](nishiki_core::Freshness::Provisional): blends
    /// toward the background in [`ColorDepth::TrueColor`] or emits SGR faint
    /// (`\x1b[2m`) in 16- and 256-colour modes.
    pub dim_provisional: bool,
    /// Append `\x1b[0m` at line end whenever any SGR attribute is active.
    pub reset_at_eol: bool,
}

impl Default for AnsiOptions {
    fn default() -> Self {
        Self::new()
    }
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
            sync_frame: false,
            dim_provisional: true,
            reset_at_eol: true,
        }
    }

    /// Creates an [`AnsiOptionsBuilder`] initialized with [`AnsiOptions::new`].
    #[inline]
    #[must_use]
    pub const fn builder() -> AnsiOptionsBuilder {
        AnsiOptionsBuilder { inner: Self::new() }
    }

    /// Converts these options back into a builder for incremental changes.
    #[inline]
    #[must_use]
    pub const fn to_builder(self) -> AnsiOptionsBuilder {
        AnsiOptionsBuilder { inner: self }
    }
}

/// Builder for [`AnsiOptions`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct AnsiOptionsBuilder {
    inner: AnsiOptions,
}

impl AnsiOptionsBuilder {
    /// Sets [`AnsiOptions::color_depth`].
    #[inline]
    #[must_use]
    pub const fn color_depth(mut self, depth: ColorDepth) -> Self {
        self.inner.color_depth = depth;
        self
    }

    /// Sets [`AnsiOptions::background`].
    #[inline]
    #[must_use]
    pub const fn background(mut self, background: AnsiBackground) -> Self {
        self.inner.background = background;
        self
    }

    /// Sets [`AnsiOptions::sync_frame`].
    #[inline]
    #[must_use]
    pub const fn sync_frame(mut self, enabled: bool) -> Self {
        self.inner.sync_frame = enabled;
        self
    }

    /// Sets [`AnsiOptions::dim_provisional`].
    #[inline]
    #[must_use]
    pub const fn dim_provisional(mut self, enabled: bool) -> Self {
        self.inner.dim_provisional = enabled;
        self
    }

    /// Sets [`AnsiOptions::reset_at_eol`].
    #[inline]
    #[must_use]
    pub const fn reset_at_eol(mut self, enabled: bool) -> Self {
        self.inner.reset_at_eol = enabled;
        self
    }

    /// Finalizes the [`AnsiOptions`].
    #[inline]
    #[must_use]
    pub const fn build(self) -> AnsiOptions {
        self.inner
    }
}
