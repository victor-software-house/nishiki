//! Objective-C fence `$base` slots, where Markdown's root patterns can take
//! the line back.

use super::super::captures::Captures;
use super::super::root::{Definition, RootPatterns, Slot};
use super::super::text::LineFacts;
use super::embed::embeds;
use super::{Frame, Hit, Lexer, Rule};
use crate::language::{Context, Line, StopReason, Stopped};
use crate::limits::Finished;
use crate::objective_c;

impl Lexer<'_> {
    /// Opens the root pattern of Markdown that took a `$base` slot of an
    /// Objective-C fence at `at`.
    ///
    /// vscode-textmate pushes that rule onto the fence language's stack.
    /// So the fence's frame keeps the language's state, `state`.
    /// The rule opens above it, inside the language's scopes.
    /// When the rule closes, the language goes on from the state kept.
    ///
    /// Where the rule leaves the line to a language, that language takes the
    /// rest of it at once:
    ///
    /// - An HTML block hands its text to html-derivative.
    /// - A rule that only matches, such as a heading, gives the line back to
    ///   the fence's language at its end.
    ///
    /// `step` would otherwise try only the open container's own rules.
    ///
    /// `slot` is the pattern that matched at `at`, and whether `^` or `\G`
    /// held there.
    /// The pattern always matches again:
    ///
    /// - The slot's test read the whole line and its line feed, as
    ///   [`Lexer::try_rule`] does in a fence's body.
    /// - `^` or `\G` contains at `at` here where it held for the slot's test.
    /// - Of the root patterns, only a link definition reads the line's work,
    ///   which the first try spent. Its match comes as `definition` and is
    ///   applied as it is.
    pub(super) fn open_at_slot(
        &mut self,
        at: usize,
        slot: Slot,
        definition: Option<&Definition>,
        state: u32,
    ) {
        let Some(&Frame {
            rule: Rule::Open(container),
            content,
            carried,
            state: kept,
            name: _,
            saved_anchor: _,
        }) = self.frames.last()
        else {
            return;
        };
        self.anchor = slot.anchored.then_some(at);
        let mut captures = Captures::new();
        let hit = match definition {
            Some(definition) => {
                captures = definition.captures;
                Some(Hit {
                    rule: Some(slot.pattern),
                    start: at,
                    end: definition.end,
                })
            }
            None => self.try_rule(slot.pattern, at, &mut captures),
        };
        let Some(hit) = hit else {
            return;
        };
        self.keep_body_state(container, content, carried, kept, state);
        self.last = at;
        self.pos = at;
        let body = self.frames.len().saturating_sub(1);
        let language = self.arena.frame(state).stack;
        if let Some(frame) = self.frames.get_mut(body) {
            frame.content = language;
        }
        self.apply(&hit, &captures);
        if let Some(frame) = self.frames.get_mut(body) {
            frame.content = content;
        }
        if self.frames.last().is_some_and(|frame| embeds(frame.rule)) {
            self.embedded();
        }
    }
}

/// Lexes a line of an Objective-C fence, whose `$base` slots try Markdown's
/// root patterns ([`RootPatterns`]).
///
/// It returns where Objective-C gave the line back.
/// Where a slot took the line, the scratch contains the root pattern that
/// matched there, for [`Lexer::hand_back`].
/// The halt stops the scan only at the place the last query gave, so that
/// query's pattern is the one that took the line.
/// Elsewhere Objective-C popped the fence's body, as at `embed::lex_popping`.
///
/// Like `embed::lex_popping`, it costs a call at each byte Objective-C tries.
#[cold]
#[inline(never)]
pub(super) fn lex_with_root(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    facts: &LineFacts,
) -> (Finished, Option<usize>) {
    let root = RootPatterns::new(facts);
    match objective_c::lex_until(cx, line, state, &root, None) {
        (
            finished,
            Some(Stopped {
                at,
                reason: StopReason::Halt,
            }),
        ) => {
            #[cfg(feature = "lang-vue")]
            if root.opened_vue_fence() {
                cx.scratch.markdown.vue_fence = true;
                return (finished, Some(at));
            }
            cx.scratch.markdown.slot = root.slot();
            if let Some(definition) = root.definition() {
                match &mut cx.scratch.markdown.definition {
                    Some(kept) => **kept = definition,
                    kept @ None => *kept = Some(Box::new(definition)),
                }
            }
            (finished, Some(at))
        }
        #[cfg(feature = "_rule-engine")]
        (
            finished,
            Some(Stopped {
                at,
                reason: StopReason::PopHost,
            }),
        ) => (finished, Some(at)),
        (finished, None) => (finished, None),
    }
}
