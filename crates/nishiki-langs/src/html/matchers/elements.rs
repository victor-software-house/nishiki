//! SVG and MathML tree element matchers and namespace tag tables.

use memchr::memchr;

use super::super::engine::{Hit, Lexer, Pattern};
use super::super::state::{self, Category, ElementClass, Flavor, Namespace, Rule, TagRule};
use super::super::words;
use super::contains;
use super::tags::{MAX_NAME, Side, TagName, lowered};
use crate::classes::is_word;
use crate::utf8;

impl Lexer<'_> {
    /// The end of `(([^"'>]|"[^"]*"|'[^']*')*)` from `from`, where
    /// the run of attributes stops: at a `>`, or at a quote that nothing
    /// closes.
    fn attribute_run(&self, from: usize) -> usize {
        let mut i = from;
        while i < self.lim {
            match self.at(i) {
                b'>' => break,
                quote @ (b'"' | b'\'') => {
                    match memchr(quote, self.s.get(i + 1..self.lim).unwrap_or_default()) {
                        Some(close) => i += close + 2,
                        None => break,
                    }
                }
                _ => i += 1,
            }
        }
        self.spend((i - from) / 4);
        i
    }

    /// An element's tag at `p` that opens a rule, with the attributes of
    /// the start tag when the line contains it whole: `(?:(attrs)(>))?`.
    fn element_open(
        &self,
        p: usize,
        name_start: usize,
        name_end: usize,
        class: ElementClass,
    ) -> Hit {
        let run = self.attribute_run(name_end);
        let hit = Hit::new(Pattern::Element, p, name_end);
        if run < self.lim && self.at(run) == b'>' {
            let mut hit = hit.with([name_start, name_end, name_end, run, 0], class.bits());
            hit.end = run + 1;
            return hit;
        }
        hit.with([name_start, name_end, usize::MAX, 0, 0], class.bits())
    }

    /// An element's tag at `p` that is one match: `(attrs)(/>)`.
    fn element_whole(
        &self,
        p: usize,
        name_start: usize,
        name_end: usize,
        class: ElementClass,
    ) -> Option<Hit> {
        let run = self.attribute_run(name_end);
        if run < self.lim && self.at(run) == b'>' && run > name_end && self.at(run - 1) == b'/' {
            let mut hit = Hit::new(Pattern::ElementVoid, p, run + 1);
            hit.at = [name_start, name_end, name_end, run - 1, 0];
            hit.bits = class.bits();
            return Some(hit);
        }
        None
    }

    /// An `svg` or `math` element at `p`: the root of a tree.
    pub(super) fn element_root(&self, p: usize, namespace: Namespace) -> Option<Hit> {
        let word = namespace.word();
        let (start, end) = match self.tag_name(p)? {
            TagName::Ascii {
                start,
                end,
                side: Side::Open,
            } if self
                .s
                .get(start..end)
                .is_some_and(|text| text.eq_ignore_ascii_case(word.as_bytes())) =>
            {
                (start, end)
            }
            TagName::Ascii {
                start: _,
                end: _,
                side: _,
            } => return None,
            TagName::Wide => {
                let mut buffer = [0; MAX_NAME];
                let (start, end, side, name) = self.folded_tag_name(p, &mut buffer)?;
                if side == Side::Close || name != word {
                    return None;
                }
                (start, end)
            }
        };
        let class = ElementClass {
            namespace,
            category: Category::Structure,
            flavor: Flavor::Known,
            root: true,
        };
        Some(self.element_open(p, start, end, class))
    }

    /// The patterns of an element's content: its start tag, comments and
    /// the namespace's tags.
    pub(super) fn element_patterns(&self, p: usize) -> Option<Hit> {
        let top = self.top();
        let element = ElementClass::from_bits(state::carried_bits(top.carried));
        if self.g(p) && self.char_before(p) != Some('>') {
            return Some(Hit::new(Pattern::Zero(Rule::ElementStart), p, p));
        }
        if self.at(p) != b'<' {
            return None;
        }
        if self.starts(p, b"<!--") {
            return Some(Hit::new(Pattern::Comment, p, p + 4));
        }
        if self.starts(p, b"<![CDATA[") {
            return Some(Hit::new(Pattern::Cdata, p, p + 9));
        }
        self.child_element(p, element.namespace)
            .or_else(|| self.invalid_tag(p, TagRule::Unrecognized))
    }

    /// An element inside an `svg` or `math` element, from the namespace's
    /// lists and then the tags it does not list.
    /// The patterns are `(<)(([:\w]+))(?=\s|/?>)(attrs)(/>)` and
    /// `(<)((\w[^>\s]*))(?=\s|/?>)`.
    fn child_element(&self, p: usize, namespace: Namespace) -> Option<Hit> {
        if self.at(p + 1) == b'/' {
            return None;
        }
        let mut buffer = [0; MAX_NAME];
        let listed = match self.tag_name(p) {
            Some(TagName::Ascii {
                start,
                end,
                side: _,
            }) => self
                .s
                .get(start..end)
                .and_then(|text| lowered(text, &mut buffer))
                .map(|name| (start, end, name)),
            Some(TagName::Wide) => self
                .folded_tag_name(p, &mut buffer)
                .map(|(start, end, _, name)| (start, end, name)),
            None => None,
        };
        if let Some((start, end, name)) = listed {
            let categories = match namespace {
                Namespace::Svg => SVG_LISTS,
                Namespace::Math => MATH_LISTS,
            };
            for &(category, void_list, open_list, flavor) in categories {
                let class = ElementClass {
                    namespace,
                    category,
                    flavor,
                    root: false,
                };
                if contains(void_list, name)
                    && let Some(hit) = self.element_whole(p, start, end, class)
                {
                    return Some(hit);
                }
                if contains(open_list, name) {
                    return Some(self.element_open(p, start, end, class));
                }
            }
        }
        let class = ElementClass {
            namespace,
            category: Category::Other,
            flavor: Flavor::Invalid,
            root: false,
        };
        let start = p + 1;
        let mut q = start;
        while let Some((c, n)) = self.char_at(q) {
            if c == ':' || is_word(c) {
                q += n;
            } else {
                break;
            }
        }
        let follows = |q: usize| {
            self.ws_len(q) > 0
                || self.at(q) == b'>'
                || (self.at(q) == b'/' && self.at(q + 1) == b'>')
        };
        if q > start
            && follows(q)
            && let Some(hit) = self.element_whole(p, start, q, class)
        {
            return Some(hit);
        }
        let first = self.word_len(start)?;
        let mut q = start + first;
        while q < self.lim && self.ws_len(q) == 0 {
            let b = self.at(q);
            if b == b'>' {
                break;
            }
            q += utf8::char_len(b);
        }
        let q = q.min(self.lim);
        (follows(q) && (q < self.lim || self.lf)).then(|| self.element_open(p, start, q, class))
    }
}

/// The element lists of a namespace: the category, the elements that are one
/// match, the elements that open a rule, and the flavour of both.
type Lists = (
    Category,
    &'static [&'static str],
    &'static [&'static str],
    Flavor,
);

/// The `svg` lists, in the grammar's order.
const SVG_LISTS: &[Lists] = &[
    (
        Category::Metadata,
        words::SVG_METADATA_VOID,
        words::SVG_METADATA,
        Flavor::Known,
    ),
    (
        Category::Structure,
        words::SVG_STRUCTURE_VOID,
        words::SVG_STRUCTURE,
        Flavor::Known,
    ),
    (
        Category::Inline,
        words::SVG_INLINE_VOID,
        words::SVG_INLINE,
        Flavor::Known,
    ),
    (
        Category::Object,
        words::SVG_OBJECT_VOID,
        words::SVG_OBJECT,
        Flavor::Known,
    ),
    (
        Category::Other,
        words::SVG_OTHER_VOID,
        words::SVG_OTHER,
        Flavor::Deprecated,
    ),
];

/// The `math` lists, in the grammar's order.
const MATH_LISTS: &[Lists] = &[
    (
        Category::Structure,
        words::MATH_STRUCTURE_VOID,
        words::MATH_STRUCTURE,
        Flavor::Known,
    ),
    (
        Category::Inline,
        words::MATH_INLINE_VOID,
        words::MATH_INLINE,
        Flavor::Known,
    ),
    (
        Category::Object,
        words::MATH_OBJECT_VOID,
        words::MATH_OBJECT,
        Flavor::Known,
    ),
];
