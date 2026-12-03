//! SVG and MathML element tag scopes and start/void/end captures.

use super::super::engine::{Frame, Hit, Lexer, Part, packed};
use super::super::scope::S;
use super::super::state::{ElementClass, Flavor, Namespace, Rule, carried_bits, name};

impl Lexer<'_> {
    /// The scopes of an element's tag text on `base`: `meta.tag.…` for the
    /// `tag` (`start`, `end` or `void`).
    fn element_tag(&mut self, base: u32, element: ElementClass, word: u32, tag: &str) -> u32 {
        if element.flavor == Flavor::Invalid {
            let scope = match tag {
                "start" => S::TagOtherInvalidStart,
                "end" => S::TagOtherInvalidEnd,
                _ => S::TagOtherInvalidVoid,
            };
            return self.path(base, &[scope]);
        }
        let suffix = match tag {
            "start" => ".start.html",
            "end" => ".end.html",
            _ => ".void.html",
        };
        if element.root {
            return self.dynamic(
                base,
                &[
                    Part::Lit("meta.tag."),
                    Part::Lit(element.category.word()),
                    Part::Lit("."),
                    Part::Name(word),
                    Part::Lit(suffix),
                ],
            );
        }
        self.dynamic(
            base,
            &[
                Part::Lit("meta.tag."),
                Part::Lit(element.category.word()),
                Part::Lit("."),
                Part::Lit(element.namespace.word()),
                Part::Lit("."),
                Part::Name(word),
                Part::Lit(suffix),
            ],
        )
    }

    /// The scopes of an element's tag name on the tag's stack.
    fn element_name(&mut self, tag: u32, element: ElementClass) -> u32 {
        match element.flavor {
            Flavor::Known => self.path(tag, &[S::NameTag]),
            Flavor::Deprecated => self.path(tag, &[S::NameTag, S::Deprecated]),
            Flavor::Invalid => self.path(tag, &[S::NameTag, S::UnrecognizedTag]),
        }
    }

    /// The code of the attribute rules a [`Rule::Region`] runs.
    fn region_carried(element: ElementClass) -> u32 {
        match element.namespace {
            Namespace::Svg => 1,
            Namespace::Math => 2,
        }
    }

    /// The begin of an element that opens a rule: the tag's text, and the
    /// attributes of a start tag the line contains whole.
    pub(super) fn element_begin_captures(&mut self, hit: &Hit, frame: &Frame) {
        let base = frame.name;
        let element = ElementClass::from_bits(hit.bits);
        let [name_start, name_end, attributes_start, attributes_end, _] = hit.at;
        let word = name(frame.carried);
        let tag = self.element_tag(base, element, word, "start");
        let bracket = self.path(tag, &[S::TagBegin]);
        self.capture_stack(base, hit.start, name_start, bracket);
        let name_stack = self.element_name(tag, element);
        self.capture_stack(base, name_start, name_end, name_stack);
        if attributes_start != usize::MAX {
            self.region(
                attributes_start,
                attributes_end,
                base,
                Self::region_carried(element),
            );
            let close = self.path(tag, &[S::TagEnd]);
            self.capture_stack(base, attributes_end, hit.end, close);
        }
    }

    /// An element that is one match: a start tag with the attributes and
    /// the `/>` of the line.
    pub(in crate::html) fn element_void(&mut self, hit: &Hit) -> bool {
        let top = *self.top();
        self.tok(top.content, hit.start);
        let element = ElementClass::from_bits(hit.bits);
        let [name_start, name_end, attributes_start, attributes_end, _] = hit.at;
        let word = self.intern(name_start, name_end);
        let base = self.name_stack(top.content, Rule::Element, packed(hit.bits, word));
        let tag = self.element_tag(base, element, word, "void");
        let bracket = self.path(tag, &[S::TagBegin]);
        self.capture_stack(base, hit.start, name_start, bracket);
        let name_stack = self.element_name(tag, element);
        self.capture_stack(base, name_start, name_end, name_stack);
        self.region(
            attributes_start,
            attributes_end,
            base,
            Self::region_carried(element),
        );
        let close = self.path(tag, &[S::TagEnd]);
        self.capture_stack(base, attributes_end, hit.end, close);
        self.pos = self.pos.max(hit.end);
        false
    }

    /// The end of an element: its end tag, the `/>` of an unfinished start
    /// tag, or the lookahead for any end tag.
    /// For `(</)(\2)\s*(>)` the name in the scope is the end tag's own, as `$2`
    /// of the end pattern.
    /// For `(/>)` group 2 did not match, so `$2` is empty.
    pub(super) fn element_end_captures(&mut self, top: &Frame, hit: &Hit) {
        let base = top.name;
        let element = ElementClass::from_bits(carried_bits(top.carried));
        let [name_start, name_end, gt, ..] = hit.at;
        match hit.bits {
            0 => {
                let word = self.intern(name_start, name_end);
                let tag = self.element_tag(base, element, word, "end");
                let bracket = self.path(tag, &[S::TagBegin]);
                self.capture_stack(base, hit.start, name_start, bracket);
                let name_stack = self.element_name(tag, element);
                self.capture_stack(base, name_start, name_end, name_stack);
                self.capture_stack(base, name_end, gt, tag);
                let close = self.path(tag, &[S::TagEnd]);
                self.capture_stack(base, gt, hit.end, close);
            }
            1 => {
                let tag = self.element_tag(base, element, 0, "end");
                let close = self.path(tag, &[S::TagEnd]);
                self.capture_stack(base, hit.start, hit.end, close);
            }
            _ => {}
        }
    }
}
