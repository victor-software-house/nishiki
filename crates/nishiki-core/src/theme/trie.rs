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
#[derive(Default)]
struct CssInterner<'a> {
    list: Vec<Box<str>>,
    by_text: Found<'a>,
}

impl<'a> CssInterner<'a> {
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

    fn finish(self) -> Box<[Box<str>]> {
        self.list.into_boxed_slice()
    }
}

/// Parses one theme colour string as either an sRGB hex [`Color`] or an
/// interned non-hex CSS colour string.
///
/// Malformed `#...` strings and blank strings produce `(None, None)`.
fn parse_color<'a>(
    text: &'a str,
    css: &mut CssInterner<'a>,
) -> (Option<Color>, Option<NonZeroU16>) {
    if let Some(color) = Color::from_hex(text) {
        return (Some(color), None);
    }
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return (None, None);
    }
    (None, css.intern(trimmed))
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
    foreground: Option<Color>,
    background: Option<Color>,
    foreground_css: Option<NonZeroU16>,
    background_css: Option<NonZeroU16>,
}

impl Rule {
    /// Takes the attributes `other` sets, at its depth.
    fn overwrite(&mut self, depth: u32, other: &Parsed) {
        self.depth = self.depth.max(depth);
        self.font_style = other.font_style.or(self.font_style);
        if other.foreground_css.is_some() {
            self.foreground = None;
            self.foreground_css = other.foreground_css;
        } else if other.foreground.is_some() {
            self.foreground = other.foreground;
            self.foreground_css = None;
        }
        if other.background_css.is_some() {
            self.background = None;
            self.background_css = other.background_css;
        } else if other.background.is_some() {
            self.background = other.background;
            self.background_css = None;
        }
    }

    /// Applies colour overrides for a theme that contains at least one
    /// non-hex CSS colour.
    #[cold]
    fn apply_colors_css(&self, style: &mut Style) {
        if let Some(id) = self.foreground_css {
            style.set_foreground_css(id);
        } else if let Some(color) = self.foreground {
            style.set_foreground_hex(color);
        }
        if let Some(id) = self.background_css {
            style.set_background_css(id);
        } else if let Some(color) = self.background {
            style.set_background_hex(color);
        }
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

/// A rule as a theme file states it, one per selector.
struct Parsed {
    scope: String,
    /// `None` when the selector names no enclosing scope.
    parents: Option<Vec<String>>,
    index: usize,
    font_style: Option<FontStyle>,
    foreground: Option<Color>,
    background: Option<Color>,
    foreground_css: Option<NonZeroU16>,
    background_css: Option<NonZeroU16>,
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

fn parse<'a>(rules: &'a [ThemeRule], css: &mut CssInterner<'a>) -> Vec<Parsed> {
    let mut parsed = Vec::new();
    for (index, rule) in rules.iter().enumerate() {
        let font_style = rule.font_style.as_deref().map(FontStyle::parse);
        let (foreground, foreground_css) = rule
            .foreground
            .as_deref()
            .map_or((None, None), |text| parse_color(text, css));
        let (background, background_css) = rule
            .background
            .as_deref()
            .map_or((None, None), |text| parse_color(text, css));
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
                foreground,
                background,
                foreground_css,
                background_css,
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
    ) -> (Style, Trie, Box<[Box<str>]>) {
        let mut css = CssInterner::default();
        let parsed = parse(rules, &mut css);
        let mut rules = parsed.iter().peekable();
        let mut defaults = Style::new(fallback_foreground, fallback_background, FontStyle::NONE);
        while let Some(rule) = rules.next_if(|rule| rule.scope.is_empty()) {
            defaults.font = rule.font_style.unwrap_or(defaults.font);
            if let Some(id) = rule.foreground_css {
                defaults.set_foreground_css(id);
            } else if let Some(color) = rule.foreground {
                defaults.set_foreground_hex(color);
            }
            if let Some(id) = rule.background_css {
                defaults.set_background_css(id);
            } else if let Some(color) = rule.background {
                defaults.set_background_hex(color);
            }
        }
        let empty = Rule {
            depth: 0,
            parents: Vec::new(),
            font_style: None,
            foreground: None,
            background: None,
            foreground_css: None,
            background_css: None,
        };
        let mut build_nodes = vec![BuildNode {
            main: empty,
            with_parents: Vec::new(),
            part: Box::default(),
        }];
        let mut found = HashMap::new();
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
        let css_colors = css.finish();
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
        let (foreground, foreground_css) = if rule.foreground_css.is_some() {
            (None, rule.foreground_css)
        } else if rule.foreground.is_some() {
            (rule.foreground, None)
        } else {
            (target.main.foreground, target.main.foreground_css)
        };
        let (background, background_css) = if rule.background_css.is_some() {
            (None, rule.background_css)
        } else if rule.background.is_some() {
            (rule.background, None)
        } else {
            (target.main.background, target.main.background_css)
        };
        target.with_parents.push(Rule {
            depth,
            parents: parents.clone(),
            font_style: rule.font_style.or(target.main.font_style),
            foreground,
            background,
            foreground_css,
            background_css,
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
                rule.apply_colors_css(style);
            } else {
                style.foreground = rule.foreground.unwrap_or(style.foreground);
                style.background = rule.background.unwrap_or(style.background);
            }
        }
    }
}
