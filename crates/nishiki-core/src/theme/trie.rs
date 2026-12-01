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
}

/// Temporary rule used during [`Trie::build`], carrying optional non-hex CSS
/// handles alongside hex colours before splitting CSS handles out of [`Rule`].
#[derive(Clone)]
struct BuildRule {
    rule: Rule,
    css: CssPair,
}

impl BuildRule {
    /// Takes the attributes `other` sets, at its depth.
    fn overwrite(&mut self, depth: u32, other: &Parsed) {
        self.rule.depth = self.rule.depth.max(depth);
        self.rule.font_style = other.font_style.or(self.rule.font_style);
        if let Some(id) = other.foreground_css {
            self.rule.foreground = None;
            self.css.set_foreground(Some(id));
        } else if other.foreground.is_some() {
            self.rule.foreground = other.foreground;
            self.css.set_foreground(None);
        }
        if let Some(id) = other.background_css {
            self.rule.background = None;
            self.css.set_background(Some(id));
        } else if other.background.is_some() {
            self.rule.background = other.background;
            self.css.set_background(None);
        }
    }
}

#[cold]
fn apply_colors_css(rule: &Rule, css: CssPair, style: &mut Style) {
    if let Some(id) = css.foreground() {
        style.set_foreground_css(id);
    } else if let Some(color) = rule.foreground {
        style.set_foreground_hex(color);
    }
    if let Some(id) = css.background() {
        style.set_background_css(id);
    } else if let Some(color) = rule.background {
        style.set_background_hex(color);
    }
}

impl Rule {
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
    main: BuildRule,
    with_parents: Vec<BuildRule>,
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
    /// Non-hex CSS colour handles parallel to `nodes[i].ordered[j]`; `None` for
    /// hex-only themes so [`Rule`] stays 40 bytes and hex styling touches no
    /// CSS table.
    css: Option<Box<[Box<[CssPair]>]>>,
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
        let empty = BuildRule {
            rule: Rule {
                depth: 0,
                parents: Vec::new(),
                font_style: None,
                foreground: None,
                background: None,
            },
            css: CssPair::NONE,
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
        let css_colors = css.finish();
        let has_css = !css_colors.is_empty();
        let mut css_nodes = if has_css {
            Vec::with_capacity(build_nodes.len())
        } else {
            Vec::new()
        };
        let nodes: Box<[Node]> = build_nodes
            .into_iter()
            .map(|mut node| {
                let ordered_build = if node.with_parents.is_empty() {
                    vec![node.main]
                } else {
                    node.with_parents.push(node.main);
                    node.with_parents
                        .sort_by(|a, b| Rule::specificity(&a.rule, &b.rule));
                    node.with_parents
                };
                if has_css {
                    css_nodes.push(ordered_build.iter().map(|entry| entry.css).collect());
                }
                let ordered = ordered_build.into_iter().map(|entry| entry.rule).collect();
                Node {
                    ordered,
                    part: node.part,
                }
            })
            .collect();
        let css = has_css.then(|| css_nodes.into_boxed_slice());
        (
            defaults,
            Trie {
                nodes,
                children,
                css,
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
            .find(|r| &r.rule.parents == parents)
        {
            existing.overwrite(depth, rule);
            return;
        }
        let mut css = target.main.css;
        let foreground = if let Some(id) = rule.foreground_css {
            css.set_foreground(Some(id));
            None
        } else if rule.foreground.is_some() {
            css.set_foreground(None);
            rule.foreground
        } else {
            target.main.rule.foreground
        };
        let background = if let Some(id) = rule.background_css {
            css.set_background(Some(id));
            None
        } else if rule.background.is_some() {
            css.set_background(None);
            rule.background
        } else {
            target.main.rule.background
        };
        target.with_parents.push(BuildRule {
            rule: Rule {
                depth,
                parents: parents.clone(),
                font_style: rule.font_style.or(target.main.rule.font_style),
                foreground,
                background,
            },
            css,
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
            [only] if only.parents.is_empty() => Some((0, only)),
            rules => rules
                .iter()
                .enumerate()
                .find(|(_, rule)| rule.matches(outer.iter().rev().copied())),
        };
        if let Some((rule_index, rule)) = matched {
            style.font = rule.font_style.unwrap_or(style.font);
            if let Some(css_nodes) = &self.css {
                apply_colors_css(rule, css_nodes[index][rule_index], style);
            } else {
                style.foreground = rule.foreground.unwrap_or(style.foreground);
                style.background = rule.background.unwrap_or(style.background);
            }
        }
    }
}
