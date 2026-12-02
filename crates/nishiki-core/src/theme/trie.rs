//! A theme's rules, resolved into a trie on the dot-separated parts of each
//! rule's last scope.
//!
//! The trie keeps the specificity order VS Code's `TextMate` engine uses.
//!
//! Rules are inserted in sorted order: scope, then parent scopes, then file
//! order.
//! So a rule for `string` is in place before `string.quoted` gets its node.
//! A new node starts from a copy of its parent's rules.
//! A rule for `string` keeps applying under `string.quoted` until a more
//! specific one replaces what it set.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::num::NonZeroU16;

use super::style::CssPair;
use super::{Color, FontStyle, RuleScope, Style, ThemeRule};
use crate::bytes;

mod children;

use children::Children;

/// Interns distinct non-hex CSS colour strings (such as `var(--...)` or
/// `color(display-p3 ...)`) for a single [`Theme`](super::Theme).
///
/// Hex-only themes leave this empty and allocate nothing. Reusing the same
/// `Found<'a>` map type (`HashMap<(usize, &'a str), usize>`) already compiled
/// for [`Trie::build`] keeps lookups O(1) and hash-flood safe without adding a
/// second `HashMap` monomorphization to minimal builds.
struct CssInterner<'a, 'b> {
    list: Vec<Box<str>>,
    by_text: &'b mut Found<'a>,
}

impl<'a> CssInterner<'a, '_> {
    #[cold]
    #[inline(never)]
    fn intern(&mut self, text: &'a str) -> Option<NonZeroU16> {
        if let Some(&id) = self.by_text.get(&(0, text)) {
            return u16::try_from(id).ok().and_then(NonZeroU16::new);
        }
        let next = self.list.len().checked_add(1)?;
        let next_u16 = u16::try_from(next).ok()?;
        if next_u16 > CssPair::MAX_ID {
            return None;
        }
        let id = NonZeroU16::new(next_u16)?;
        self.list.push(text.into());
        self.by_text.insert((0, text), next);
        Some(id)
    }

    fn finish(self) -> Vec<Box<str>> {
        self.list
    }
}

/// A colour specified by a theme rule: either a parsed sRGB hex [`Color`] or
/// an interned 1-based non-hex CSS handle (stored as little-endian `[u8; 2]`
/// with alignment 1 so `Option<RuleColor>` stays 5 bytes, matching
/// `Option<Color>`).
#[derive(Clone, Copy, Debug)]
enum RuleColor {
    Hex(Color),
    Css([u8; 2]),
}

const _: () = assert!(size_of::<Option<RuleColor>>() == 5);

/// Foreground and background colours parsed from one theme rule.
#[derive(Clone, Copy, Debug, Default)]
struct RuleColors {
    foreground: Option<RuleColor>,
    background: Option<RuleColor>,
}

/// CSS colour, variable, and math functions permitted inside non-hex theme
/// values (outermost and nested), NUL-separated to avoid pointer tables in
/// `.data.rel.ro`.
const ALLOWED_CSS_FUNCTIONS: [&[u8]; 2] = [
    b"var\0rgb\0rgba\0hsl\0hsla\0hwb\0lab\0lch\0oklab\0oklch",
    b"color\0color-mix\0light-dark\0calc\0min\0max\0clamp",
];

#[inline(never)]
fn is_allowed_css_fn(name: &[u8]) -> bool {
    for group in ALLOWED_CSS_FUNCTIONS {
        let mut start = 0;
        for (index, &byte) in group.iter().enumerate() {
            if byte == 0 {
                if group
                    .get(start..index)
                    .is_some_and(|item| name.eq_ignore_ascii_case(item))
                {
                    return true;
                }
                start = index + 1;
            }
        }
        if group
            .get(start..)
            .is_some_and(|item| name.eq_ignore_ascii_case(item))
        {
            return true;
        }
    }
    false
}

/// Returns the identifier immediately preceding `(` in `prefix` (after trimming
/// trailing ASCII whitespace), or `None` when `(` starts a grouping expression.
fn trailing_css_fn(prefix: &[u8]) -> Option<&[u8]> {
    let mut end = prefix.len();
    while end > 0 && prefix.get(end - 1).is_some_and(u8::is_ascii_whitespace) {
        end -= 1;
    }
    let mut start = end;
    while start > 0
        && prefix
            .get(start - 1)
            .is_some_and(|&b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        start -= 1;
    }
    (start < end).then(|| prefix.get(start..end).unwrap_or_default())
}

/// Maximum accepted byte length of a non-hex CSS colour string.
const MAX_CSS_COLOR_LEN: usize = 256;

/// Whether `text` is a supported non-hex CSS colour value: an allowlisted CSS
/// colour/variable/math function (`var(--...)`, `color(display-p3 ...)`,
/// `oklch(...)`, `rgb(...)`, `color-mix(...)`, `light-dark(...)`, etc.) or a
/// CSS colour keyword (`transparent`, `currentColor`).
///
/// Rejects values over [`MAX_CSS_COLOR_LEN`] bytes, non-allowlisted functions
/// such as `url(...)`, `expression(...)`, or `attr(...)` (top-level or
/// nested), CSS/HTML injection delimiters, comment markers, control
/// characters, and unbalanced or trailing tokens outside the outermost
/// parentheses.
fn is_css_color(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() > MAX_CSS_COLOR_LEN {
        return false;
    }
    if bytes.eq_ignore_ascii_case(b"transparent") || bytes.eq_ignore_ascii_case(b"currentcolor") {
        return true;
    }
    let mut depth = 0_u32;
    let mut seen_open = false;
    let mut prev = 0_u8;
    for (index, &byte) in bytes.iter().enumerate() {
        match byte {
            b'(' => {
                let prefix = bytes.get(..index).unwrap_or_default();
                if !seen_open {
                    if !is_allowed_css_fn(prefix) {
                        return false;
                    }
                    seen_open = true;
                } else if let Some(ident) = trailing_css_fn(prefix)
                    && !is_allowed_css_fn(ident)
                {
                    return false;
                }
                depth += 1;
            }
            b')' => {
                let Some(next) = depth.checked_sub(1) else {
                    return false;
                };
                depth = next;
                if depth == 0 && index + 1 != bytes.len() {
                    return false;
                }
            }
            b';' | b':' | b'{' | b'}' | b'<' | b'>' | b'"' | b'\'' | b'\\' | b'`' | b'&' => {
                return false;
            }
            b if b.is_ascii_control() => return false,
            b'*' | b'/' if prev == b'/' => return false,
            _ => {}
        }
        prev = byte;
    }
    seen_open && depth == 0
}

/// Parses one theme colour string as either an sRGB hex [`Color`] or an
/// interned non-hex CSS colour string.
///
/// Malformed `#...` strings, blank strings, unsafe injection payloads, and
/// unrecognised bare words such as `"foo"`, `"none"`, or CSS named colours
/// (`"red"`) produce `None` so inherited parent colours stay intact.
#[inline(never)]
fn parse_color<'a>(text: &'a str, css: &mut CssInterner<'a, '_>) -> Option<RuleColor> {
    if let Some(color) = Color::from_hex(text) {
        return Some(RuleColor::Hex(color));
    }
    let trimmed = text.trim();
    if !is_css_color(trimmed) {
        return None;
    }
    css.intern(trimmed)
        .map(|id| RuleColor::Css(id.get().to_le_bytes()))
}

/// One resolved rule: its specificity and the attributes it sets.
#[derive(Clone, Debug)]
struct Rule {
    /// How many dot-separated parts of the scope the rule names.
    depth: u32,
    /// Selectors of enclosing scopes, innermost first; `>` makes the next
    /// one the direct parent.
    parents: Vec<String>,
    font_style: Option<FontStyle>,
    colors: RuleColors,
}

#[cold]
#[inline(never)]
fn apply_rule_colors(colors: &RuleColors, style: &mut Style) {
    match colors.foreground {
        Some(RuleColor::Hex(color)) => style.set_foreground_hex(color),
        Some(RuleColor::Css(bytes)) => {
            if let Some(id) = NonZeroU16::new(u16::from_le_bytes(bytes)) {
                style.set_foreground_css(id);
            }
        }
        None => {}
    }
    match colors.background {
        Some(RuleColor::Hex(color)) => style.set_background_hex(color),
        Some(RuleColor::Css(bytes)) => {
            if let Some(id) = NonZeroU16::new(u16::from_le_bytes(bytes)) {
                style.set_background_css(id);
            }
        }
        None => {}
    }
}

impl Rule {
    /// Takes the attributes `other` sets, at its depth.
    fn overwrite(&mut self, depth: u32, other: &Parsed) {
        self.depth = self.depth.max(depth);
        self.font_style = other.font_style.or(self.font_style);
        self.colors.foreground = other.colors.foreground.or(self.colors.foreground);
        self.colors.background = other.colors.background.or(self.colors.background);
    }
    /// Whether the enclosing scopes, innermost first, satisfy the rule's
    /// parent selectors.
    fn matches<'a>(&self, mut scopes: impl Iterator<Item = &'a str>) -> bool {
        let mut selectors = self.parents.iter();
        while let Some(selector) = selectors.next() {
            let (selector, direct) = if selector == ">" {
                match selectors.next() {
                    Some(next) => (next, true),
                    None => return false,
                }
            } else {
                (selector, false)
            };
            loop {
                let Some(scope) = scopes.next() else {
                    return false;
                };
                if scope_matches(scope, selector) {
                    break;
                }
                if direct {
                    return false;
                }
            }
        }
        true
    }

    /// VS Code's specificity order, most specific first: deeper scope
    /// match, then longer parent selectors pairwise, then more of them.
    fn specificity(a: &Rule, b: &Rule) -> Ordering {
        b.depth.cmp(&a.depth).then_with(|| {
            let without_combinators = |rule: &Rule| -> Vec<usize> {
                rule.parents
                    .iter()
                    .filter(|selector| *selector != ">")
                    .map(String::len)
                    .collect()
            };
            let (a_lengths, b_lengths) = (without_combinators(a), without_combinators(b));
            a_lengths
                .iter()
                .zip(&b_lengths)
                .map(|(a_len, b_len)| b_len.cmp(a_len))
                .find(|order| order.is_ne())
                .unwrap_or_else(|| b.parents.len().cmp(&a.parents.len()))
        })
    }
}

/// Whether `scope` is `selector` or extends it by dot-separated parts.
fn scope_matches(scope: &str, selector: &str) -> bool {
    let (scope, selector) = (scope.as_bytes(), selector.as_bytes());
    scope
        .get(..selector.len())
        .is_some_and(|head| bytes::same(head, selector))
        && scope.get(selector.len()).is_none_or(|&byte| byte == b'.')
}

/// Temporary node used while inserting theme rules in [`Trie::build`].
struct BuildNode {
    main: Rule,
    with_parents: Vec<Rule>,
    part: Box<str>,
}

/// One finalized trie node: its specificity-ordered rules and the dot-separated
/// scope part that leads here from its parent.
#[derive(Clone, Debug)]
struct Node {
    /// `with_parents` and `main` in specificity order.
    ordered: Box<[Rule]>,
    /// The dot-separated part that leads here from the parent.
    part: Box<str>,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<Node>() == 32);
#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<Rule>() == 40);

/// A rule as a theme file states it, one per selector.
struct Parsed {
    scope: String,
    /// `None` when the selector names no enclosing scope.
    parents: Option<Vec<String>>,
    index: usize,
    font_style: Option<FontStyle>,
    colors: RuleColors,
}

/// The selectors a rule's scope names, after VS Code.
///
/// A string is split at commas once leading and trailing commas are dropped.
/// A missing scope is the empty selector.
fn selectors(scope: &RuleScope) -> Vec<String> {
    match scope {
        RuleScope::Defaults => vec![String::new()],
        RuleScope::Selectors(text) => text
            .trim_matches(',')
            .split(',')
            .map(ToOwned::to_owned)
            .collect(),
        RuleScope::List(list) => list.clone(),
    }
}

fn parse<'a>(rules: &'a [ThemeRule], css: &mut CssInterner<'a, '_>) -> Vec<Parsed> {
    let mut parsed = Vec::new();
    for (index, rule) in rules.iter().enumerate() {
        let font_style = rule.font_style.as_deref().map(FontStyle::parse);
        let colors = RuleColors {
            foreground: rule
                .foreground
                .as_deref()
                .and_then(|text| parse_color(text, css)),
            background: rule
                .background
                .as_deref()
                .and_then(|text| parse_color(text, css)),
        };
        for selector in selectors(&rule.scope) {
            let mut parts: Vec<String> =
                selector.trim().split(' ').map(ToOwned::to_owned).collect();
            let scope = parts.pop().unwrap_or_default();
            let parents = (!parts.is_empty()).then(|| {
                parts.reverse();
                parts
            });
            parsed.push(Parsed {
                scope,
                parents,
                index,
                font_style,
                colors,
            });
        }
    }
    parsed.sort_by(|a, b| {
        a.scope
            .cmp(&b.scope)
            .then_with(|| match (&a.parents, &b.parents) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Less,
                (Some(_), None) => Ordering::Greater,
                (Some(a), Some(b)) => a.len().cmp(&b.len()).then_with(|| a.cmp(b)),
            })
            .then(a.index.cmp(&b.index))
    });
    parsed
}

/// The resolved rules of a theme.
///
/// [`Children`] finds a node's child for a part, in a table whose lookups
/// read a bounded number of slots whatever the theme.
#[derive(Clone, Debug)]
pub(super) struct Trie {
    nodes: Box<[Node]>,
    children: Children,
    has_css: bool,
}

/// The child built for each parent and part while a trie is built.
/// std's map draws a random key, so no theme can pick parts that collide.
type Found<'a> = HashMap<(usize, &'a str), usize>;

impl Trie {
    /// The theme's default style, its trie, and its interned non-hex CSS
    /// colour table, from rules whose first entry sets the defaults.
    pub(super) fn build(
        rules: &[ThemeRule],
        fallback_foreground: Color,
        fallback_background: Color,
    ) -> (Style, Trie, Vec<Box<str>>) {
        let mut found = HashMap::new();
        let (parsed, css_colors) = {
            let mut css = CssInterner {
                list: Vec::new(),
                by_text: &mut found,
            };
            let parsed = parse(rules, &mut css);
            (parsed, css.finish())
        };
        found.clear();
        let mut rules = parsed.iter().peekable();
        let mut defaults = Style::new(fallback_foreground, fallback_background, FontStyle::NONE);
        while let Some(rule) = rules.next_if(|rule| rule.scope.is_empty()) {
            defaults.font = rule.font_style.unwrap_or(defaults.font);
            apply_rule_colors(&rule.colors, &mut defaults);
        }
        let empty = Rule {
            depth: 0,
            parents: Vec::new(),
            font_style: None,
            colors: RuleColors::default(),
        };
        let mut build_nodes = vec![BuildNode {
            main: empty,
            with_parents: Vec::new(),
            part: Box::default(),
        }];
        for rule in rules {
            Self::insert(&mut build_nodes, &mut found, rule);
        }
        let mut entries: Vec<(usize, &str, usize)> = found
            .into_iter()
            .map(|((parent, part), child)| (parent, part, child))
            .collect();
        entries.sort_unstable_by_key(|&(_, _, child)| child);
        let children = Children::build(&entries);
        let nodes: Box<[Node]> = build_nodes
            .into_iter()
            .map(|mut node| {
                let ordered = if node.with_parents.is_empty() {
                    Box::from([node.main])
                } else {
                    node.with_parents.push(node.main);
                    node.with_parents.sort_by(Rule::specificity);
                    node.with_parents.into_boxed_slice()
                };
                Node {
                    ordered,
                    part: node.part,
                }
            })
            .collect();
        let has_css = !css_colors.is_empty();
        (
            defaults,
            Trie {
                nodes,
                children,
                has_css,
            },
            css_colors,
        )
    }

    /// Adds `rule`'s scope to `nodes`.
    /// `found` maps a parent and a part to the child built for them.
    fn insert<'a>(nodes: &mut Vec<BuildNode>, found: &mut Found<'a>, rule: &'a Parsed) {
        let mut node = 0;
        let mut depth = 0;
        if !rule.scope.is_empty() {
            for part in rule.scope.split('.') {
                depth += 1;
                node = Self::child(nodes, found, node, part);
            }
        }
        let target = &mut nodes[node];
        let Some(parents) = &rule.parents else {
            target.main.overwrite(depth, rule);
            return;
        };
        if let Some(existing) = target
            .with_parents
            .iter_mut()
            .find(|r| &r.parents == parents)
        {
            existing.overwrite(depth, rule);
            return;
        }
        target.with_parents.push(Rule {
            depth,
            parents: parents.clone(),
            font_style: rule.font_style.or(target.main.font_style),
            colors: RuleColors {
                foreground: rule.colors.foreground.or(target.main.colors.foreground),
                background: rule.colors.background.or(target.main.colors.background),
            },
        });
    }

    /// The child of `node` for `part`, created from a copy of `node`'s rules
    /// when it does not exist yet.
    fn child<'a>(
        nodes: &mut Vec<BuildNode>,
        found: &mut Found<'a>,
        node: usize,
        part: &'a str,
    ) -> usize {
        if let Some(&child) = found.get(&(node, part)) {
            return child;
        }
        let child = nodes.len();
        found.insert((node, part), child);
        let parent = &nodes[node];
        let copy = BuildNode {
            main: parent.main.clone(),
            with_parents: parent.with_parents.clone(),
            part: part.into(),
        };
        nodes.push(copy);
        child
    }

    /// The child of `node` for `part`, if the trie has one.
    ///
    /// `Highlighter::style` instantiates `Theme::style` in the crate.
    /// At one codegen unit, this then stopped being inlined into `apply`.
    /// Colouring then ran 4% more instructions.
    #[expect(
        clippy::inline_always,
        reason = "Highlighter::style kept it out of `apply` at one codegen unit"
    )]
    #[inline(always)]
    fn find(&self, node: usize, part: &str) -> Option<usize> {
        self.children.find(&self.nodes, node, part)
    }

    /// Applies the rule for the innermost scope of `path`, outermost first,
    /// to `style`: the attributes the rule sets replace those in `style`.
    ///
    /// It walks the scope's dot-separated parts with a byte loop.
    /// `str::split` searches with `memchr`, whose call cost more than the few
    /// bytes of a part.
    pub(super) fn apply(&self, path: &[&str], style: &mut Style) {
        let Some((scope, outer)) = path.split_last() else {
            return;
        };
        let mut index = 0;
        let mut rest = *scope;
        loop {
            let end = rest
                .bytes()
                .position(|byte| byte == b'.')
                .unwrap_or(rest.len());
            match rest.get(..end).and_then(|part| self.find(index, part)) {
                Some(child) => index = child,
                None => break,
            }
            match rest.get(end + 1..) {
                Some(next) => rest = next,
                None => break,
            }
        }
        let matched = match &*self.nodes[index].ordered {
            [only] if only.parents.is_empty() => Some(only),
            rules => rules
                .iter()
                .find(|rule| rule.matches(outer.iter().rev().copied())),
        };
        if let Some(rule) = matched {
            style.font = rule.font_style.unwrap_or(style.font);
            if self.has_css {
                apply_rule_colors(&rule.colors, style);
            } else {
                if let Some(RuleColor::Hex(color)) = rule.colors.foreground {
                    style.foreground = color;
                }
                if let Some(RuleColor::Hex(color)) = rule.colors.background {
                    style.background = color;
                }
            }
        }
    }
}
