//! End-pattern matchers for HTML, ERB, Blade, and Vue rules.

use super::super::engine::{Hit, Lexer, Pattern};
use super::super::state::{self, ElementClass, Rule, TagClass, TagRule};
use crate::case_fold;
use crate::classes::is_space;

impl Lexer<'_> {
    /// No end pattern: without the `lang-vue` feature no rule is Vue's, and
    /// a build without Vue keeps none of Vue's code.
    #[cfg(not(feature = "lang-vue"))]
    #[expect(
        clippy::unused_self,
        reason = "it takes `self` as the Vue build's method does, so the call sites need no cfg"
    )]
    fn vue_end_at(&self, _rule: Rule, _p: usize) -> Option<Hit> {
        None
    }

    fn zero(p: usize) -> Hit {
        Hit::new(Pattern::End, p, p)
    }

    /// The end pattern of `rule` at `p`.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per rule, in the order of the grammar"
    )]
    pub(super) fn end_at(&self, rule: Rule, p: usize) -> Option<Hit> {
        let b = self.at(p);
        let one = |len: usize| Hit::new(Pattern::End, p, p + len);
        match rule {
            Rule::Root
            | Rule::BodyCss
            | Rule::BodyJs
            | Rule::Region
            | Rule::ErbBlock
            | Rule::ErbLine => None,
            Rule::Comment => self.starts(p, b"-->").then(|| one(3)),
            Rule::Cdata => self.starts(p, b"]]>").then(|| one(3)),
            Rule::Doctype | Rule::OpenStyle | Rule::OpenScript => (b == b'>').then(|| one(1)),
            Rule::DoctypeString => (b == b'"').then(|| one(1)),
            Rule::Processing => self.starts(p, b"?>").then(|| one(2)),
            Rule::Tag => {
                let rule = TagClass::from_bits(state::carried_bits(self.top().carried)).rule;
                match rule {
                    TagRule::Start | TagRule::End | TagRule::CustomEnd => {
                        (b == b'>').then(|| one(1))
                    }
                    TagRule::Void | TagRule::CustomStart => {
                        if b == b'>' {
                            Some(one(1))
                        } else {
                            self.starts(p, b"/>").then(|| one(2))
                        }
                    }
                    TagRule::Unrecognized | TagRule::Derivative => {
                        if b == b'>' {
                            Some(one(1))
                        } else if self.starts(p, b"/>") {
                            Some(one(2))
                        } else {
                            self.starts(p, b" />").then(|| one(3))
                        }
                    }
                }
            }
            Rule::Element => self.element_end(p),
            Rule::ElementStart => {
                let root = ElementClass::from_bits(state::carried_bits(self.top().carried)).root;
                if b == b'>' {
                    Some(one(1))
                } else if !root && self.starts(p, b"/>") {
                    Some(Self::zero(p))
                } else {
                    None
                }
            }
            Rule::StyleWrap | Rule::ScriptWrap => {
                if self.g(p) {
                    return None;
                }
                let mut q = p;
                while matches!(self.at(q), b' ' | b'\t') {
                    q += 1;
                }
                self.spend((q - p) / 8);
                if q == self.lim {
                    Some(Hit::new(Pattern::End, p, self.end_pos()))
                } else {
                    Some(Self::zero(p))
                }
            }
            Rule::StyleTag => {
                let name = self.lit_ci(p, b"</style")?;
                let gt = self.skip_ws(name);
                (self.at(gt) == b'>')
                    .then(|| Hit::new(Pattern::End, p, gt + 1).with([p + 2, name, gt, 0, 0], 0))
            }
            Rule::ScriptTag => {
                let name = self.lit_ci(p, b"/script")?;
                (self.at(name) == b'>').then(|| one(name + 1 - p))
            }
            Rule::ScriptHead => (b == b'/').then(|| Self::zero(p)),
            Rule::ScriptAttributes => {
                (b == b'>' || self.script_type_ends(p)).then(|| Self::zero(p))
            }
            Rule::ScriptJsOuter | Rule::ScriptTemplateOuter | Rule::ScriptOtherOuter => {
                (b == b'<' && self.lit_ci(p + 1, b"/script").is_some()).then(|| one(1))
            }
            Rule::BodyTemplate | Rule::BodyOther => {
                self.lit_ci(p, b"</script").map(|_| Self::zero(p))
            }
            Rule::Attribute => {
                let q = self.skip_ws(p);
                (q < self.lim && self.at(q) != b'=').then(|| Self::zero(p))
            }
            Rule::AttributeValue | Rule::AttributeValueCss | Rule::AttributeValueJs => {
                self.value_end(p)
            }
            Rule::WrapCss | Rule::WrapJs => (!self.g(p)).then(|| Self::zero(p)),
            Rule::StringPlain | Rule::StringCss | Rule::StringJs => {
                (u32::from(b) == self.top().carried).then(|| one(1))
            }
            Rule::JsLineComment => {
                if u32::from(b) == self.top().carried {
                    Some(Self::zero(p))
                } else {
                    (p == self.lim && self.lf).then(|| one(1))
                }
            }
            Rule::JsBlockComment => {
                if u32::from(b) == self.top().carried {
                    Some(Self::zero(p))
                } else {
                    self.starts(p, b"*/").then(|| one(2))
                }
            }
            Rule::ErbCommentWrap | Rule::ErbTagWrap => self.erb_wrap_end(p),
            Rule::ErbComment => self.starts(p, b"%>").then(|| one(2)),
            Rule::BladeComment
            | Rule::BladeCommentPhpWrap
            | Rule::BladeCommentPhpBlock
            | Rule::BladeCommentPhpLine
            | Rule::BladePhpWrap
            | Rule::BladePhpBlock
            | Rule::BladePhpLine
            | Rule::BladePhpLineCode
            | Rule::BladeEchoTriple
            | Rule::BladeEcho
            | Rule::BladeEchoRaw
            | Rule::BladeEchoEscaped
            | Rule::BladeDirective
            | Rule::BladeDirectiveCustom
            | Rule::BladeArgumentsComment
            | Rule::BladeBalance
            | Rule::BladePhpSection
            | Rule::BladeAttribute => self.blade_end_at(rule, p),
            Rule::VueComment
            | Rule::VueCommentKeyValue
            | Rule::VueSelfClosing
            | Rule::VueBlock
            | Rule::VueElement
            | Rule::VueTagStuff
            | Rule::VueScriptTagStuff
            | Rule::VueStyleTagStuff
            | Rule::VueScriptStuff
            | Rule::VueStyleStuff
            | Rule::VueLangGroup
            | Rule::VueTemplateBody
            | Rule::VueTemplateTag
            | Rule::VueTemplateTagEnd
            | Rule::VueCapitalized
            | Rule::VueCapitalizedAttributes
            | Rule::VueDirective
            | Rule::VueExpressionString
            | Rule::VueExpressionBare
            | Rule::VueBody
            | Rule::VueBodyWhile
            | Rule::VueExpression
            | Rule::VueComponent => self.vue_end_at(rule, p),
        }
    }

    /// `(?!\G)(\s*$\n)?`: the end of the rule that wraps an ERB comment or
    /// code, or Blade's PHP.
    /// The end takes the blanks and line feed that end its line.
    pub(in crate::html) fn erb_wrap_end(&self, p: usize) -> Option<Hit> {
        if self.g(p) {
            return None;
        }
        let end = self.end_pos();
        if self.lf && self.skip_ws(p) == end {
            Some(Hit::new(Pattern::End, p, end))
        } else {
            Some(Self::zero(p))
        }
    }

    /// `(?<=[^=\s])(?!\s*=)|(?=/?>)`: the end of an attribute's value.
    fn value_end(&self, p: usize) -> Option<Hit> {
        let b = self.at(p);
        if b == b'>' || self.starts(p, b"/>") {
            return Some(Self::zero(p));
        }
        let before = self.char_before(p)?;
        if before == '=' || is_space(before) {
            return None;
        }
        let q = self.skip_ws(p);
        (self.at(q) != b'=').then(|| Self::zero(p))
    }

    /// `(?i)(</)(\2)\s*(>)|(/>)|(?=</\w+)`: the end of an element.
    fn element_end(&self, p: usize) -> Option<Hit> {
        let top = self.top();
        let element = ElementClass::from_bits(state::carried_bits(top.carried));
        if self.at(p) == b'/' {
            return (!element.root && self.starts(p, b"/>"))
                .then(|| Hit::new(Pattern::End, p, p + 2).with([0; 5], 1));
        }
        if !self.starts(p, b"</") {
            return None;
        }
        let name_start = p + 2;
        let word = self.word(state::name(top.carried)).as_bytes();
        if let Some(name_end) = self
            .s
            .get(..self.lim)
            .and_then(|text| case_fold::reference_end(text, name_start, word))
        {
            let gt = self.skip_ws(name_end);
            if self.at(gt) == b'>' {
                return Some(
                    Hit::new(Pattern::End, p, gt + 1).with([name_start, name_end, gt, 0, 0], 0),
                );
            }
        }
        (!element.root && self.word_len(name_start).is_some())
            .then(|| Hit::new(Pattern::End, p, p).with([0; 5], 2))
    }
}
