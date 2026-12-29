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

use std::{cmp::Ordering, collections::HashMap};

use super::{
    Color, FontStyle, RuleScope, Style, ThemeRule,
    explain::{self, explain_scope_step},
};
use crate::bytes;

pub(super) mod children;
pub(super) mod css;

use children::Children;
use css::{CssInterner, RuleColor, RuleColors, apply_rule_colors, parse_color};

/// One resolved rule: its specificity and the attributes it sets.
#[derive(Clone, Debug)]
pub(super) struct Rule {
    /// How many dot-separated parts of the scope the rule names.
    depth: u32,
    /// Selectors of enclosing scopes, innermost first; `>` makes the next
    /// one the direct parent.
    pub(super) parents: Vec<String>,
    pub(super) font_style: Option<FontStyle>,
    pub(super) colors: RuleColors,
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
            let (selector, combinator) = if selector == ">" {
                match selectors.next() {
                    Some(next) => (next, Combinator::Child),
                    None => return false,
                }
            } else {
                (selector, Combinator::Descendant)
            };
            if !match_ancestor(&mut scopes, selector, combinator) {
                return false;
            }
        }
        true
    }

    /// VS Code's specificity order, most specific first: deeper scope
    /// match, then longer parent selectors pairwise, then more of them.
    fn specificity(a: &Self, b: &Self) -> Ordering {
        b.depth.cmp(&a.depth).then_with(|| {
            let without_combinators = |rule: &Self| -> Vec<usize> {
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

/// How a parent selector relates to the scope it encloses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Combinator {
    /// `>`: it is the direct parent.
    Child,
    /// It may be any enclosing scope.
    Descendant,
}

/// Advances `scopes` until an enclosing scope matches `selector`.
/// Under [`Combinator::Child`], it fails at the first scope.
#[inline]
pub(super) fn match_ancestor<'a>(
    scopes: &mut impl Iterator<Item = &'a str>,
    selector: &str,
    combinator: Combinator,
) -> bool {
    for scope in scopes {
        if scope_matches(scope, selector) {
            return true;
        }
        if combinator == Combinator::Child {
            return false;
        }
    }
    false
}

/// Walks the dot-separated parts of `scope` from root node `0` via `step`
/// until no child matches, using a byte scan instead of `memchr`.
#[expect(
    clippy::inline_always,
    reason = "matches Trie::find inline behavior on hot colouring path"
)]
#[inline(always)]
pub(super) fn walk_scope_parts(
    scope: &str,
    mut step: impl FnMut(usize, &str) -> Option<usize>,
) -> usize {
    let mut index = 0_usize;
    let mut rest = scope;
    loop {
        let end = rest
            .bytes()
            .position(|byte| byte == b'.')
            .unwrap_or(rest.len());
        match rest.get(..end).and_then(|part| step(index, part)) {
            Some(child) => index = child,
            None => break,
        }
        match rest.get(end + 1..) {
            Some(next) => rest = next,
            None => break,
        }
    }
    index
}

/// Whether `scope` is `selector` or extends it by dot-separated parts.
pub(super) fn scope_matches(scope: &str, selector: &str) -> bool {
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
#[derive(Debug)]
pub(super) struct Node {
    /// `with_parents` and `main` in specificity order.
    pub(super) ordered: Box<[Rule]>,
    /// The dot-separated part that leads here from the parent.
    pub(super) part: Box<str>,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(
    size_of::<Node>() == 32,
    "Node must stay 32 bytes on 64-bit targets"
);
#[cfg(target_pointer_width = "64")]
const _: () = assert!(
    size_of::<Rule>() == 40,
    "Rule must stay 40 bytes on 64-bit targets"
);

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
#[derive(Debug)]
pub(super) struct Trie {
    nodes: Box<[Node]>,
    children: Children,
    has_css: bool,
}

/// The child built for each parent and part while a trie is built.
/// std's map draws a random key, so no theme can pick parts that collide.
type Found<'a> = HashMap<(usize, &'a str), usize>;

impl Trie {
    /// Exposes the finalized trie tables for static theme baking.
    pub(super) fn raw_parts(&self) -> (&[Node], children::Keys, &[children::Slot], bool) {
        let (keys, slots) = self.children.raw_parts();
        (&self.nodes, keys, slots, self.has_css)
    }
    /// The theme's default style, its trie, and its interned non-hex CSS
    /// colour table, from rules whose first entry sets the defaults.
    pub(super) fn build(
        rules: &[ThemeRule],
        fallback_foreground: Color,
        fallback_background: Color,
    ) -> (Style, Self, Vec<Box<str>>) {
        let mut found = HashMap::new();
        let (parsed, css_colors) = {
            let mut css = CssInterner::new(&mut found);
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
            Self {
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
        let Some(target) = nodes.get_mut(node) else {
            return;
        };
        match &rule.parents {
            None => target.main.overwrite(depth, rule),
            Some(parents) => {
                if let Some(existing) = target
                    .with_parents
                    .iter_mut()
                    .find(|r| &r.parents == parents)
                {
                    existing.overwrite(depth, rule);
                } else {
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
            }
        }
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
        let Some(parent) = nodes.get(node) else {
            return node;
        };
        let child = nodes.len();
        found.insert((node, part), child);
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

    #[inline]
    fn matching_rule<'a>(
        &self,
        node: usize,
        outer: &(impl Iterator<Item = &'a str> + Clone),
    ) -> Option<&Rule> {
        match &*self.nodes.get(node)?.ordered {
            [only] if only.parents.is_empty() => Some(only),
            rules => rules.iter().find(|rule| rule.matches(outer.clone())),
        }
    }

    /// Applies the rule for `scope` with enclosing scopes `outer` (innermost
    /// first) to `style`.
    ///
    /// It walks the scope's dot-separated parts with a byte loop.
    /// `str::split` searches with `memchr`, whose call cost more than the few
    /// bytes of a part.
    pub(super) fn apply_scope<'a>(
        &self,
        scope: &str,
        outer: &(impl Iterator<Item = &'a str> + Clone),
        style: &mut Style,
    ) {
        let index = walk_scope_parts(scope, |node, part| self.find(node, part));
        if let Some(rule) = self.matching_rule(index, outer) {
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

    /// Resolves `path` (outermost first) into `out`, recording the winning
    /// `TextMate` selector for each visual attribute.
    pub(super) fn explain(&self, path: &[&str], out: &mut super::StyleMatch) {
        let Some((scope, outer)) = path.split_last() else {
            return;
        };
        let outer = outer.iter().rev().copied();
        explain_scope_step(
            scope,
            |node, part| self.find(node, part),
            |node| {
                let matched = self.matching_rule(node, &outer)?;
                Some(explain::RuleView {
                    parents: matched.parents.iter().map(String::as_str).collect(),
                    foreground: matched.colors.foreground,
                    background: matched.colors.background,
                    font: matched.font_style,
                })
            },
            |fg, style| {
                apply_rule_colors(
                    &RuleColors {
                        foreground: Some(fg),
                        background: None,
                    },
                    style,
                );
            },
            |bg, style| {
                apply_rule_colors(
                    &RuleColors {
                        foreground: None,
                        background: Some(bg),
                    },
                    style,
                );
            },
            out,
        );
    }
}
