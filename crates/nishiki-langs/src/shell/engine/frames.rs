//! Span recording, frame stack management, scope path caches and emission.

use std::{mem, ptr};

use nishiki_core::Stack;

use super::{
    DynName, Frame, Lexer, Span,
    scratch::{FrameIds, MIX_CODE, MIX_SCOPES, MIX_STATE, PUSH_ENTRIES, PathEntry, PushEntry},
};
use crate::{
    Token,
    limits::Limit,
    scope::{Scopes, path_slot},
    shell::{rules::rule_definition, scope::S, state::Rule},
};

/// Fallback frame for empty-stack lookups; `frames` always contains the root.
const EMPTY_FRAME: Frame = Frame {
    rule: Rule::Root,
    enter: None,
    anchor: None,
    ids: FrameIds {
        name: 0,
        content: 0,
        state: 0,
    },
    carried: 0,
};

/// Whether no pattern that lexes an argument's word again can match in `word`:
/// those match `*`, variables (`$`), numbers (digits, `-`) and `true` or
/// `false`.
fn is_plain_word(word: &[u8]) -> bool {
    !word
        .iter()
        .any(|b| b.is_ascii_digit() || matches!(b, b'*' | b'$' | b'-'))
        && !word.windows(4).any(|w| w == b"true")
        && !word.windows(5).any(|w| w == b"false")
}

impl Lexer<'_> {
    // Spans.

    /// Names `start..end` with `scopes`.
    pub(crate) fn span(&mut self, start: usize, end: usize, scopes: Scopes<S>) {
        self.push_span(Span {
            start,
            end,
            scopes,
            dynamic: None,
            retok: None,
        });
    }

    /// Names `start..end` with `scopes` and then one scope that ends in
    /// `dynamic`.
    pub(crate) fn span_dyn(
        &mut self,
        start: usize,
        end: usize,
        scopes: Scopes<S>,
        dynamic: DynName,
    ) {
        self.push_span(Span {
            start,
            end,
            scopes,
            dynamic: Some(dynamic),
            retok: None,
        });
    }

    /// Names `start..end` with `scopes`, and lexes it again with `rule`.
    pub(crate) fn span_retok(&mut self, start: usize, end: usize, scopes: Scopes<S>, rule: Rule) {
        self.push_span(Span {
            start,
            end,
            scopes,
            dynamic: None,
            retok: Some(rule),
        });
    }

    fn push_span(&mut self, span: Span) {
        self.spans.push(span);
    }

    /// Drops the spans of a match that failed after naming some.
    pub(crate) fn clear_spans(&mut self) {
        self.spans.truncate(self.span_base);
    }

    // Frames.

    pub(super) fn top(&self) -> &Frame {
        self.frames.last().unwrap_or(&EMPTY_FRAME)
    }

    /// The rules open above the root.
    pub(super) fn depth(&self) -> usize {
        self.frames.len() - 1
    }

    /// Whether the depth limit keeps another rule from opening.
    pub(super) fn at_depth_limit(&self) -> bool {
        self.parts
            .limits
            .depth
            .is_some_and(|max| self.depth() >= max)
    }

    /// The stack `base` with `scopes` on top.
    /// A scope the node limit keeps from being made is left out.
    ///
    /// The cache finds a slot by the list's key ([`PathEntry`]).
    /// A hit compares the address of the key.
    pub(super) fn path(&mut self, base: u32, scopes: Scopes<S>) -> u32 {
        if scopes.list.is_empty() {
            return base;
        }
        let slot = path_slot(base, scopes.key);
        if let Some(Some(entry)) = self.paths.get(slot)
            && entry.base == base
            && ptr::eq(entry.key, &raw const scopes.key)
        {
            return entry.node;
        }
        let mut stack = base;
        let mut whole = true;
        for scope in &scopes.list {
            let Some(child) = self.parts.arena.child_or_insert(stack, scope.scope()) else {
                self.parts.report.record(Limit::Nodes);
                self.flags.failed = true;
                whole = false;
                break;
            };
            stack = child;
        }
        if whole && let Some(cell) = self.paths.get_mut(slot) {
            *cell = Some(PathEntry {
                base,
                node: stack,
                key: &scopes.key,
            });
        }
        stack
    }

    /// The stack `base` with the scopes `prefix`, `text` and `suffix` spell
    /// out on top.
    /// A name with spaces is several scopes.
    /// Leading dots of the text are dropped, as a `TextMate` engine does for
    /// the text of a capture.
    fn dynamic_path(&mut self, base: u32, prefix: &str, text: &str, suffix: &str) -> u32 {
        self.name.clear();
        self.name.push_str(prefix);
        self.name.push_str(text.trim_start_matches('.'));
        self.name.push_str(suffix);
        self.spelled_path(base)
    }

    /// The stack `base` with the scopes the name in `self.name` spells out
    /// on top, a scope per word.
    fn spelled_path(&mut self, base: u32) -> u32 {
        let name = mem::take(&mut self.name);
        let mut stack = base;
        for part in name.split(' ') {
            let child = self
                .parts
                .arena
                .named_scope(part)
                .and_then(|scope| self.parts.arena.child(stack, scope));
            let Some(child) = child else {
                self.parts.report.record(Limit::Nodes);
                self.flags.failed = true;
                break;
            };
            stack = child;
        }
        self.name = name;
        stack
    }

    pub(super) fn push_frame(
        &mut self,
        rule: Rule,
        enter: Option<usize>,
        anchor: Option<usize>,
        carried: u32,
    ) {
        self.low = self.low.min(self.frames.len());
        let parent_state = self.top().ids.state;
        let parent_scopes = self.top().ids.content;
        let code = rule.code();
        let slot = (usize::try_from(parent_state)
            .unwrap_or(0)
            .wrapping_mul(MIX_STATE)
            ^ usize::try_from(parent_scopes)
                .unwrap_or(0)
                .wrapping_mul(MIX_SCOPES)
            ^ usize::from(code).wrapping_mul(MIX_CODE)
            ^ usize::try_from(carried).unwrap_or(0))
            % PUSH_ENTRIES;
        if let Some(Some(entry)) = self.pushes.get(slot)
            && entry.parent == parent_state
            && entry.scopes == parent_scopes
            && entry.code == code
            && entry.carried == carried
        {
            self.frames.push(Frame {
                rule,
                enter,
                anchor,
                ids: entry.ids,
                carried,
            });
            return;
        }
        self.flags.failed = false;
        let definition = rule_definition(rule);
        let parent = self.top().ids.content;
        let name = self.path(parent, definition.name);
        let content = match definition.content_delimiter {
            Some(prefix) => {
                self.name.clear();
                self.name.push_str(prefix);
                self.name
                    .push_str(self.parts.arena.string(carried).trim_start_matches('.'));
                self.spelled_path(name)
            }
            None => self.path(name, definition.content),
        };
        let state = self
            .parts
            .arena
            .push_or_insert(parent_state, code, carried, content)
            .unwrap_or_else(|| {
                self.parts.report.record(Limit::Nodes);
                self.flags.failed = true;
                self.flags.shared = true;
                parent_state
            });
        let ids = FrameIds {
            name,
            content,
            state,
        };
        if !self.flags.failed
            && let Some(cell) = self.pushes.get_mut(slot)
        {
            *cell = Some(PushEntry {
                parent: parent_state,
                scopes: parent_scopes,
                code,
                carried,
                ids,
            });
        }
        self.frames.push(Frame {
            rule,
            enter,
            anchor,
            ids,
            carried,
        });
    }

    pub(super) fn pop_frame(&mut self) -> Frame {
        self.frames.pop().unwrap_or(EMPTY_FRAME)
    }

    // Tokens.

    pub(super) fn emit(&mut self, to: usize, node: u32) {
        let to = to.min(self.lim);
        if to <= self.last {
            return;
        }
        self.parts
            .out
            .push(Token::from_parts(to, Stack::from_raw(node)));
        self.last = to;
    }

    /// Emits the spans of the current match on `base`.
    /// An argument whose text is a plain word is emitted whole.
    /// No pattern of the argument's list can match in it.
    pub(super) fn emit_spans(&mut self, base: u32) {
        for i in self.span_base..self.spans.len() {
            let Some(&span) = self.spans.get(i) else {
                break;
            };
            if span.start == span.end {
                continue;
            }
            self.emit(span.start, base);
            let named = self.path(base, span.scopes);
            let node = match span.dynamic {
                Some(dynamic) => {
                    let s = self.s;
                    let text = String::from_utf8_lossy(
                        s.get(dynamic.start..dynamic.end).unwrap_or_default(),
                    );
                    self.dynamic_path(named, dynamic.prefix, &text, dynamic.suffix)
                }
                None => named,
            };
            match span.retok {
                Some(Rule::RetokenisedArgument)
                    if is_plain_word(self.s.get(span.start..span.end).unwrap_or_default()) =>
                {
                    self.emit(span.end, node);
                }
                Some(rule) => self.retokenise(rule, span.start, span.end, node),
                None => self.emit(span.end, node),
            }
        }
    }

    /// Lexes `start..end` again with the patterns of `rule`, in a stack whose
    /// innermost scopes are `node`.
    /// Whatever it opens is dropped at `end`.
    fn retokenise(&mut self, rule: Rule, start: usize, end: usize, node: u32) {
        if self.at_depth_limit() {
            self.parts.report.record(Limit::Depth);
            self.emit(end, node);
            return;
        }
        let saved = (self.lim, self.nl, self.pos, self.anchor, self.frames.len());
        let saved_base = self.span_base;
        self.span_base = self.spans.len();
        let state = self.top().ids.state;
        self.frames.push(Frame {
            rule,
            enter: Some(start),
            anchor: None,
            ids: FrameIds {
                name: node,
                content: node,
                state,
            },
            carried: 0,
        });
        self.lim = end;
        self.nl = false;
        self.pos = start;
        self.anchor = None;
        self.tokenize();
        let depth;
        (self.lim, self.nl, self.pos, self.anchor, depth) = saved;
        self.frames.truncate(depth);
        self.spans.truncate(self.span_base);
        self.span_base = saved_base;
    }
}
