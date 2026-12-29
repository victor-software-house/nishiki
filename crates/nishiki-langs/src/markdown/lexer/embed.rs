//! Delegating embedded fence and body lines to their language lexers, and
//! handling hand-backs when a language stops early.

#[cfg(feature = "lang-vue")]
use std::mem;

#[cfg(feature = "lang-html-derivative")]
use super::html::html_give_back;
#[cfg(feature = "lang-objective-c")]
use super::objective_c;
#[cfg(feature = "lang-vue")]
use super::vue;
use super::{Lexer, Rule};
#[cfg(feature = "lang-html-derivative")]
use crate::html as html_lexer;
#[cfg(feature = "lang-vue")]
use crate::markdown::block;
#[cfg(feature = "lang-vue")]
use crate::markdown::rules;
#[cfg(feature = "lang-objective-c")]
use crate::markdown::rules::Pattern;
#[cfg(feature = "lang-vue")]
use crate::markdown::text::Cx;
use crate::{
    Language,
    arena::ROOT,
    language::{Context, Line, NO_HALTS, StopReason, Stopped, cut_tokens},
    limits::{Finished, Limit},
    markdown::{state::Container, text::LineFacts},
};

impl Lexer<'_> {
    /// Takes the rest of the line, or of the capture group, for the language
    /// of the open container.
    ///
    /// It takes it from the cursor, or from the line's end when the
    /// containers took the line feed too. The next line resumes from this
    /// container with the embedded lexer's new state.
    ///
    /// html-derivative in a paragraph, a heading or emphasis gives the line
    /// back after its construct, which closes the container.
    ///
    /// A fence's `while` rule puts `\G` at the start of every fence line.
    /// A `vue` fence has no `while` rule.
    /// Its lines have `\G` there only where `self.anchor` is
    /// (`vue_body_line`).
    ///
    /// It reads the four fields it needs from the top frame.
    /// It does not copy the frame.
    /// With a copy, one `Language` row's flags could change how `step`
    /// lowers it, since `step` inlines this function.
    /// Haskell's row turned it into a copy of the stack frame and a
    /// jump table.
    /// `step` then ran 2.1% more of its own instructions.
    ///
    /// [`Lexer::open_at_slot`] calls it too, out of line.
    /// The attribute keeps `step` inlining it all the same.
    #[expect(
        clippy::inline_always,
        reason = "a second call site must not move it out of `step`"
    )]
    #[inline(always)]
    pub(super) fn embedded(&mut self) -> bool {
        let start = self.pos;
        let Some((container, content, carried, kept, lang)) =
            self.frames.last().and_then(|frame| {
                let (Rule::Open(container), Some(lang)) =
                    (frame.rule, embedded_language(frame.rule))
                else {
                    return None;
                };
                Some((container, frame.content, frame.carried, frame.state, lang))
            })
        else {
            return false;
        };
        let end = self.limit.min(self.line.len());
        #[cfg(feature = "lang-vue")]
        let vue = matches!(lang, Language::Vue);
        #[cfg(not(feature = "lang-vue"))]
        let vue = false;
        #[cfg(feature = "lang-vue")]
        if end.saturating_sub(start) >= 6
            && self
                .line
                .as_bytes()
                .get(start)
                .is_some_and(|&b| matches!(b, b'`' | b'~' | b' ' | b'\t' | 0x0b..=0x0d | 0x80..))
            && rules::injects_vue_fence(container)
            && self.vue_fence_may_open(start)
            && self.vue_fence_ahead(lang)
        {
            return false;
        }
        if start >= end && !lang.reads_line_feed() && !(start == end && start > 0 && vue) {
            true
        } else {
            let start = start.min(end);
            self.emit(start, content);
            #[cfg(feature = "lang-html-derivative")]
            let span = self.span();
            let lent = self.facts.steps.lend(self.parts.limits);
            let mut cx = Context::new(
                &mut *self.scratch,
                &mut *self.parts.arena,
                &lent,
                &mut *self.parts.out,
                &mut *self.parts.report,
            )
            .with_first_token(self.first_token);
            #[cfg(feature = "lang-vue")]
            let anchored = !vue || self.anchor == Some(start);
            #[cfg(not(feature = "lang-vue"))]
            let anchored = true;
            let line = Line {
                embedded: anchored,
                ..Line::new(self.line.get(..end).unwrap_or(self.line), start)
            };
            #[cfg(feature = "lang-html-derivative")]
            let ((state, popped), back) = match html_give_back(container) {
                Some(give_back) => {
                    let (state, back) = html_lexer::lex_derivative_until(
                        &mut cx,
                        line,
                        carried,
                        span,
                        Some(give_back),
                    );
                    ((state, None), back)
                }
                None => (lex_fence(&mut cx, lang, line, carried, &self.facts), None),
            };
            #[cfg(not(feature = "lang-html-derivative"))]
            let (state, popped) = lex_fence(&mut cx, lang, line, carried, &self.facts);
            let state = self.facts.steps.take_back(state);
            #[cfg(feature = "lang-html-derivative")]
            if let Some(at) = back {
                self.give_back_at(at, start, end, container, content);
                return false;
            }
            if let Some(at) = popped {
                self.hand_back(at, end, state);
                false
            } else {
                self.last = end;
                self.pos = self.limit;
                self.keep_body_state(container, content, carried, kept, state);
                true
            }
        }
    }

    /// Keeps `state`, the state the body of `container` reached, in the body's
    /// frame.
    /// It goes in the frame's carried value, and in a state of its own where
    /// the frame keeps one (`kept`).
    ///
    /// Out of line, it cost Markdown 0.2% in calls once a fence line.
    #[expect(
        clippy::inline_always,
        reason = "with `#[inline]`, it stayed out of `step` at one codegen unit"
    )]
    #[inline(always)]
    pub(super) fn keep_body_state(
        &mut self,
        container: Container,
        content: u32,
        carried: u32,
        kept: Option<u32>,
        state: u32,
    ) {
        if state == carried {
            return;
        }
        if kept.is_none() {
            if let Some(top) = self.frames.last_mut() {
                top.carried = state;
            }
        } else {
            let below = self
                .frames
                .iter()
                .rev()
                .skip(1)
                .find_map(|frame| frame.state);
            match self
                .parts
                .arena
                .push(below.unwrap_or(ROOT), container.code(), state, content)
            {
                Some(pushed) => {
                    if let Some(top) = self.frames.last_mut() {
                        top.carried = state;
                        top.state = Some(pushed);
                    }
                }
                None => self.parts.report.record(Limit::Nodes),
            }
        }
    }

    /// Takes the line back at `at`, where the fence's language stopped.
    /// The language reached `state` there.
    ///
    /// A language stops for one of three reasons, the first two of which mark
    /// the scratch:
    ///
    /// - A `vue` fence opens where one of its rules began
    ///   (`vue::lex_to_vue_fence`).
    /// - A `$base` slot of an Objective-C fence takes the line
    ///   (`objective_c::lex_with_root`).
    /// - The language pops the fence's body.
    #[cold]
    #[inline(never)]
    #[cfg_attr(
        not(any(feature = "lang-objective-c", feature = "lang-vue")),
        expect(
            unused_variables,
            reason = "only an Objective-C fence's slot and a `vue` fence read the state"
        )
    )]
    fn hand_back(&mut self, at: usize, end: usize, state: u32) {
        #[cfg(feature = "lang-vue")]
        if mem::take(&mut self.scratch.markdown.vue_fence) {
            self.open_vue_fence_at(at, state);
            return;
        }
        #[cfg(feature = "lang-objective-c")]
        if let Some(slot) = self.scratch.markdown.slot.take() {
            let definition = (slot.pattern == Pattern::LinkDefinition)
                .then(|| self.scratch.markdown.definition.as_deref().copied())
                .flatten();
            self.open_at_slot(at, slot, definition.as_ref(), state);
            return;
        }
        self.pop_body(at, end);
    }

    /// Pops the fence's body where its language stopped at `at`, at its root,
    /// without advancing ([`Language::pops_host`]).
    /// vscode-textmate pops the innermost rule there, the body.
    /// The rest of the line, up to `end`, sits on the fence instead of the
    /// tokens the language gave it.
    /// The fence's next line opens the body again, as its rule does.
    #[cold]
    #[inline(never)]
    fn pop_body(&mut self, at: usize, end: usize) {
        cut_tokens(self.parts.out, self.first_token, at);
        self.last = at;
        if let Some(frame) = self.frames.pop() {
            self.anchor = frame.saved_anchor;
        }
        if let Some(fence) = self.frames.last() {
            self.emit(end, fence.content);
        }
        self.pos = self.limit;
    }
}

/// Lexes a fence's line in `lang` from `state`, and returns where the
/// language gave the line back, if it did.
///
/// A language that [`Language::pops_host`] names can pop the fence's body.
/// A `$base` slot of Objective-C can take the line for Markdown's root
/// patterns (`objective_c::lex_with_root`).
/// `facts` are the line's, for those patterns.
#[expect(
    clippy::inline_always,
    reason = "out of line at one codegen unit, its call on every fence line cost Markdown 0.4%"
)]
#[inline(always)]
fn lex_fence(
    cx: &mut Context<'_>,
    lang: Language,
    line: Line<'_>,
    state: u32,
    facts: &LineFacts,
) -> (Finished, Option<usize>) {
    if lang.pops_host() {
        lex_popping(cx, lang, line, state, facts)
    } else {
        #[cfg(feature = "lang-objective-c")]
        if matches!(lang, Language::ObjectiveC) {
            return objective_c::lex_with_root(cx, line, state, facts);
        }
        #[cfg(feature = "lang-vue")]
        if vue::halts_at_vue_fence(lang) {
            return vue::lex_halting_fence(cx, lang, line, state, facts);
        }
        (lang.lex_embedded(cx, line, state), None)
    }
}

/// Lexes a fence's line in a language that can pop the fence's body, through
/// [`Language::lex_until`].
/// Uses a halt that never matches, or a `vue` fence halt when one may open
/// later on the line.
/// The halt lets the language report the pop ([`StopReason::PopHost`]).
/// It costs a call at each byte the language tries at its root.
#[cold]
#[inline(never)]
#[cfg_attr(
    not(feature = "lang-vue"),
    expect(unused_variables, reason = "only a `vue` fence halt reads `facts`")
)]
fn lex_popping(
    cx: &mut Context<'_>,
    lang: Language,
    line: Line<'_>,
    state: u32,
    facts: &LineFacts,
) -> (Finished, Option<usize>) {
    #[cfg(feature = "lang-vue")]
    {
        let window = Cx {
            line: line.text.as_bytes(),
            end: line.text.len(),
            anchor: None,
            facts,
        };
        if block::vue_fence_later(&window, line.start) {
            return vue::lex_to_vue_fence(cx, lang, line, state, facts);
        }
    }
    let (never, _) = NO_HALTS;
    match lang.lex_until(cx, line, state, never, None) {
        Some((
            finished,
            Some(Stopped {
                at,
                reason: StopReason::PopHost,
            }),
        )) => (finished, Some(at)),
        Some((
            finished,
            Some(Stopped {
                reason: StopReason::Halt,
                at: _,
            })
            | None,
        )) => (finished, None),
        None => (lang.lex_embedded(cx, line, state), None),
    }
}

/// Whether a language's lexer takes the rest of each line inside `rule`.
/// Its answer matches [`embedded_language`].
///
/// It reads only the rule's container and builds no `Language`.
/// `step` tests it before every match.
/// Its lowering must not depend on the `Language` table.
///
/// With `embedded_language` there, one `Language` row's flags could change
/// that lowering.
/// Batch's row turned the bit mask into a copy of the frame and a jump table.
/// `step` then ran 2.2% more of its own instructions.
pub(super) const fn embeds(rule: Rule) -> bool {
    match rule {
        Rule::Open(Container::Body(lang)) => !matches!(lang, Language::Markdown),
        #[cfg(feature = "lang-html")]
        Rule::Open(Container::BodyPhp) => true,
        #[cfg(feature = "lang-yaml")]
        Rule::Open(Container::FrontMatterBody) => true,
        #[cfg(feature = "lang-html-derivative")]
        Rule::Open(
            Container::HtmlRawBody
            | Container::HtmlBlock
            | Container::HtmlInline
            | Container::HtmlWrap,
        ) => true,
        Rule::Open(_) | Rule::Capture(_) => false,
    }
}

/// The language whose lexer takes the rest of each line inside `rule`: an
/// embedded fence's, YAML in front matter, or html-derivative in HTML. A
/// `markdown` fence takes Markdown's own rules instead.
pub(super) fn embedded_language(rule: Rule) -> Option<Language> {
    match rule {
        Rule::Open(Container::Body(lang)) => (lang != Language::Markdown).then_some(lang),
        #[cfg(feature = "lang-html")]
        Rule::Open(Container::BodyPhp) => Some(Language::Html),
        #[cfg(feature = "lang-yaml")]
        Rule::Open(Container::FrontMatterBody) => Some(Language::Yaml),
        #[cfg(feature = "lang-html-derivative")]
        Rule::Open(
            Container::HtmlRawBody
            | Container::HtmlBlock
            | Container::HtmlInline
            | Container::HtmlWrap,
        ) => Some(Language::HtmlDerivative),
        Rule::Open(_) | Rule::Capture(_) => None,
    }
}
