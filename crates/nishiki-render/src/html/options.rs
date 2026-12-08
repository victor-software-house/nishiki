//! Options and builder for [`HtmlRenderer`](super::HtmlRenderer).

/// Outer container elements emitted around rendered HTML lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HtmlWrapper {
    /// Wrap output in `<pre ...><code ...>...</code></pre>`.
    #[default]
    Pre,
    /// Wrap output in `<code ...>...</code>`.
    Code,
    /// Emit bare line / token markup with no outer `<pre>` or `<code>` element.
    None,
}

/// How [`HtmlRenderer`](super::HtmlRenderer) encodes token colours and font
/// styles on emitted `<span>` elements.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HtmlStyleMode {
    /// Emit inline `style="color:...;font-weight:bold"` attributes.
    #[default]
    Inline,
    /// Emit class names (`<prefix><id>` or `<prefix>d<id>`) resolved by
    /// [`HtmlRenderer::render_css`](super::HtmlRenderer::render_css) or
    /// [`HtmlRenderer::render_dual_css`](super::HtmlRenderer::render_dual_css).
    Classes,
    /// Emit inline CSS-variable references resolved by
    /// [`HtmlRenderer::render_css_vars`](super::HtmlRenderer::render_css_vars)
    /// or [`HtmlRenderer::render_dual_css_vars`](super::HtmlRenderer::render_dual_css_vars).
    CssVariables,
}

/// Configuration for [`HtmlRenderer`](super::HtmlRenderer).
///
/// Construct with [`HtmlOptions::new`] or [`HtmlOptions::builder`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct HtmlOptions {
    /// Outer wrapper element (`<pre><code>`, `<code>`, or none).
    pub wrapper: HtmlWrapper,
    /// How token styles are emitted (`Inline`, `Classes`, or `CssVariables`).
    pub style_mode: HtmlStyleMode,
    /// Prefix for generated CSS classes and custom properties (default
    /// `"nk-"`).
    pub class_prefix: &'static str,
    /// Wrap each line in `<span class="line">...</span>` and add
    /// `class="shiki"` on `<pre>` when no custom `pre_class` is set.
    pub shiki_lines: bool,
    /// Emit a `<span class="<prefix>line-number">N</span>` prefix on each line
    /// (and `data-line="N"` when line wrappers are active).
    pub line_numbers: bool,
    /// CSS class applied to unstable tail bytes of
    /// [`Freshness::Provisional`](nishiki_core::Freshness::Provisional).
    pub provisional_class: &'static str,
    /// Optional class attribute placed on `<pre>`.
    pub pre_class: Option<&'static str>,
    /// Optional class attribute placed on `<code>`.
    pub code_class: Option<&'static str>,
    /// Paint a token's own theme background (default `false`).
    ///
    /// Shiki draws no token backgrounds, so the default matches its output.
    /// The editor background on `<pre>` is drawn either way.
    pub token_backgrounds: bool,
}

impl Default for HtmlOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl HtmlOptions {
    /// Creates default HTML rendering options (`<pre><code>`, inline styles,
    /// `"nk-"` prefix).
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            wrapper: HtmlWrapper::Pre,
            style_mode: HtmlStyleMode::Inline,
            class_prefix: "nk-",
            shiki_lines: false,
            line_numbers: false,
            provisional_class: "nk-provisional",
            pre_class: None,
            code_class: None,
            token_backgrounds: false,
        }
    }

    /// Creates a [`HtmlOptionsBuilder`] initialized with [`HtmlOptions::new`].
    #[inline]
    #[must_use]
    pub const fn builder() -> HtmlOptionsBuilder {
        HtmlOptionsBuilder { inner: Self::new() }
    }

    /// Creates a [`HtmlOptionsBuilder`] pre-populated with Shiki-compatible
    /// defaults (`<pre class="shiki"><code><span
    /// class="line">...</span></code></pre>`).
    #[inline]
    #[must_use]
    pub const fn shiki() -> HtmlOptionsBuilder {
        Self::builder().shiki_lines(true)
    }

    /// Converts these options back into a builder for incremental changes.
    #[inline]
    #[must_use]
    pub const fn to_builder(self) -> HtmlOptionsBuilder {
        HtmlOptionsBuilder { inner: self }
    }
}

/// Builder for [`HtmlOptions`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct HtmlOptionsBuilder {
    inner: HtmlOptions,
}

impl HtmlOptionsBuilder {
    /// Sets [`HtmlOptions::wrapper`].
    #[inline]
    #[must_use]
    pub const fn wrapper(mut self, wrapper: HtmlWrapper) -> Self {
        self.inner.wrapper = wrapper;
        self
    }

    /// Sets [`HtmlOptions::style_mode`].
    #[inline]
    #[must_use]
    pub const fn style_mode(mut self, style_mode: HtmlStyleMode) -> Self {
        self.inner.style_mode = style_mode;
        self
    }

    /// Sets [`HtmlOptions::class_prefix`].
    #[inline]
    #[must_use]
    pub const fn class_prefix(mut self, prefix: &'static str) -> Self {
        self.inner.class_prefix = prefix;
        self
    }

    /// Sets [`HtmlOptions::shiki_lines`].
    #[inline]
    #[must_use]
    pub const fn shiki_lines(mut self, enabled: bool) -> Self {
        self.inner.shiki_lines = enabled;
        self
    }

    /// Sets [`HtmlOptions::line_numbers`].
    #[inline]
    #[must_use]
    pub const fn line_numbers(mut self, enabled: bool) -> Self {
        self.inner.line_numbers = enabled;
        self
    }

    /// Sets [`HtmlOptions::provisional_class`].
    #[inline]
    #[must_use]
    pub const fn provisional_class(mut self, class: &'static str) -> Self {
        self.inner.provisional_class = class;
        self
    }

    /// Sets [`HtmlOptions::pre_class`].
    #[inline]
    #[must_use]
    pub const fn pre_class(mut self, class: &'static str) -> Self {
        self.inner.pre_class = Some(class);
        self
    }

    /// Sets [`HtmlOptions::code_class`].
    #[inline]
    #[must_use]
    pub const fn code_class(mut self, class: &'static str) -> Self {
        self.inner.code_class = Some(class);
        self
    }

    /// Sets [`HtmlOptions::token_backgrounds`].
    #[inline]
    #[must_use]
    pub const fn token_backgrounds(mut self, enabled: bool) -> Self {
        self.inner.token_backgrounds = enabled;
        self
    }

    /// Finalizes the [`HtmlOptions`].
    #[inline]
    #[must_use]
    pub const fn build(self) -> HtmlOptions {
        self.inner
    }
}
