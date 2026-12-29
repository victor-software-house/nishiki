//! Theme rule attribution for scope inspectors (`Theme::explain`).

use super::style::{FontStyle, Style};

/// Resolved [`Style`] together with the winning `TextMate` rule selector for
/// each visual attribute, returned by
/// [`Theme::explain`](super::Theme::explain).
///
/// [`StyleMatch::style`] always equals [`Theme::style`](super::Theme::style)
/// for the same scope stack.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct StyleMatch {
    /// Final resolved style for the scope stack.
    pub style: Style,
    /// Winning `TextMate` selector that set the foreground colour, or `None`
    /// when the theme's default foreground applies.
    pub foreground_selector: Option<String>,
    /// Winning `TextMate` selector that set the background colour, or `None`
    /// when the theme's default background applies.
    pub background_selector: Option<String>,
    /// Winning `TextMate` selector that set the font style, or `None` when
    /// the default font applies.
    pub font_selector: Option<String>,
}

impl StyleMatch {
    /// Creates a [`StyleMatch`] initialized to `defaults` with no matched
    /// selectors.
    #[must_use]
    pub(super) const fn from_defaults(defaults: Style) -> Self {
        Self {
            style: defaults,
            foreground_selector: None,
            background_selector: None,
            font_selector: None,
        }
    }
}

/// Extracted view of one winning trie rule at a node for selector attribution.
pub(super) struct RuleView<'a, C: Copy + Eq> {
    pub(super) parents: Vec<&'a str>,
    pub(super) foreground: Option<C>,
    pub(super) background: Option<C>,
    pub(super) font: Option<FontStyle>,
}

fn format_selector(parents_innermost_first: &[&str], parts: &[&str]) -> Option<String> {
    if parents_innermost_first.is_empty() && parts.is_empty() {
        return None;
    }
    let mut out = String::new();
    for (idx, parent) in parents_innermost_first.iter().rev().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        out.push_str(parent);
    }
    if !parts.is_empty() {
        if !out.is_empty() {
            out.push(' ');
        }
        for (idx, part) in parts.iter().enumerate() {
            if idx > 0 {
                out.push('.');
            }
            out.push_str(part);
        }
    }
    Some(out)
}

/// Walks dot-separated parts of `scope` through a trie via `step`, resolving
/// each node's winning rule via `winning_rule`, updating `out.style`, and
/// recording the shortest exact winning selector for each attribute that the
/// matched rule sets.
pub(super) fn explain_scope_step<'a, C: Copy + Eq>(
    scope: &'a str,
    step: impl Fn(usize, &str) -> Option<usize>,
    winning_rule: impl Fn(usize) -> Option<RuleView<'a, C>>,
    set_foreground: impl Fn(C, &mut Style),
    set_background: impl Fn(C, &mut Style),
    out: &mut StyleMatch,
) {
    let mut trail_nodes: Vec<usize> = Vec::with_capacity(8);
    let mut trail_parts: Vec<&str> = Vec::with_capacity(8);
    trail_nodes.push(0);

    let mut current = 0_usize;
    if !scope.is_empty() {
        for part in scope.split('.') {
            if let Some(child) = step(current, part) {
                current = child;
                trail_nodes.push(child);
                trail_parts.push(part);
            } else {
                break;
            }
        }
    }

    let Some(leaf) = winning_rule(current) else {
        return;
    };

    if let Some(color) = leaf.foreground {
        set_foreground(color, &mut out.style);
        let mut depth = trail_parts.len();
        while let Some(&prev_node) = depth.checked_sub(1).and_then(|i| trail_nodes.get(i)) {
            let same = winning_rule(prev_node)
                .is_some_and(|prev| prev.foreground == Some(color) && prev.parents == leaf.parents);
            if !same {
                break;
            }
            depth -= 1;
        }
        out.foreground_selector =
            format_selector(&leaf.parents, trail_parts.get(..depth).unwrap_or_default());
    }

    if let Some(color) = leaf.background {
        set_background(color, &mut out.style);
        let mut depth = trail_parts.len();
        while let Some(&prev_node) = depth.checked_sub(1).and_then(|i| trail_nodes.get(i)) {
            let same = winning_rule(prev_node)
                .is_some_and(|prev| prev.background == Some(color) && prev.parents == leaf.parents);
            if !same {
                break;
            }
            depth -= 1;
        }
        out.background_selector =
            format_selector(&leaf.parents, trail_parts.get(..depth).unwrap_or_default());
    }

    if let Some(font) = leaf.font {
        out.style.font = font;
        let mut depth = trail_parts.len();
        while let Some(&prev_node) = depth.checked_sub(1).and_then(|i| trail_nodes.get(i)) {
            let same = winning_rule(prev_node)
                .is_some_and(|prev| prev.font == Some(font) && prev.parents == leaf.parents);
            if !same {
                break;
            }
            depth -= 1;
        }
        out.font_selector =
            format_selector(&leaf.parents, trail_parts.get(..depth).unwrap_or_default());
    }
}
