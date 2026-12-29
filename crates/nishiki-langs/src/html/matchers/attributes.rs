//! Attribute name matchers for HTML, SVG, and MathML, plus `<script>` `type`
//! checks.

use super::contains;
use crate::{
    classes::{is_ascii_space, is_word},
    html::{
        engine::{Hit, Lexer, Pattern},
        state::AttributeRule,
        words,
    },
    html_words, utf8,
};

/// The attribute lists of a namespace.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Attributes {
    Html,
    Svg,
    Math,
}

impl Lexer<'_> {
    /// The patterns of the attribute list `which` at `p`.
    /// A name of a list is the whole of the longest run of `[-:\w]` that starts
    /// at `p`, as the lookahead after the name requires.
    /// Any other name is `[^>\s]+`.
    pub(super) fn attribute_patterns(&self, p: usize, which: Attributes) -> Option<Hit> {
        if p >= self.lim || is_ascii_space(self.at(p)) || self.at(p) == b'>' {
            return None;
        }
        let mut run = p;
        while let Some((c, n)) = self.char_at(run) {
            if c == '-' || c == ':' || is_word(c) {
                run += n;
            } else {
                break;
            }
        }
        self.spend((run - p) / 8);
        let word = self.text.get(p..run).unwrap_or("");
        let attribute = |rule: AttributeRule, from: usize, to: usize| {
            Hit::new(Pattern::Attribute, p, run).with([from, to, 0, 0, 0], rule.bits())
        };
        let list = match which {
            Attributes::Html => words::HTML_ATTRIBUTES,
            Attributes::Svg => words::SVG_ATTRIBUTES,
            Attributes::Math => words::MATH_ATTRIBUTES,
        };
        if run > p {
            if contains(list, word) {
                return Some(attribute(AttributeRule::Known, p, run));
            }
            if which == Attributes::Html {
                let html_attr = if word == "style" {
                    Some(attribute(AttributeRule::Style, p, run))
                } else if let Some(rest) = word.strip_prefix("on")
                    && contains(html_words::EVENT_HANDLERS, rest)
                {
                    Some(attribute(AttributeRule::Event, p + 2, run))
                } else if let Some(rest) = word.strip_prefix("data-")
                    && !rest.is_empty()
                    && rest.bytes().all(|b| b == b'-' || b.is_ascii_lowercase())
                {
                    Some(attribute(AttributeRule::Data, p, run))
                } else if matches!(word, "align" | "bgcolor" | "border") {
                    Some(attribute(AttributeRule::Deprecated, p, run))
                } else {
                    None
                };
                if html_attr.is_some() {
                    return html_attr;
                }
            }
        }
        let mut q = p;
        while let Some((c, n)) = self.char_at(q) {
            if Self::attribute_character(c) {
                q += n;
            } else {
                break;
            }
        }
        self.spend((q - p) / 8);
        if q > p {
            Some(
                Hit::new(Pattern::Attribute, p, q)
                    .with([p, q, 0, 0, 0], AttributeRule::Unrecognized.bits()),
            )
        } else {
            let mut q = p;
            while q < self.lim && self.ws_len(q) == 0 {
                let b = self.at(q);
                if b == b'>' {
                    break;
                }
                q += utf8::char_len(b);
            }
            self.spend((q - p) / 8);
            Some(Hit::new(Pattern::AttributeIllegal, p, q.min(self.lim)))
        }
    }

    /// The HTML attribute rules at `p`, with HTML's attribute list.
    #[cfg(feature = "lang-vue")]
    pub(in crate::html) fn html_attribute(&self, p: usize) -> Option<Hit> {
        self.attribute_patterns(p, Attributes::Html)
    }

    /// The class of a character of an unrecognized attribute's name.
    fn attribute_character(c: char) -> bool {
        let code = u32::from(c);
        !(code <= 0x20
            || matches!(c, '"' | '\'' | '/' | '<' | '=' | '>')
            || (0x7f..=0x9f).contains(&code)
            || (0xfdd0..=0xfdef).contains(&code)
            || code & 0xfffe == 0xfffe)
    }

    // The type of a script.

    /// The end of a JavaScript type at `p` (`text/javascript` and the
    /// like) that is followed by a quote, `>` or white space.
    fn javascript_type(&self, p: usize) -> bool {
        const TYPES: &[&[u8]] = &[
            b"text/javascript1.0",
            b"text/javascript1.1",
            b"text/javascript1.2",
            b"text/javascript1.3",
            b"text/javascript1.4",
            b"text/javascript1.5",
            b"text/javascript",
            b"text/x-javascript",
            b"text/jscript",
            b"text/livescript",
            b"text/ecmascript",
            b"text/x-ecmascript",
            b"text/babel",
            b"application/javascript",
            b"application/x-javascript",
            b"application/ecmascript",
            b"application/x-ecmascript",
            b"module",
        ];
        TYPES.iter().any(|word| {
            self.lit_ci(p, word).is_some_and(|after| {
                matches!(self.at(after), b'"' | b'\'' | b'>') || self.ws_len(after) > 0
            })
        })
    }

    /// `type(?=[=\s])(?!\s*=\s*(''|""|(["']?)(JavaScript)["'>\s]))` at `p`:
    /// a `type` attribute whose value is not JavaScript.
    pub(super) fn script_type_ends(&self, p: usize) -> bool {
        let Some(a) = self
            .lit_ci(p, b"type")
            .filter(|&a| self.at(a) == b'=' || self.ws_len(a) > 0)
        else {
            return false;
        };
        let q = self.skip_ws(a);
        if self.at(q) != b'=' {
            return true;
        }
        let q = self.skip_ws(q + 1);
        let empty = self.starts(q, b"''") || self.starts(q, br#""""#);
        let quoted_js = matches!(self.at(q), b'"' | b'\'') && self.javascript_type(q + 1);
        !empty && !quoted_js && !self.javascript_type(q)
    }

    /// `type\s*=\s*(["']?)text/(template|html…)["'>\s]` at `p`: a `type`
    /// attribute that names an HTML template.
    pub(super) fn script_template_ahead(&self, p: usize) -> bool {
        const NAMES: &[&[u8]] = &[
            b"x-handlebars-template",
            b"x-handlebars",
            b"x-template",
            b"ng-template",
            b"template",
            b"html",
        ];
        self.lit_ci(p, b"type")
            .map(|name| self.skip_ws(name))
            .filter(|&q| self.at(q) == b'=')
            .and_then(|q| {
                let q = self.skip_ws(q + 1);
                let q = q + usize::from(matches!(self.at(q), b'"' | b'\''));
                self.lit_ci(q, b"text/")
            })
            .is_some_and(|text| {
                NAMES.iter().any(|word| {
                    self.lit_ci(text, word).is_some_and(|after| {
                        matches!(self.at(after), b'"' | b'\'' | b'>') || self.ws_len(after) > 0
                    })
                })
            })
    }
}
