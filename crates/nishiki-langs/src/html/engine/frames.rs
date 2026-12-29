//! Open-rule frames, reusable scratch buffers, and stack-link updates.

use std::mem;

use super::{Document, Lexer};
use crate::{
    arena,
    html::{
        blade::BladeRule,
        scope::S,
        state::{self, Injection, Rule},
    },
    limits::Limit,
};

/// An open rule.
#[derive(Clone, Copy, Debug)]
pub(in crate::html) struct Frame {
    pub(in crate::html) rule: Rule,
    /// Where the search stood when the rule opened in this line; `None` for a
    /// rule that an earlier line opened.
    pub(super) enter: Option<usize>,
    /// The `\G` position when the rule opened.
    pub(super) anchor: Option<usize>,
    /// Interned scope stack of the rule's begin and end.
    pub(in crate::html) name: u32,
    /// Interned scope stack of the rule's content.
    pub(in crate::html) content: u32,
    /// The interned state with this rule on top. A rule that a limit kept
    /// out of the arena has its parent's.
    pub(in crate::html) state: u32,
    /// What the rule carries.
    pub(in crate::html) carried: u32,
    /// Whether the injection stays out of the rule's text.
    pub(in crate::html) no_inject: bool,
    /// Whether a template's injection applies to the rule's text, and how
    /// its matches rank against the rule's own.
    pub(in crate::html) injection: Injection,
}

/// What a highlighter keeps from line to line, so that lexing a line
/// allocates nothing once the buffers have grown.
#[derive(Debug, Default)]
pub(crate) struct Scratch {
    pub(super) frames: Vec<Frame>,
    /// Buffers of frames for HTML lexers that run while another contains
    /// `frames`, one for each level of nesting.
    /// One such lexer runs a heredoc's HTML inside a Blade document's PHP.
    /// Another runs the HTML of a Markdown block in a Vue component.
    #[cfg(any(feature = "lang-blade", feature = "lang-vue"))]
    pub(super) spare: Vec<Vec<Frame>>,
    pub(super) chain: Vec<(u32, arena::Frame)>,
    /// The text of a scope name being built.
    pub(super) name: String,
}

#[cfg(any(feature = "lang-blade", feature = "lang-vue"))]
impl Scratch {
    /// A spare buffer for an HTML lexer that starts while another contains
    /// `frames`.
    #[cold]
    #[inline(never)]
    pub(super) fn spare_frames(&mut self) -> Vec<Frame> {
        self.spare.pop().unwrap_or_default()
    }

    /// Keeps `frames` for the next line where an HTML lexer that ran inside
    /// this one already gave its buffer back to `frames`.
    #[cold]
    #[inline(never)]
    pub(super) fn keep_spare(&mut self, frames: Vec<Frame>) {
        self.spare.push(frames);
    }
}

const EMPTY_FRAME: Frame = Frame {
    rule: Rule::Root,
    enter: None,
    anchor: None,
    name: 0,
    content: 0,
    state: arena::ROOT,
    carried: 0,
    no_inject: false,
    injection: Injection::ShutOut,
};

impl Lexer<'_> {
    /// Gives the frames' buffer back to the scratch for the next line.
    /// Where an HTML lexer that ran inside this one gave its own back first,
    /// this one goes to the spares.
    pub(super) fn keep_frames(&mut self) {
        let frames = mem::take(&mut self.frames);
        #[cfg(any(feature = "lang-blade", feature = "lang-vue"))]
        if self.cx.scratch.html.frames.capacity() != 0 {
            self.cx.scratch.html.keep_spare(frames);
            return;
        }
        self.cx.scratch.html.frames = frames;
    }

    pub(in crate::html) fn top(&self) -> &Frame {
        self.frames.last().unwrap_or(&EMPTY_FRAME)
    }

    /// Pushes `rule` on the stack, with the scopes of its name and content.
    pub(super) fn push_frame(&mut self, rule: Rule, carried: u32) {
        let top = *self.top();
        let (base, injection) = self.frame_links(&top, rule);
        let name = self.name_stack(base, rule, carried);
        let content = self.content_stack(name, rule, carried);
        let state = self
            .cx
            .arena
            .push(top.state, rule.code(), carried, content)
            .unwrap_or_else(|| {
                self.cx.report.record(Limit::Nodes);
                top.state
            });
        self.frames.push(Frame {
            rule,
            enter: Some(self.pos),
            anchor: self.anchor,
            name,
            content,
            state,
            carried,
            no_inject: top.no_inject || rule.shuts_out_injection(),
            injection,
        });
    }

    /// What a rule opened inside `top` takes from it.
    /// - The stack it sits on: `top`'s content. Inside a `<script>` element's
    ///   code, it also has the `source.js` that the JavaScript lexer adds to
    ///   its own stack. ERB opened there keeps it.
    /// - How a template's injection applies inside it: by ERB's selectors, or
    ///   by Blade's in a Blade document ([`Lexer::blade_links`]).
    ///
    /// Out of line, it cost HTML 124k instructions in calls.
    #[expect(
        clippy::inline_always,
        reason = "two call sites kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    pub(super) fn frame_links(&mut self, top: &Frame, rule: Rule) -> (u32, Injection) {
        if matches!(self.document, Document::Blade) {
            return self.blade_links(top.rule, top.state, top.content, top.injection, rule);
        }
        let base = if top.rule == Rule::BodyJs {
            self.path(top.content, &[S::SourceJs])
        } else {
            top.content
        };
        (base, rule.injection(top.injection))
    }

    /// [`Lexer::frame_links`] in a Blade document.
    /// - Inside a Blade rule's PHP, the stack is the PHP's
    ///   ([`Lexer::blade_base`]).
    /// - Under a sealed Blade heredoc, no rule lets the injection back in.
    ///
    /// It stays out of line, so the frame push of other documents tests the
    /// document once.
    #[cold]
    #[inline(never)]
    fn blade_links(
        &mut self,
        top_rule: Rule,
        state: u32,
        content: u32,
        parent: Injection,
        rule: Rule,
    ) -> (u32, Injection) {
        let base = if top_rule == Rule::BodyJs {
            self.path(content, &[S::SourceJs])
        } else {
            self.blade_base(top_rule, state, content)
        };
        let injection = if parent == Injection::ShutOut
            && self
                .frames
                .first()
                .is_some_and(|root| root.carried == state::ROOT_BLADE_HEREDOC_SEALED)
        {
            Injection::ShutOut
        } else {
            rule.blade_injection(parent)
        };
        (base, injection)
    }

    /// The stack a rule opened inside `top` sits on in a Blade document.
    /// Inside a Blade rule's PHP, it is the stack of the PHP's innermost open
    /// rule.
    /// That is because Blade's injection opens at any depth of the PHP.
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn blade_base(&self, rule: Rule, state: u32, content: u32) -> u32 {
        if rule.blade().is_some_and(BladeRule::holds_php) {
            let inner = self.cx.arena.frame(state).carried;
            if inner != 0 {
                return self.cx.arena.frame(inner).stack;
            }
        }
        content
    }

    /// Whether `rule`, opened last above frame `before`, repeats a rule that
    /// opened at the same position without advancing.
    pub(super) fn loops_below(&self, before: usize, rule: Rule) -> bool {
        let last = self.frames.len().saturating_sub(1);
        for (i, frame) in self
            .frames
            .get(..=before)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .rev()
        {
            if frame.enter != Some(self.pos) {
                return false;
            }
            if frame.rule == rule && i != last {
                return true;
            }
        }
        false
    }

    /// Keeps `inner` as the innermost rule's carried value.
    /// `inner` is the state of the language that rule embeds.
    /// It lasts for the rest of the line or the next one.
    pub(super) fn keep_inner(&mut self, inner: u32) {
        let top = *self.top();
        let parent = self
            .frames
            .len()
            .checked_sub(2)
            .and_then(|i| self.frames.get(i))
            .map_or(arena::ROOT, |frame| frame.state);
        let state = self
            .cx
            .arena
            .push(parent, top.rule.code(), inner, top.content)
            .unwrap_or_else(|| {
                self.cx.report.record(Limit::Nodes);
                top.state
            });
        if let Some(last) = self.frames.last_mut() {
            last.state = state;
        }
    }
}

/// Packs a name's interned id with the bits that say how to spell it.
pub(in crate::html) fn packed(bits: u32, name: u32) -> u32 {
    state::pack(bits, name)
}
