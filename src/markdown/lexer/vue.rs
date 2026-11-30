//! Vue fence injections and Vue fence body continuation inside Markdown.

use super::super::block;
use super::super::captures::Captures;
use super::super::state::{Container, Fence};
use super::super::text::{Cx, LineFacts};
use super::embed::embedded_language;
use super::{Frame, Lexer, Rule};
use crate::arena::{Arena, ROOT};
#[cfg(any(feature = "lang-html", feature = "lang-html-derivative"))]
use crate::html as html_lexer;
use crate::language::{Context, Halt, Line, StopReason, Stopped};
use crate::limits::Finished;
use crate::{Language, vue};

impl Lexer<'_> {
    /// Whether a fence run may start at `p`, where `^` or `\G` holds.
    /// Only there can [`Self::vue_fence_ahead`] find a `vue` fence.
    #[inline(never)]
    pub(super) fn vue_fence_may_open(&self, p: usize) -> bool {
        if !(p == 0 || self.anchor == Some(p)) {
            return false;
        }
        let end = self.limit.min(self.line.len());
        let bytes = &self.line.as_bytes()[..end];
        let mut at = p;
        while let Some(&b) = bytes.get(at) {
            if matches!(b, b' ' | b'\t') {
                at += 1;
            } else if b < 0x80 && !matches!(b, 0x0b..=0x0d) {
                return matches!(b, b'`' | b'~');
            } else {
                let cx = cx!(self);
                return matches!(cx.get(cx.skip_space(at)), Some(b'`' | b'~'));
            }
        }
        false
    }

    /// Whether a `vue` fence opens at the cursor inside the body of a fence
    /// in `lang`.
    /// The body then leaves the line to [`Self::find`], whose fence rule opens
    /// it.
    ///
    /// Vue's `markdown-vue` grammar adds its fence as an injection.
    /// The injection applies in every rule of the document.
    /// That covers each embedded language's rules, Vue's own included.
    /// It wins over the rule's patterns that match at the same place.
    ///
    /// The new fence sits on the scopes of the innermost text.
    /// Inside a block that another language lexes, that language's scopes hold
    /// it.
    /// So the body's content is set to them here.
    ///
    /// A Vue body has no content scope.
    /// So `check_whiles` sets it back to the body's name on the next line.
    /// Any other body's `while` rule fails at every fence line.
    /// So the new fence closes only with the body, and the body keeps no
    /// content it was set to.
    #[cold]
    #[inline(never)]
    pub(super) fn vue_fence_ahead(&mut self, lang: Language) -> bool {
        let Some(body) = self.frames.len().checked_sub(1) else {
            return false;
        };
        let mut captures = Captures::new();
        let cx = cx!(self);
        if block::vue_fence_open(&cx, self.pos, &mut captures).is_none() {
            return false;
        }
        let state = self.frames[body].carried;
        self.frames[body].content = match lang {
            Language::Vue => vue::innermost_stack(self.arena, state),
            #[cfg(feature = "lang-html")]
            Language::Html => html_lexer::innermost_stack(self.arena, state),
            #[cfg(feature = "lang-html-derivative")]
            Language::HtmlDerivative if state != ROOT => {
                html_lexer::innermost_stack(self.arena, state)
            }
            _ if state == ROOT => self.frames[body].content,
            _ => self.arena.frame(state).stack,
        };
        true
    }

    /// Resumes the line at `at`, where the fence's language stopped for a
    /// `vue` fence ([`lex_to_vue_fence`]).
    /// The language reached `state` there, and the body keeps it.
    ///
    /// vscode-textmate puts `\G` at `at`, the end of the rule's begin match.
    /// So the fence opens there, over the language's scopes
    /// ([`Self::vue_fence_ahead`]).
    pub(super) fn open_vue_fence_at(&mut self, at: usize, state: u32) {
        let Some(&Frame {
            rule: Rule::Open(container),
            content,
            carried,
            state: kept,
            ..
        }) = self.frames.last()
        else {
            return;
        };
        let Some(lang) = embedded_language(Rule::Open(container)) else {
            return;
        };
        self.keep_body_state(container, content, carried, kept, state);
        self.last = at;
        self.pos = at;
        self.anchor = Some(at);
        self.vue_fence_ahead(lang);
    }
}

/// Lexes a fence's line in a language of [`halts_at_vue_fence`].
/// The line stops where a `vue` fence opens, if [`block::vue_fence_later`]
/// finds one may.
///
/// Out of line, it keeps that test out of `step`.
/// Inlined there, `step` ran 0.46% more of Markdown's instructions
/// (Callgrind, 2026-11-12).
#[inline(never)]
pub(super) fn lex_halting_fence(
    cx: &mut Context<'_>,
    lang: Language,
    line: Line<'_>,
    state: u32,
    facts: &LineFacts,
) -> (Finished, Option<usize>) {
    let window = Cx {
        line: line.text.as_bytes(),
        end: line.text.len(),
        anchor: None,
        facts,
    };
    if block::vue_fence_later(&window, line.start) {
        return lex_to_vue_fence(cx, lang, line, state, facts);
    }
    (lang.lex_embedded(cx, line, state), None)
}

/// Whether `lang`'s lexer stops where a rule begins before a `vue` fence
/// ([`Halt::anchored`]).
/// Only fence lines in those languages pay for [`block::vue_fence_later`].
/// On every fence line, that test cost Markdown 2% (Callgrind, 2026-11-12).
/// Each of them is the body of a fence, which the injection reaches.
pub(super) const fn halts_at_vue_fence(lang: Language) -> bool {
    matches!(
        lang,
        Language::TypeScript | Language::JavaScript | Language::Jsx | Language::Tsx
    )
}

/// The `vue` fence of Shiki's `markdown-vue` injection, as a halt of the
/// fence's language.
/// It contains only where a rule of the language has begun
/// ([`Halt::anchored`]).
struct VueFence<'a> {
    facts: &'a LineFacts,
}

impl Halt for VueFence<'_> {
    fn first(&self, _: &[u8], _: usize, _: usize) -> Option<usize> {
        None
    }

    fn anchored(&self, s: &[u8], p: usize) -> bool {
        let cx = Cx {
            line: s,
            end: s.len(),
            anchor: Some(p),
            facts: self.facts,
        };
        block::vue_fence_open(&cx, p, &mut Captures::new()).is_some()
    }
}

/// Lexes a fence's line in `lang` up to where a `vue` fence opens, if one
/// does.
/// The scratch then marks the stop for [`Lexer::hand_back`].
///
/// It costs a call at each rule the language opens, so only a line that
/// [`block::vue_fence_later`] passes takes it.
#[cold]
#[inline(never)]
fn lex_to_vue_fence(
    cx: &mut Context<'_>,
    lang: Language,
    line: Line<'_>,
    state: u32,
    facts: &LineFacts,
) -> (Finished, Option<usize>) {
    let halt = VueFence { facts };
    match lang.lex_until(cx, line, state, &halt, None) {
        Some((
            finished,
            Some(Stopped {
                at,
                reason: StopReason::Halt,
            }),
        )) => {
            cx.scratch.markdown.vue_fence = true;
            (finished, Some(at))
        }
        #[cfg(feature = "_rule-engine")]
        Some((
            finished,
            Some(Stopped {
                at,
                reason: StopReason::PopHost,
            }),
        )) => (finished, Some(at)),
        Some((finished, None)) => (finished, None),
        None => (lang.lex_embedded(cx, line, state), None),
    }
}

/// Whether the Vue body at `index` of `frames` goes on at `pos`.
/// When it does not, the fence's closing rule matches there.
/// It sets `anchor` to `pos` when `\G` is there.
///
/// - The body's content goes back to its name. A nested fence may have set it
///   to the scopes of the innermost text (`Lexer::vue_fence_ahead`).
/// - The fence's begin ends in a run of anything but a backtick or a tilde,
///   which takes the line feed. vscode-textmate then puts `\G` at the start of
///   a line that starts with the fence's rule on top, where Vue is outside
///   every rule. The `while` rules of the containers outside move it.
/// - With a container open inside the body, only the `while` rule of a Vue
///   script body can end it, and the containers inside close with it.
/// - Otherwise the fence's closing rule ends the body where Vue is outside
///   every rule.
///
/// It takes the fields it changes instead of the lexer.
/// So `check_whiles`, which calls it in a loop, keeps the lexer's other fields
/// in registers around the call.
#[cold]
#[inline(never)]
pub(super) fn vue_body_line(
    cx: &Cx<'_>,
    arena: &Arena,
    frames: &mut Vec<Frame>,
    anchor: &mut Option<usize>,
    index: usize,
    pos: usize,
) -> bool {
    let Some(body) = frames.get_mut(index) else {
        return true;
    };
    body.content = body.name;
    let carried = body.carried;
    let anchored = frames.last().is_some_and(|top| {
        matches!(top.rule, Rule::Open(Container::Body(Language::Vue)))
            && vue::at_root(arena, top.carried)
    });
    if anchored && anchor.is_none() {
        *anchor = Some(pos);
    }
    if index + 1 < frames.len() {
        if !vue::while_holds(arena, carried, cx.line, pos) {
            frames.truncate(index + 1);
        }
        return true;
    }
    if !vue::at_root(arena, carried) {
        return true;
    }
    let fence = index
        .checked_sub(1)
        .and_then(|outer| frames.get(outer))
        .map_or(0, |outer| outer.carried);
    let mut captures = Captures::new();
    block::fence_close(cx, pos, Fence::from_carried(fence), &mut captures).is_none()
}
