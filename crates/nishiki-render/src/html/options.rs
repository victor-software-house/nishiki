//! Options and builder for [`HtmlRenderer`](super::HtmlRenderer).

use std::borrow::Cow;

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
    /// Emit class names (`<prefix><id>`) resolved by
    /// [`HtmlRenderer::render_css`](super::HtmlRenderer::render_css).
    Classes,
    /// Emit inline `style="color:var(--<prefix>c<id>)"` attributes resolved by
    /// [`HtmlRenderer::render_css_vars`](super::HtmlRenderer::render_css_vars).
    CssVariables,
}

/// Configuration for [`HtmlRenderer`](super::HtmlRenderer).
///
/// Construct with [`HtmlOptions::new`] or [`HtmlOptions::builder`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct HtmlOptions {
    /// Outer wrapper element (`<pre><code>`, `<code>`, or none).
    pub wrapper: HtmlWrapper,
    /// How token styles are emitted (`Inline`, `Classes`, or `CssVariables`).
    pub style_mode: HtmlStyleMode,
    /// Prefix for generated CSS classes and custom properties (default
    /// `"nk-"`).
    pub class_prefix: Cow<'static, str>,
    /// Wrap each line in `<span class="line">...</span>` and add
    /// `class="shiki"` on `<pre>` when no custom `pre_class` is set.
    pub shiki_lines: bool,
    /// Emit a `<span class="<prefix>line-number">N</span>` prefix on each line
    /// (and `data-line="N"` when line wrappers are active).
    pub line_numbers: bool,
    /// CSS class applied to unstable tail bytes of
    /// [`Freshness::Provisional`](nishiki_core::Freshness::Provisional).
    pub provisional_class: Cow<'static, str>,
    /// Optional class attribute placed on `<pre>`.
    pub pre_class: Option<Cow<'static, str>>,
    /// Optional class attribute placed on `<code>`.
    pub code_class: Option<Cow<'static, str>>,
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
            class_prefix: Cow::Borrowed("nk-"),
            shiki_lines: false,
            line_numbers: false,
            provisional_class: Cow::Borrowed("nk-provisional"),
            pre_class: None,
            code_class: None,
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
    pub fn to_builder(&self) -> HtmlOptionsBuilder {
        HtmlOptionsBuilder {
            inner: self.clone(),
        }
    }
}

/// Builder for [`HtmlOptions`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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

    /// Sets a static [`HtmlOptions::class_prefix`].
    #[inline]
    #[must_use]
    pub const fn class_prefix(mut self, prefix: &'static str) -> Self {
        self.inner.class_prefix = Cow::Borrowed(prefix);
        self
    }

    /// Sets an owned [`HtmlOptions::class_prefix`].
    #[inline]
    #[must_use]
    pub fn class_prefix_owned(mut self, prefix: String) -> Self {
        self.inner.class_prefix = Cow::Owned(prefix);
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

    /// Sets a static [`HtmlOptions::provisional_class`].
    #[inline]
    #[must_use]
    pub const fn provisional_class(mut self, class: &'static str) -> Self {
        self.inner.provisional_class = Cow::Borrowed(class);
        self
    }

    /// Sets [`HtmlOptions::pre_class`].
    #[inline]
    #[must_use]
    pub const fn pre_class(mut self, class: &'static str) -> Self {
        self.inner.pre_class = Some(Cow::Borrowed(class));
        self
    }

    /// Sets [`HtmlOptions::code_class`].
    #[inline]
    #[must_use]
    pub const fn code_class(mut self, class: &'static str) -> Self {
        self.inner.code_class = Some(Cow::Borrowed(class));
        self
    }

    /// Finalizes the [`HtmlOptions`].
    #[inline]
    #[must_use]
    pub const fn build(self) -> HtmlOptions {
        self.inner
    }
}
