//! Allocation-free HTML tag, wrapper, and attribute formatting helpers for
//! [`HtmlRenderer`](super::HtmlRenderer).

use std::fmt::Write as _;

use nishiki_core::{Color, FontStyle, Style, Theme};

use super::{
    HtmlHooks, HtmlOptions, HtmlStyleMode, HtmlWrapper, LineNumbers, LineWrapper, TokenBackgrounds,
};
use crate::{escape_html_attr_into, escape_html_text_into};

const HEX: &[u8; 16] = b"0123456789ABCDEF";

pub(super) fn push_hex_color(color: Color, out: &mut String) {
    let hex = |nibble: u8| HEX.get(usize::from(nibble & 0x0f)).copied().unwrap_or(b'0');
    let buf = [
        b'#',
        hex(color.r >> 4),
        hex(color.r),
        hex(color.g >> 4),
        hex(color.g),
        hex(color.b >> 4),
        hex(color.b),
        hex(color.a >> 4),
        hex(color.a),
    ];
    let len = if color.a == 255 { 7 } else { 9 };
    if let Some(bytes) = buf.get(..len)
        && let Ok(text) = str::from_utf8(bytes)
    {
        out.push_str(text);
    }
}

pub(super) fn push_fg_color(theme: &Theme, style: Style, out: &mut String) {
    if let Some(css) = theme.foreground_css(style) {
        escape_html_attr_into(css, out);
    } else {
        push_hex_color(style.foreground, out);
    }
}

pub(super) fn push_bg_color(theme: &Theme, style: Style, out: &mut String) {
    if let Some(css) = theme.background_css(style) {
        escape_html_attr_into(css, out);
    } else {
        push_hex_color(style.background, out);
    }
}

/// The style the renderer draws for a token.
///
/// It keeps the token's own background only with
/// [`HtmlOptions::token_backgrounds`].
#[inline]
pub(super) fn drawn_style(options: &HtmlOptions, theme: &Theme, style: Style) -> Style {
    if options.token_backgrounds == TokenBackgrounds::Paint {
        style
    } else {
        style.with_background_of(theme.defaults())
    }
}

#[inline]
pub(super) fn has_distinct_background(theme: &Theme, style: Style) -> bool {
    let defaults = theme.defaults();
    style.background != defaults.background
        || theme.background_css(style) != theme.background_css(defaults)
}

/// Appends the font's declarations after another one, each with its `;`.
pub(super) fn push_font_decls(font: FontStyle, out: &mut String) {
    if font.contains(FontStyle::ITALIC) {
        out.push_str(";font-style:italic");
    }
    if font.contains(FontStyle::BOLD) {
        out.push_str(";font-weight:bold");
    }
    match (
        font.contains(FontStyle::UNDERLINE),
        font.contains(FontStyle::STRIKETHROUGH),
    ) {
        (true, true) => {
            out.push_str(";text-decoration:underline line-through");
        }
        (true, false) => {
            out.push_str(";text-decoration:underline");
        }
        (false, true) => {
            out.push_str(";text-decoration:line-through");
        }
        (false, false) => {}
    }
}

pub(super) fn push_inline_decls(theme: &Theme, style: Style, out: &mut String) {
    out.push_str("color:");
    push_fg_color(theme, style, out);
    if has_distinct_background(theme, style) {
        out.push_str(";background-color:");
        push_bg_color(theme, style, out);
    }
    push_font_decls(style.font, out);
}

pub(super) fn push_dual_inline_decls(
    light_theme: &Theme,
    dark_theme: &Theme,
    light: Style,
    dark: Style,
    out: &mut String,
) {
    out.push_str("color:light-dark(");
    push_fg_color(light_theme, light, out);
    out.push(',');
    push_fg_color(dark_theme, dark, out);
    out.push(')');
    if has_distinct_background(light_theme, light) || has_distinct_background(dark_theme, dark) {
        out.push_str(";background-color:light-dark(");
        push_bg_color(light_theme, light, out);
        out.push(',');
        push_bg_color(dark_theme, dark, out);
        out.push(')');
    }
    push_font_decls(light.font & dark.font, out);
}

pub(super) fn push_inline_open_tag(
    theme: &Theme,
    style: Style,
    wrapper: HtmlWrapper,
    out: &mut String,
) {
    if wrapper == HtmlWrapper::Pre && is_plain_default(theme, style) {
        return;
    }
    out.push_str(r#"<span style=""#);
    push_inline_decls(theme, style, out);
    out.push_str(r#"">"#);
}

pub(super) fn push_dual_open_tag(
    light_theme: &Theme,
    dark_theme: &Theme,
    light: Style,
    dark: Style,
    wrapper: HtmlWrapper,
    out: &mut String,
) {
    if wrapper == HtmlWrapper::Pre
        && is_plain_default(light_theme, light)
        && is_plain_default(dark_theme, dark)
    {
        return;
    }
    out.push_str(r#"<span style=""#);
    push_dual_inline_decls(light_theme, dark_theme, light, dark, out);
    out.push_str(r#"">"#);
}

pub(super) fn push_class_open_tag(prefix: &str, class_id: usize, out: &mut String) {
    out.push_str(r#"<span class=""#);
    escape_html_attr_into(prefix, out);
    let _ = write!(out, r#"{class_id}">"#);
}

pub(super) fn push_dual_class_open_tag(prefix: &str, class_id: usize, out: &mut String) {
    out.push_str(r#"<span class=""#);
    escape_html_attr_into(prefix, out);
    let _ = write!(out, r#"d{class_id}">"#);
}

pub(super) fn push_css_var_open_tag(
    theme: &Theme,
    style: Style,
    prefix: &str,
    class_id: usize,
    out: &mut String,
) {
    out.push_str(r#"<span style="color:var(--"#);
    escape_html_attr_into(prefix, out);
    let _ = write!(out, "c{class_id})");
    if has_distinct_background(theme, style) {
        out.push_str(";background-color:var(--");
        escape_html_attr_into(prefix, out);
        let _ = write!(out, "bg{class_id})");
    }
    push_font_decls(style.font, out);
    out.push_str(r#"">"#);
}

pub(super) fn push_dual_css_var_open_tag(
    light_theme: &Theme,
    dark_theme: &Theme,
    light: Style,
    dark: Style,
    prefix: &str,
    class_id: usize,
    out: &mut String,
) {
    out.push_str(r#"<span style="color:light-dark(var(--"#);
    escape_html_attr_into(prefix, out);
    let _ = write!(out, "lc{class_id}),var(--");
    escape_html_attr_into(prefix, out);
    let _ = write!(out, "dc{class_id}))");
    if has_distinct_background(light_theme, light) || has_distinct_background(dark_theme, dark) {
        out.push_str(";background-color:light-dark(var(--");
        escape_html_attr_into(prefix, out);
        let _ = write!(out, "lbg{class_id}),var(--");
        escape_html_attr_into(prefix, out);
        let _ = write!(out, "dbg{class_id}))");
    }
    push_font_decls(light.font & dark.font, out);
    out.push_str(r#"">"#);
}

#[inline]
fn is_plain_default(theme: &Theme, style: Style) -> bool {
    let defaults = theme.defaults();
    style.font.is_empty()
        && style.foreground == defaults.foreground
        && style.background == defaults.background
        && theme.foreground_css(style) == theme.foreground_css(defaults)
        && theme.background_css(style) == theme.background_css(defaults)
}

#[expect(
    clippy::too_many_arguments,
    reason = "splits one coalesced run across the provisional boundary without allocating"
)]
#[inline]
pub(super) fn write_run_with_provisional<const WITH_HOOKS: bool, H: HtmlHooks>(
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
    match stable_limit {
        None => write_span::<WITH_HOOKS, H>(open_tag, text, line_index, start, hooks, out),
        Some(stable) if end <= stable => {
            write_span::<WITH_HOOKS, H>(open_tag, text, line_index, start, hooks, out);
        }
        Some(stable) => {
            if start < stable
                && let Some(split_at) = stable.checked_sub(start)
                && let (Some(stable_part), Some(tail_part)) =
                    (text.get(..split_at), text.get(split_at..))
            {
                if !stable_part.is_empty() {
                    write_span::<WITH_HOOKS, H>(
                        open_tag,
                        stable_part,
                        line_index,
                        start,
                        hooks,
                        out,
                    );
                }
                if !*provisional_open {
                    open_provisional(provisional_class, out);
                    *provisional_open = true;
                }
                if !tail_part.is_empty() {
                    write_span::<WITH_HOOKS, H>(
                        open_tag, tail_part, line_index, stable, hooks, out,
                    );
                }
            } else {
                if !*provisional_open {
                    open_provisional(provisional_class, out);
                    *provisional_open = true;
                }
                write_span::<WITH_HOOKS, H>(open_tag, text, line_index, start, hooks, out);
            }
        }
    }
}

fn open_provisional(class: &str, out: &mut String) {
    out.push_str(r#"<span class=""#);
    escape_html_attr_into(class, out);
    out.push_str(r#"">"#);
}

#[inline]
fn write_span<const WITH_HOOKS: bool, H: HtmlHooks>(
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
    if WITH_HOOKS && let Some(prefix) = open_tag.strip_suffix('>') {
        out.push_str(prefix);
        hooks.token_attrs(line_index, run_start, out);
        out.push('>');
    } else {
        out.push_str(open_tag);
    }
    escape_html_text_into(text, out);
    out.push_str("</span>");
}

fn write_pre_classes(options: &HtmlOptions, out: &mut String) {
    let classes_mode = options.style_mode == HtmlStyleMode::Classes;
    let custom = options
        .pre_class
        .or_else(|| (options.line_wrapper == LineWrapper::Shiki).then_some("shiki"));
    if custom.is_some() || classes_mode {
        out.push_str(r#" class=""#);
        if let Some(class) = custom {
            escape_html_attr_into(class, out);
            if classes_mode {
                out.push(' ');
            }
        }
        if classes_mode {
            escape_html_attr_into(options.class_prefix, out);
            out.push_str("pre");
        }
        out.push('"');
    }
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
            write_pre_classes(options, out);
            if options.style_mode != HtmlStyleMode::Classes {
                let defaults = theme.defaults();
                out.push_str(r#" style="background-color:"#);
                if options.style_mode == HtmlStyleMode::CssVariables {
                    out.push_str("var(--");
                    escape_html_attr_into(options.class_prefix, out);
                    out.push_str("bg);color:var(--");
                    escape_html_attr_into(options.class_prefix, out);
                    out.push_str(r#"fg)""#);
                } else {
                    push_bg_color(theme, defaults, out);
                    out.push_str(";color:");
                    push_fg_color(theme, defaults, out);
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
            write_pre_classes(options, out);
            if options.style_mode != HtmlStyleMode::Classes {
                out.push_str(r#" style="color-scheme:light dark;background-color:light-dark("#);
                if options.style_mode == HtmlStyleMode::CssVariables {
                    out.push_str("var(--");
                    escape_html_attr_into(options.class_prefix, out);
                    out.push_str("lbg),var(--");
                    escape_html_attr_into(options.class_prefix, out);
                    out.push_str("dbg));color:light-dark(var(--");
                    escape_html_attr_into(options.class_prefix, out);
                    out.push_str("lfg),var(--");
                    escape_html_attr_into(options.class_prefix, out);
                    out.push_str(r#"dfg))""#);
                } else {
                    push_bg_color(light, light.defaults(), out);
                    out.push(',');
                    push_bg_color(dark, dark.defaults(), out);
                    out.push_str(");color:light-dark(");
                    push_fg_color(light, light.defaults(), out);
                    out.push(',');
                    push_fg_color(dark, dark.defaults(), out);
                    out.push_str(r#")""#);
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

fn write_code_attrs<H: HtmlHooks>(options: &HtmlOptions, hooks: &mut H, out: &mut String) {
    if let Some(class) = options.code_class {
        out.push_str(r#" class=""#);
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
    if options.line_wrapper == LineWrapper::Shiki {
        out.push_str(r#"<span class="line""#);
        if options.line_numbers == LineNumbers::Show {
            let _ = write!(out, r#" data-line="{}""#, line_index + 1);
        }
        hooks.line_attrs(line_index, out);
        out.push('>');
    }
    if options.line_numbers == LineNumbers::Show {
        out.push_str(r#"<span class=""#);
        escape_html_attr_into(options.class_prefix, out);
        let _ = write!(out, r#"line-number">{}</span>"#, line_index + 1);
    }
}

pub(super) fn close_line(options: &HtmlOptions, out: &mut String) {
    if options.line_wrapper == LineWrapper::Shiki {
        out.push_str("</span>");
    }
}
