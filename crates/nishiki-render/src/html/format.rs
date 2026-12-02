//! Allocation-free HTML attribute, colour, stylesheet, and CSS-variable
//! formatting helpers for [`HtmlRenderer`](super::HtmlRenderer).

use std::fmt::Write as _;

use nishiki_core::{Color, FontStyle, Style, Theme};

use super::{HtmlHooks, HtmlOptions, HtmlStyleMode, HtmlWrapper};
use crate::{StyleKey, escape_html_attr_into, escape_html_text_into};

const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Appends `#RRGGBB` or `#RRGGBBAA` directly into `out` without allocating.
pub(super) fn push_hex_color(color: Color, out: &mut String) {
    let mut buf = [0_u8; 9];
    buf[0] = b'#';
    buf[1] = HEX[usize::from(color.r >> 4)];
    buf[2] = HEX[usize::from(color.r & 0x0f)];
    buf[3] = HEX[usize::from(color.g >> 4)];
    buf[4] = HEX[usize::from(color.g & 0x0f)];
    buf[5] = HEX[usize::from(color.b >> 4)];
    buf[6] = HEX[usize::from(color.b & 0x0f)];
    let len = if color.a == 255 {
        7
    } else {
        buf[7] = HEX[usize::from(color.a >> 4)];
        buf[8] = HEX[usize::from(color.a & 0x0f)];
        9
    };
    if let Ok(text) = str::from_utf8(&buf[..len]) {
        out.push_str(text);
    }
}

/// Appends the foreground CSS value for `style` under `theme` (preferring
/// non-hex CSS strings over sRGB hex fallbacks).
pub(super) fn push_fg_value(theme: &Theme, style: Style, out: &mut String) {
    if let Some(css) = theme.foreground_css(style) {
        escape_html_attr_into(css, out);
    } else {
        push_hex_color(style.foreground, out);
    }
}

/// Appends the background CSS value for `style` under `theme` (preferring
/// non-hex CSS strings over sRGB hex fallbacks).
pub(super) fn push_bg_value(theme: &Theme, style: Style, out: &mut String) {
    if let Some(css) = theme.background_css(style) {
        escape_html_attr_into(css, out);
    } else {
        push_hex_color(style.background, out);
    }
}

/// Whether `style` sets a background different from the theme's editor default.
#[inline]
pub(super) fn has_distinct_background(theme: &Theme, style: Style) -> bool {
    let defaults = theme.defaults();
    style.background != defaults.background
        || theme.background_css(style) != theme.background_css(defaults)
}

/// Appends CSS font-style declarations (`font-style`, `font-weight`,
/// `text-decoration`) for `font`, preceded by `;` when `needs_sep` is true.
pub(super) fn push_font_decls(font: FontStyle, mut needs_sep: bool, out: &mut String) {
    let sep = |need: &mut bool, dst: &mut String| {
        if *need {
            dst.push(';');
        }
        *need = true;
    };
    if font.contains(FontStyle::ITALIC) {
        sep(&mut needs_sep, out);
        out.push_str("font-style:italic");
    }
    if font.contains(FontStyle::BOLD) {
        sep(&mut needs_sep, out);
        out.push_str("font-weight:bold");
    }
    let underline = font.contains(FontStyle::UNDERLINE);
    let strike = font.contains(FontStyle::STRIKETHROUGH);
    match (underline, strike) {
        (true, true) => {
            sep(&mut needs_sep, out);
            out.push_str("text-decoration:underline line-through");
        }
        (true, false) => {
            sep(&mut needs_sep, out);
            out.push_str("text-decoration:underline");
        }
        (false, true) => {
            sep(&mut needs_sep, out);
            out.push_str("text-decoration:line-through");
        }
        (false, false) => {}
    }
}

/// Appends inline CSS declarations for one single-theme `style`.
pub(super) fn push_inline_decls(theme: &Theme, style: Style, out: &mut String) {
    out.push_str("color:");
    push_fg_value(theme, style, out);
    if has_distinct_background(theme, style) {
        out.push_str(";background-color:");
        push_bg_value(theme, style, out);
    }
    push_font_decls(style.font, true, out);
}

/// Appends inline CSS declarations for a dual light/dark `light-dark()` pair.
pub(super) fn push_dual_inline_decls(
    light_theme: &Theme,
    dark_theme: &Theme,
    light: Style,
    dark: Style,
    out: &mut String,
) {
    out.push_str("color:light-dark(");
    push_fg_value(light_theme, light, out);
    out.push(',');
    push_fg_value(dark_theme, dark, out);
    out.push(')');
    if has_distinct_background(light_theme, light) || has_distinct_background(dark_theme, dark) {
        out.push_str(";background-color:light-dark(");
        push_bg_value(light_theme, light, out);
        out.push(',');
        push_bg_value(dark_theme, dark, out);
        out.push(')');
    }
    push_font_decls(light.font | dark.font, true, out);
}

/// Appends the opening `<span>` tag (or empty string when the run matches the
/// `<pre>` defaults and no wrapper is needed) for `style` under inline mode.
pub(super) fn push_inline_open_tag(
    theme: &Theme,
    style: Style,
    omit_default: bool,
    out: &mut String,
) {
    if omit_default && is_plain_default(theme, style) {
        return;
    }
    out.push_str("<span style=\"");
    push_inline_decls(theme, style, out);
    out.push_str("\">");
}

/// Appends the opening `<span>` tag for a dual-theme `light-dark()` run.
pub(super) fn push_dual_open_tag(
    light_theme: &Theme,
    dark_theme: &Theme,
    light: Style,
    dark: Style,
    omit_default: bool,
    out: &mut String,
) {
    if omit_default && is_plain_default(light_theme, light) && is_plain_default(dark_theme, dark) {
        return;
    }
    out.push_str("<span style=\"");
    push_dual_inline_decls(light_theme, dark_theme, light, dark, out);
    out.push_str("\">");
}

/// Appends the opening `<span>` tag for class mode (`<span
/// class="<prefix><id>">`).
pub(super) fn push_class_open_tag(prefix: &str, class_id: usize, out: &mut String) {
    out.push_str("<span class=\"");
    escape_html_attr_into(prefix, out);
    let _ = write!(out, "{class_id}\">");
}

/// Appends the opening `<span>` tag for CSS-variable mode.
pub(super) fn push_css_var_open_tag(
    theme: &Theme,
    style: Style,
    prefix: &str,
    class_id: usize,
    out: &mut String,
) {
    out.push_str("<span style=\"color:var(--");
    escape_html_attr_into(prefix, out);
    let _ = write!(out, "c{class_id})");
    if has_distinct_background(theme, style) {
        out.push_str(";background-color:var(--");
        escape_html_attr_into(prefix, out);
        let _ = write!(out, "bg{class_id})");
    }
    push_font_decls(style.font, true, out);
    out.push_str("\">");
}

/// Whether `style` carries no font flags and matches `theme.defaults()` on both
/// foreground and background (hex and CSS handles alike).
#[inline]
pub(super) fn is_plain_default(theme: &Theme, style: Style) -> bool {
    let defaults = theme.defaults();
    style.font.is_empty()
        && style.foreground == defaults.foreground
        && style.background == defaults.background
        && theme.foreground_css(style) == theme.foreground_css(defaults)
        && theme.background_css(style) == theme.background_css(defaults)
}

/// Formats a CSS stylesheet for all collected `styles` under `prefix`.
pub(super) fn build_stylesheet(theme: &Theme, prefix: &str, styles: &[Style]) -> String {
    let mut out = String::new();
    let defaults = theme.defaults();
    out.push('.');
    out.push_str(prefix);
    out.push_str("pre{background-color:");
    push_bg_value(theme, defaults, &mut out);
    out.push_str(";color:");
    push_fg_value(theme, defaults, &mut out);
    out.push_str("}\n");
    for (id, &style) in styles.iter().enumerate() {
        out.push('.');
        out.push_str(prefix);
        let _ = write!(out, "{id}{{");
        push_inline_decls(theme, style, &mut out);
        out.push_str("}\n");
    }
    out
}

/// Formats a `:root` CSS custom-properties block for all collected `styles`.
pub(super) fn build_css_vars(theme: &Theme, prefix: &str, styles: &[Style]) -> String {
    let mut out = String::from(":root{\n");
    let defaults = theme.defaults();
    out.push_str("  --");
    out.push_str(prefix);
    out.push_str("fg:");
    push_fg_value(theme, defaults, &mut out);
    out.push_str(";\n  --");
    out.push_str(prefix);
    out.push_str("bg:");
    push_bg_value(theme, defaults, &mut out);
    out.push_str(";\n");
    for (id, &style) in styles.iter().enumerate() {
        out.push_str("  --");
        out.push_str(prefix);
        let _ = write!(out, "c{id}:");
        push_fg_value(theme, style, &mut out);
        out.push_str(";\n");
        if has_distinct_background(theme, style) {
            out.push_str("  --");
            out.push_str(prefix);
            let _ = write!(out, "bg{id}:");
            push_bg_value(theme, style, &mut out);
            out.push_str(";\n");
        }
    }
    out.push_str("}\n");
    out
}

pub(super) fn intern_palette_parts(
    keys: &mut Vec<StyleKey>,
    styles: &mut Vec<Style>,
    key: StyleKey,
    style: Style,
) -> usize {
    if let Some(pos) = keys.iter().position(|&existing| existing == key) {
        return pos;
    }
    let id = styles.len();
    keys.push(key);
    styles.push(style);
    id
}

#[expect(
    clippy::too_many_arguments,
    reason = "splits one coalesced run across the provisional boundary without allocating"
)]
pub(super) fn write_run_with_provisional<H: HtmlHooks>(
    text: &str,
    start: usize,
    end: usize,
    open_tag: &str,
    stable_limit: Option<usize>,
    provisional_class: &str,
    provisional_open: &mut bool,
    line_index: usize,
    hooks: &mut H,
    out: &mut String,
) {
    let Some(stable) = stable_limit else {
        write_span(open_tag, text, line_index, start, hooks, out);
        return;
    };
    if end <= stable {
        write_span(open_tag, text, line_index, start, hooks, out);
        return;
    }
    if start < stable
        && let Some(split_at) = stable.checked_sub(start)
        && let (Some(stable_part), Some(tail_part)) = (text.get(..split_at), text.get(split_at..))
    {
        if !stable_part.is_empty() {
            write_span(open_tag, stable_part, line_index, start, hooks, out);
        }
        if !*provisional_open {
            open_provisional(provisional_class, out);
            *provisional_open = true;
        }
        if !tail_part.is_empty() {
            write_span(open_tag, tail_part, line_index, stable, hooks, out);
        }
        return;
    }
    if !*provisional_open {
        open_provisional(provisional_class, out);
        *provisional_open = true;
    }
    write_span(open_tag, text, line_index, start, hooks, out);
}

fn open_provisional(class: &str, out: &mut String) {
    out.push_str("<span class=\"");
    escape_html_attr_into(class, out);
    out.push_str("\">");
}

fn write_span<H: HtmlHooks>(
    open_tag: &str,
    text: &str,
    line_index: usize,
    run_start: usize,
    hooks: &mut H,
    out: &mut String,
) {
    if open_tag.is_empty() {
        escape_html_text_into(text, out);
        return;
    }
    if let Some(prefix) = open_tag.strip_suffix('>') {
        out.push_str(prefix);
        hooks.token_attrs(line_index, run_start, out);
        out.push('>');
    } else {
        out.push_str(open_tag);
    }
    escape_html_text_into(text, out);
    out.push_str("</span>");
}

pub(super) fn open_wrapper_single<H: HtmlHooks>(
    options: &HtmlOptions,
    theme: &Theme,
    hooks: &mut H,
    out: &mut String,
) {
    match options.wrapper {
        HtmlWrapper::Pre => {
            out.push_str("<pre");
            if let Some(class) = &options.pre_class {
                out.push_str(" class=\"");
                escape_html_attr_into(class, out);
                out.push('"');
            } else if options.shiki_lines {
                out.push_str(" class=\"shiki\"");
            } else if options.style_mode == HtmlStyleMode::Classes {
                out.push_str(" class=\"");
                escape_html_attr_into(&options.class_prefix, out);
                out.push_str("pre\"");
            }
            if options.style_mode != HtmlStyleMode::Classes {
                let defaults = theme.defaults();
                out.push_str(" style=\"background-color:");
                if options.style_mode == HtmlStyleMode::CssVariables {
                    out.push_str("var(--");
                    escape_html_attr_into(&options.class_prefix, out);
                    out.push_str("bg);color:var(--");
                    escape_html_attr_into(&options.class_prefix, out);
                    out.push_str("fg)\"");
                } else {
                    push_bg_value(theme, defaults, out);
                    out.push_str(";color:");
                    push_fg_value(theme, defaults, out);
                    out.push('"');
                }
            }
            hooks.pre_attrs(out);
            out.push_str("><code");
            write_code_attrs(options, hooks, out);
            out.push('>');
        }
        HtmlWrapper::Code => {
            out.push_str("<code");
            write_code_attrs(options, hooks, out);
            out.push('>');
        }
        HtmlWrapper::None => {}
    }
}

pub(super) fn open_wrapper_dual<H: HtmlHooks>(
    options: &HtmlOptions,
    light: &Theme,
    dark: &Theme,
    hooks: &mut H,
    out: &mut String,
) {
    match options.wrapper {
        HtmlWrapper::Pre => {
            out.push_str("<pre");
            if let Some(class) = &options.pre_class {
                out.push_str(" class=\"");
                escape_html_attr_into(class, out);
                out.push('"');
            } else if options.shiki_lines {
                out.push_str(" class=\"shiki\"");
            }
            out.push_str(" style=\"background-color:light-dark(");
            push_bg_value(light, light.defaults(), out);
            out.push(',');
            push_bg_value(dark, dark.defaults(), out);
            out.push_str(");color:light-dark(");
            push_fg_value(light, light.defaults(), out);
            out.push(',');
            push_fg_value(dark, dark.defaults(), out);
            out.push_str(")\"");
            hooks.pre_attrs(out);
            out.push_str("><code");
            write_code_attrs(options, hooks, out);
            out.push('>');
        }
        HtmlWrapper::Code => {
            out.push_str("<code");
            write_code_attrs(options, hooks, out);
            out.push('>');
        }
        HtmlWrapper::None => {}
    }
}

fn write_code_attrs<H: HtmlHooks>(options: &HtmlOptions, hooks: &mut H, out: &mut String) {
    if let Some(class) = &options.code_class {
        out.push_str(" class=\"");
        escape_html_attr_into(class, out);
        out.push('"');
    }
    hooks.code_attrs(out);
}

pub(super) fn close_wrapper(wrapper: HtmlWrapper, out: &mut String) {
    match wrapper {
        HtmlWrapper::Pre => out.push_str("</code></pre>"),
        HtmlWrapper::Code => out.push_str("</code>"),
        HtmlWrapper::None => {}
    }
}

pub(super) fn open_line<H: HtmlHooks>(
    options: &HtmlOptions,
    line_index: usize,
    hooks: &mut H,
    out: &mut String,
) {
    if options.shiki_lines {
        out.push_str("<span class=\"line\"");
        if options.line_numbers {
            let _ = write!(out, " data-line=\"{}\"", line_index + 1);
        }
        hooks.line_attrs(line_index, out);
        out.push('>');
    }
    if options.line_numbers {
        out.push_str("<span class=\"");
        escape_html_attr_into(&options.class_prefix, out);
        let _ = write!(out, "line-number\">{}</span>", line_index + 1);
    }
}

pub(super) fn close_line(options: &HtmlOptions, out: &mut String) {
    if options.shiki_lines {
        out.push_str("</span>");
    }
}
