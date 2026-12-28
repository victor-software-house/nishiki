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

/// How [`HtmlRenderer`](super::HtmlRenderer) wraps individual lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LineWrapper {
    /// Emit line tokens without a per-line wrapper element.
    #[default]
    None,
    /// Wrap each line in `<span class="line">...</span>` and add
    /// `class="shiki"` on `<pre>` when no custom `pre_class` is set.
    Shiki,
}

/// Whether [`HtmlRenderer`](super::HtmlRenderer) emits line numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LineNumbers {
    /// Omit line numbers.
    #[default]
    Hide,
    /// Emit a `<span class="<prefix>line-number">N</span>` prefix on each line
    /// (and `data-line="N"` when line wrappers are active).
    Show,
}

/// Whether [`HtmlRenderer`](super::HtmlRenderer) paints a token's own theme
/// background colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TokenBackgrounds {
    /// Omit token backgrounds so output matches Shiki.
    #[default]
    Omit,
    /// Paint each token's own theme background colour when distinct from the
    /// editor background.
    Paint,
}

/// Configuration for [`HtmlRenderer`](super::HtmlRenderer).
///
/// Construct with [`HtmlOptions::new`], [`HtmlOptions::builder`], or consuming
/// `with_*` methods.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, bok::Builder, bok::With)]
#[bok(
    builder(const, default, overwritable, exact, no_setter_prefix),
    with(const, exact)
)]
#[non_exhaustive]
pub struct HtmlOptions {
    /// Outer wrapper element (`<pre><code>`, `<code>`, or none).
    #[bok(default = HtmlWrapper::Pre)]
    pub wrapper: HtmlWrapper,
    /// How token styles are emitted (`Inline`, `Classes`, or `CssVariables`).
    #[bok(default = HtmlStyleMode::Inline)]
    pub style_mode: HtmlStyleMode,
    /// Prefix for generated CSS classes and custom properties (default
    /// `"nk-"`).
    #[bok(default = "nk-")]
    pub class_prefix: &'static str,
    /// Per-line wrapper markup (`None` or `Shiki`).
    #[bok(default = LineWrapper::None)]
    pub line_wrapper: LineWrapper,
    /// Whether line numbers are emitted on each line.
    #[bok(default = LineNumbers::Hide)]
    pub line_numbers: LineNumbers,
    /// CSS class applied to unstable tail bytes of
    /// [`Freshness::Provisional`](nishiki_core::Freshness::Provisional).
    #[bok(default = "nk-provisional")]
    pub provisional_class: &'static str,
    /// Optional class attribute placed on `<pre>`.
    pub pre_class: Option<&'static str>,
    /// Optional class attribute placed on `<code>`.
    pub code_class: Option<&'static str>,
    /// Whether to paint a token's own theme background (default
    /// [`TokenBackgrounds::Omit`]).
    ///
    /// Shiki draws no token backgrounds, so the default matches its output.
    /// The editor background on `<pre>` is drawn either way.
    #[bok(default = TokenBackgrounds::Omit)]
    pub token_backgrounds: TokenBackgrounds,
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
            line_wrapper: LineWrapper::None,
            line_numbers: LineNumbers::Hide,
            provisional_class: "nk-provisional",
            pre_class: None,
            code_class: None,
            token_backgrounds: TokenBackgrounds::Omit,
        }
    }

    /// Creates a [`HtmlOptionsBuilder`] pre-populated with Shiki-compatible
    /// defaults (`<pre class="shiki"><code><span
    /// class="line">...</span></code></pre>`).
    #[inline]
    pub const fn shiki() -> HtmlOptionsBuilder<html_options_builder::AllSet> {
        Self::new()
            .with_line_wrapper(LineWrapper::Shiki)
            .to_builder()
    }
}
