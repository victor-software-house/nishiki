//! The per-line tokenization loop, match application, and nested attribute
//! regions.

#[cfg(feature = "lang-markdown")]
use super::GiveBack;
use super::{Frame, Hit, Lexer, Pattern};
#[cfg(feature = "lang-vue")]
use crate::html::vue::VuePattern;
use crate::{
    html::{scope::S, state::Rule},
    limits::Limit,
    utf8,
};

/// The most steps in a row that do not advance.
/// Each opens or closes a rule at one byte, and a rule that repeats stops the
/// line.
/// A run is thus at most an open and a close per rule of the grammar, far
/// below this.
const MAX_STALLED: u32 = 4096;

impl Lexer<'_> {
    /// Takes matches until nothing matches at or after the position, as
    /// `TextMate` does, or a guard against a loop that does not advance stops
    /// the line.
    ///
    /// The loop dispatches on every rule.
    #[expect(
        clippy::too_many_lines,
        reason = "out of the loop, LLVM gave give_back_at a second call"
    )]
    pub(super) fn tokenize(&mut self) {
        let mut stalled = 0_u32;
        loop {
            self.spend(1);
            if self.over_budget() {
                self.cx.report.record(Limit::Work);
                self.finish();
                break;
            }
            #[cfg(feature = "lang-markdown")]
            if matches!(self.give_back, Some(GiveBack::AtRoot))
                && self.applied
                && self.frames.len() == 1
            {
                self.given_back = Some(self.pos);
                break;
            }
            let found = match self.top().rule {
                Rule::BodyCss | Rule::BodyJs => self.embedded(),
                Rule::ErbBlock | Rule::ErbLine => self.ruby(),
                Rule::BladeCommentPhpBlock
                | Rule::BladePhpBlock
                | Rule::BladePhpLineCode
                | Rule::BladeEchoTriple
                | Rule::BladeEcho
                | Rule::BladeEchoRaw
                | Rule::BladeEchoEscaped
                | Rule::BladeDirective
                | Rule::BladeDirectiveCustom
                | Rule::BladePhpSection
                | Rule::BladeAttribute => self.blade_php(),
                Rule::VueBody | Rule::VueBodyWhile | Rule::VueExpression => self.vue_embedded(),
                Rule::Root
                | Rule::Comment
                | Rule::Cdata
                | Rule::Doctype
                | Rule::DoctypeString
                | Rule::Processing
                | Rule::Tag
                | Rule::Element
                | Rule::ElementStart
                | Rule::StyleWrap
                | Rule::StyleTag
                | Rule::OpenStyle
                | Rule::ScriptWrap
                | Rule::ScriptTag
                | Rule::ScriptHead
                | Rule::ScriptAttributes
                | Rule::ScriptJsOuter
                | Rule::ScriptTemplateOuter
                | Rule::OpenScript
                | Rule::BodyTemplate
                | Rule::ScriptOtherOuter
                | Rule::BodyOther
                | Rule::Attribute
                | Rule::AttributeValue
                | Rule::AttributeValueCss
                | Rule::AttributeValueJs
                | Rule::WrapCss
                | Rule::WrapJs
                | Rule::StringPlain
                | Rule::StringCss
                | Rule::StringJs
                | Rule::JsLineComment
                | Rule::JsBlockComment
                | Rule::Region
                | Rule::ErbCommentWrap
                | Rule::ErbTagWrap
                | Rule::ErbComment
                | Rule::BladeComment
                | Rule::BladeCommentPhpWrap
                | Rule::BladeCommentPhpLine
                | Rule::BladePhpWrap
                | Rule::BladePhpLine
                | Rule::BladeArgumentsComment
                | Rule::BladeBalance
                | Rule::VueComment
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
                | Rule::VueComponent => self.search(),
            };
            let hit = match (self.give_back_at(found.as_ref()), found) {
                (Some(at), _) => {
                    let content = self.top().content;
                    self.tok(content, at);
                    self.pos = at;
                    self.given_back = Some(at);
                    break;
                }
                (None, None) => {
                    if self.over_budget() {
                        self.cx.report.record(Limit::Work);
                    }
                    self.finish();
                    break;
                }
                (None, Some(hit)) => hit,
            };
            let before = self.pos;
            self.applied = true;
            if self.apply(hit) {
                break;
            }
            if self.pos > before {
                stalled = 0;
            } else {
                stalled += 1;
                debug_assert!(
                    stalled < MAX_STALLED,
                    "the HTML lexer made no progress at byte {}",
                    self.pos
                );
                if stalled >= MAX_STALLED {
                    self.finish();
                    return;
                }
            }
        }
    }

    /// Applies a match; true when the line stops.
    fn apply(&mut self, hit: Hit) -> bool {
        match hit.pattern {
            Pattern::End => self.close(&hit),
            Pattern::Inject => self.inject(&hit),
            Pattern::ElementVoid => self.element_void(&hit),
            Pattern::EntityNamed
            | Pattern::EntityDecimal
            | Pattern::EntityHexadecimal
            | Pattern::EntityAmbiguous
            | Pattern::AttributeIllegal
            | Pattern::EqualsIllegal
            | Pattern::CommentIllegal
            | Pattern::DoctypeKeyword
            | Pattern::DoctypeWord
            | Pattern::Unquoted
            | Pattern::UnquotedCss
            | Pattern::UnquotedJs
            | Pattern::JsText
            | Pattern::ErbHash
            | Pattern::BladeMatch(_) => self.match_rule(&hit),
            #[cfg(feature = "lang-vue")]
            Pattern::Vue(VuePattern::Modifier) => self.match_rule(&hit),
            Pattern::Zero(_)
            | Pattern::Processing
            | Pattern::Comment
            | Pattern::Doctype
            | Pattern::Cdata
            | Pattern::StyleWrap
            | Pattern::ScriptWrap
            | Pattern::Tag
            | Pattern::Element
            | Pattern::StyleTag
            | Pattern::ScriptTag
            | Pattern::ScriptJs
            | Pattern::Attribute
            | Pattern::Equals
            | Pattern::Quote
            | Pattern::DoctypeQuote
            | Pattern::JsLine
            | Pattern::JsBlock
            | Pattern::Erb(_)
            | Pattern::Blade(_) => self.open(&hit),
            #[cfg(feature = "lang-vue")]
            Pattern::Vue(
                VuePattern::CommentKv
                | VuePattern::Comment
                | VuePattern::SelfClosing
                | VuePattern::Block
                | VuePattern::Element
                | VuePattern::LangGroup
                | VuePattern::TemplateTag
                | VuePattern::TemplateTagEnd
                | VuePattern::Capitalized
                | VuePattern::DirectiveControl
                | VuePattern::DirectiveOriginal
                | VuePattern::ExprString
                | VuePattern::ExprBare
                | VuePattern::AttributeDirective
                | VuePattern::AttributeString,
            ) => self.open(&hit),
        }
    }

    /// Applies the injection: the `<` is a token of its own.
    fn inject(&mut self, hit: &Hit) -> bool {
        let top = *self.top();
        self.tok(top.content, hit.start);
        self.capture(top.content, hit.start, hit.end, &[S::BadAngleBracket]);
        self.pos = self.pos.max(hit.end);
        false
    }

    /// Applies an end match; true when the line stops.
    /// A rule that opened and closed without advancing would loop, so the rest
    /// of the line is the rule's.
    fn close(&mut self, hit: &Hit) -> bool {
        let top = *self.top();
        self.tok(top.content, hit.start);
        self.end_captures(&top, hit);
        self.tok(top.name, hit.end);
        let popped = self.frames.pop().unwrap_or(top);
        self.anchor = popped.anchor;
        let advanced = hit.end > self.pos;
        if !advanced && popped.enter == Some(self.pos) {
            self.frames.push(Frame {
                content: popped.name,
                ..popped
            });
            self.tok(popped.name, self.lim);
            return true;
        }
        self.pos = self.pos.max(hit.end);
        false
    }

    /// Applies the begin of a rule; true when the line stops.
    ///
    /// A rule the depth limit keeps from opening leaves its text plain.
    /// A rule that matched nothing would match again where it did.
    /// The search therefore goes on after one character.
    /// At the end of the line no character is left, so the line stops.
    ///
    /// A pattern that names no rule leaves its text plain.
    /// A rule that opens again where it opened without advancing stops the
    /// line.
    fn open(&mut self, hit: &Hit) -> bool {
        let top = *self.top();
        self.tok(top.content, hit.start);
        let Some((rule, carried)) = self.opens(hit, &top) else {
            self.tok(top.content, hit.end);
            self.pos = self.pos.max(hit.end);
            return false;
        };
        let depth = self.frames.len();
        if self.cx.limits.depth_reached(depth - 1) {
            self.cx.report.record(Limit::Depth);
            let next = if hit.end > hit.start {
                hit.end
            } else {
                hit.start + utf8::char_len(self.at(hit.start))
            };
            let next = next.min(self.lim);
            self.tok(top.content, next);
            if next <= self.pos {
                return true;
            }
            self.pos = next;
            return false;
        }
        let advanced = hit.end > self.pos;
        let before = depth - 1;
        self.push_frame(rule, carried);
        let frame = *self.top();
        self.begin_captures(hit, &frame, &top);
        self.tok(frame.name, hit.end);
        self.anchor = Some(hit.end);
        self.pos = self.pos.max(hit.end);
        if !advanced && self.loops_below(before, rule) {
            self.frames.pop();
            let node = self.top().content;
            self.tok(node, self.lim);
            true
        } else {
            false
        }
    }

    /// Applies a match rule: its text under its scopes; true when the line
    /// stops.
    /// A match that does not advance would loop, so the enclosing rule is
    /// dropped and the line stops.
    fn match_rule(&mut self, hit: &Hit) -> bool {
        let top = *self.top();
        self.tok(top.content, hit.start);
        let advanced = hit.end > self.pos;
        self.match_captures(hit, &top);
        if !advanced {
            if self.frames.len() > 1 {
                self.frames.pop();
            }
            let node = self.top().content;
            self.tok(node, self.lim);
            return true;
        }
        self.pos = self.pos.max(hit.end);
        false
    }

    /// Lexes the text `from..to` of the line with the attribute rules of
    /// `namespace`.
    /// The grammar does so for a capture group of an element's start tag.
    /// It lexes on that text alone, under `base`, and the rules it leaves open
    /// end with it.
    pub(in crate::html) fn region(&mut self, from: usize, to: usize, base: u32, carried: u32) {
        if from >= to {
            return;
        }
        let top = *self.top();
        let (lim, lf, pos, anchor) = (self.lim, self.lf, self.pos, self.anchor);
        let depth = self.frames.len();
        self.frames.push(Frame {
            rule: Rule::Region,
            enter: None,
            anchor: None,
            name: base,
            content: base,
            carried,
            ..top
        });
        self.tok(top.content, from);
        self.lim = to;
        self.lf = false;
        self.pos = from;
        self.anchor = None;
        self.next_lt.set((usize::MAX, None));
        self.next_erb.set((usize::MAX, None));
        self.tokenize();
        self.tok(self.top().content, to);
        self.frames.truncate(depth);
        self.lim = lim;
        self.lf = lf;
        self.pos = pos;
        self.anchor = anchor;
        self.next_lt.set((usize::MAX, None));
        self.next_erb.set((usize::MAX, None));
        self.last = self.last.max(to);
    }
}
