//! Stylesheet and CSS custom-property generation for
//! [`HtmlRenderer`](super::HtmlRenderer).

use std::fmt::Write as _;

use nishiki_core::{FontStyle, Style, Theme};

use super::format::{
    has_distinct_background, push_bg_color, push_fg_color, push_font_decls, push_inline_decls,
};
use crate::{DualStyleKey, StyleKey};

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

pub(super) fn intern_dual_palette_parts(
    keys: &mut Vec<DualStyleKey>,
    pairs: &mut Vec<(Style, Style)>,
    key: DualStyleKey,
    pair: (Style, Style),
) -> usize {
    if let Some(pos) = keys.iter().position(|&existing| existing == key) {
        return pos;
    }
    let id = pairs.len();
    keys.push(key);
    pairs.push(pair);
    id
}

fn push_font_override_decls(base: FontStyle, target: FontStyle, out: &mut String) {
    let mut needs_sep = false;
    let sep = |need: &mut bool, dst: &mut String| {
        if *need {
            dst.push(';');
        }
        *need = true;
    };
    if base.contains(FontStyle::ITALIC) != target.contains(FontStyle::ITALIC) {
        sep(&mut needs_sep, out);
        out.push_str(if target.contains(FontStyle::ITALIC) {
            "font-style:italic"
        } else {
            "font-style:normal"
        });
    }
    if base.contains(FontStyle::BOLD) != target.contains(FontStyle::BOLD) {
        sep(&mut needs_sep, out);
        out.push_str(if target.contains(FontStyle::BOLD) {
            "font-weight:bold"
        } else {
            "font-weight:normal"
        });
    }
    let base_dec = (
        base.contains(FontStyle::UNDERLINE),
        base.contains(FontStyle::STRIKETHROUGH),
    );
    let tgt_dec = (
        target.contains(FontStyle::UNDERLINE),
        target.contains(FontStyle::STRIKETHROUGH),
    );
    if base_dec != tgt_dec {
        sep(&mut needs_sep, out);
        out.push_str(match tgt_dec {
            (true, true) => "text-decoration:underline line-through",
            (true, false) => "text-decoration:underline",
            (false, true) => "text-decoration:line-through",
            (false, false) => "text-decoration:none",
        });
    }
}

pub(super) fn build_stylesheet(theme: &Theme, prefix: &str, styles: &[Style]) -> String {
    let mut out = String::new();
    let defaults = theme.defaults();
    out.push('.');
    out.push_str(prefix);
    out.push_str("pre{background-color:");
    push_bg_color(theme, defaults, &mut out);
    out.push_str(";color:");
    push_fg_color(theme, defaults, &mut out);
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

pub(super) fn build_dual_stylesheet(
    light: &Theme,
    dark: &Theme,
    prefix: &str,
    pairs: &[(Style, Style)],
) -> String {
    let mut out = String::new();
    out.push('.');
    out.push_str(prefix);
    out.push_str("pre{color-scheme:light dark;background-color:light-dark(");
    push_bg_color(light, light.defaults(), &mut out);
    out.push(',');
    push_bg_color(dark, dark.defaults(), &mut out);
    out.push_str(");color:light-dark(");
    push_fg_color(light, light.defaults(), &mut out);
    out.push(',');
    push_fg_color(dark, dark.defaults(), &mut out);
    out.push_str(")}\n");
    let mut has_dark_font_diff = false;
    for (id, &(ls, ds)) in pairs.iter().enumerate() {
        out.push('.');
        out.push_str(prefix);
        let _ = write!(out, "d{id}{{color:light-dark(");
        push_fg_color(light, ls, &mut out);
        out.push(',');
        push_fg_color(dark, ds, &mut out);
        out.push(')');
        if has_distinct_background(light, ls) || has_distinct_background(dark, ds) {
            out.push_str(";background-color:light-dark(");
            push_bg_color(light, ls, &mut out);
            out.push(',');
            push_bg_color(dark, ds, &mut out);
            out.push(')');
        }
        push_font_decls(ls.font, true, &mut out);
        out.push_str("}\n");
        if ls.font != ds.font {
            has_dark_font_diff = true;
        }
    }
    if has_dark_font_diff {
        out.push_str("@media (prefers-color-scheme: dark){\n");
        for (id, &(ls, ds)) in pairs.iter().enumerate() {
            if ls.font != ds.font {
                out.push_str("  .");
                out.push_str(prefix);
                let _ = write!(out, "d{id}{{");
                push_font_override_decls(ls.font, ds.font, &mut out);
                out.push_str("}\n");
            }
        }
        out.push_str("}\n");
    }
    out
}

pub(super) fn build_css_vars(theme: &Theme, prefix: &str, styles: &[Style]) -> String {
    let mut out = String::from(":root{\n");
    let defaults = theme.defaults();
    out.push_str("  --");
    out.push_str(prefix);
    out.push_str("fg:");
    push_fg_color(theme, defaults, &mut out);
    out.push_str(";\n");
    out.push_str("  --");
    out.push_str(prefix);
    out.push_str("bg:");
    push_bg_color(theme, defaults, &mut out);
    out.push_str(";\n");
    for (id, &style) in styles.iter().enumerate() {
        out.push_str("  --");
        out.push_str(prefix);
        let _ = write!(out, "c{id}:");
        push_fg_color(theme, style, &mut out);
        out.push_str(";\n");
        if has_distinct_background(theme, style) {
            out.push_str("  --");
            out.push_str(prefix);
            let _ = write!(out, "bg{id}:");
            push_bg_color(theme, style, &mut out);
            out.push_str(";\n");
        }
    }
    out.push_str("}\n");
    out
}

pub(super) fn build_dual_css_vars(
    light: &Theme,
    dark: &Theme,
    prefix: &str,
    pairs: &[(Style, Style)],
) -> String {
    let mut out = String::from(":root{\n");
    out.push_str("  --");
    out.push_str(prefix);
    out.push_str("lfg:");
    push_fg_color(light, light.defaults(), &mut out);
    out.push_str(";\n");
    out.push_str("  --");
    out.push_str(prefix);
    out.push_str("dfg:");
    push_fg_color(dark, dark.defaults(), &mut out);
    out.push_str(";\n");
    out.push_str("  --");
    out.push_str(prefix);
    out.push_str("lbg:");
    push_bg_color(light, light.defaults(), &mut out);
    out.push_str(";\n");
    out.push_str("  --");
    out.push_str(prefix);
    out.push_str("dbg:");
    push_bg_color(dark, dark.defaults(), &mut out);
    out.push_str(";\n");
    for (id, &(ls, ds)) in pairs.iter().enumerate() {
        out.push_str("  --");
        out.push_str(prefix);
        let _ = write!(out, "lc{id}:");
        push_fg_color(light, ls, &mut out);
        out.push_str(";\n");
        out.push_str("  --");
        out.push_str(prefix);
        let _ = write!(out, "dc{id}:");
        push_fg_color(dark, ds, &mut out);
        out.push_str(";\n");
        if has_distinct_background(light, ls) || has_distinct_background(dark, ds) {
            out.push_str("  --");
            out.push_str(prefix);
            let _ = write!(out, "lbg{id}:");
            push_bg_color(light, ls, &mut out);
            out.push_str(";\n");
            out.push_str("  --");
            out.push_str(prefix);
            let _ = write!(out, "dbg{id}:");
            push_bg_color(dark, ds, &mut out);
            out.push_str(";\n");
        }
    }
    out.push_str("}\n");
    out
}
