//! Token emission, capture group and span dispatch, and nested retokenisation.

use nishiki_core::Stack;

#[cfg(feature = "_embedding")]
use super::scratch::{Deferred, DeferredEmbed};
use super::{
    Lexer,
    frames::NameSource,
    scratch::{Frame, FrameResolved},
};
#[cfg(feature = "_embedding")]
use crate::{Language, rules::Embedding};
use crate::{
    Token,
    limits::Limit,
    rules::{Captures, Grammar},
};

/// The deepest the capture groups of one match nest.
const NEST: usize = 12;

impl<G: Grammar> Lexer<'_, G> {
    pub(crate) fn emit(&mut self, to: usize, node: u32) {
        let to = to.min(self.s.len());
        if to <= self.last {
            return;
        }
        self.parts
            .out
            .push(Token::from_parts(to, Stack::from_raw(node)));
        self.last = to;
    }

    /// Emits the match `start..end` under `base`, with the scopes of its
    /// capture groups and spans on top of it where they lie.
    pub(super) fn emit_match(
        &mut self,
        captures: Captures<G>,
        base: u32,
        start: usize,
        end: usize,
    ) {
        if !captures.0.is_empty() || !captures.1.is_empty() {
            self.emit_captures(captures, base, start, end);
        }
        self.emit_spans(base);
        self.emit(end, base);
    }

    /// Emits a pattern's table of capture groups.
    ///
    /// Some groups are tokenized with patterns of their own.
    /// Such a group runs them under the match's stack `base` plus its name, as
    /// vscode-textmate's `handleCaptures` does.
    /// It does not run them under the groups around it.
    /// A group that starts past the match, in a lookahead, ends the groups, as
    /// in vscode-textmate.
    fn emit_captures(
        &mut self,
        (table, tokenized_groups): Captures<G>,
        base: u32,
        start: usize,
        end: usize,
    ) {
        if let Some(slot) = self.captures.first_mut() {
            *slot = Some((start, end));
        }
        self.dirty = true;
        let mut stack = [(0_usize, 0_u32); NEST];
        let mut depth: usize = 0;
        let (mut named, mut tokenized) = (0, 0);
        loop {
            let (group, scopes, nested) = match (table.get(named), tokenized_groups.get(tokenized))
            {
                (None, None) => break,
                (Some(&(group, scopes)), Some(&(other, _))) if group <= other => {
                    named += 1;
                    (group, scopes, None)
                }
                (Some(&(group, scopes)), None) => {
                    named += 1;
                    (group, scopes, None)
                }
                (_, Some(&(group, nested))) => {
                    tokenized += 1;
                    (group, G::NO_SCOPES, Some(nested))
                }
            };
            let Some((from, to)) = self.captures.get(usize::from(group)).copied().flatten() else {
                continue;
            };
            if to <= from {
                continue;
            }
            if from > end {
                break;
            }
            if from > self.s.len() {
                continue;
            }
            while let Some(&(top_end, top_node)) = depth.checked_sub(1).and_then(|i| stack.get(i))
                && top_end <= from
            {
                self.emit(top_end, top_node);
                depth -= 1;
            }
            let outer = depth
                .checked_sub(1)
                .and_then(|i| stack.get(i))
                .map_or(base, |&(_, node)| node);
            self.emit(from, outer);
            if let Some(nested) = nested {
                let named = table
                    .iter()
                    .find(|&&(number, _)| number == group)
                    .map_or(G::NO_SCOPES, |&(_, scopes)| scopes);
                let inner = self.path(base, named);
                self.nested(nested, from, to, inner);
                continue;
            }
            if scopes.list.is_empty() {
                continue;
            }
            if depth == NEST {
                continue;
            }
            let node = self.path(outer, scopes);
            if let Some(slot) = stack.get_mut(depth) {
                *slot = (to, node);
                depth += 1;
            }
        }
        for &(top_end, top_node) in stack.get(..depth).unwrap_or_default().iter().rev() {
            self.emit(top_end, top_node);
        }
    }

    /// Lexes the capture group text `from..to` with the grammar's hook, which
    /// matches patterns of its own.
    /// The groups of the match being emitted are saved meanwhile, on a stack.
    /// The hook's matches, and the nested groups those emit in turn, then do
    /// not overwrite them.
    fn nested(&mut self, nested: G::Nested, from: usize, to: usize, base: u32) {
        #[cfg(feature = "_embedding")]
        if G::DEFERS_NESTED
            && let Some(language) = G::defers_nested(nested)
        {
            self.defer(language, from, to, base);
            return;
        }
        let mark = self.scratch.saved_captures.len();
        self.scratch
            .saved_captures
            .extend_from_slice(&self.captures);
        let dirty = self.dirty;
        if let Some(captures) = self.captures.get_mut(..G::GROUPS) {
            captures.fill(None);
        }
        self.dirty = false;
        G::tokenize_nested(self, nested, from, to, base);
        if let Some(saved) = self.scratch.saved_captures.get(mark..) {
            self.captures.copy_from_slice(saved);
        }
        self.scratch.saved_captures.truncate(mark);
        self.dirty = dirty;
    }

    /// Emits the capture group text `from..to` as one placeholder token on
    /// `base`, and notes it for `language`
    /// ([`crate::rules::Embeds::lex_nested`]).
    #[cfg(feature = "_embedding")]
    #[cold]
    fn defer(&mut self, language: Language, from: usize, to: usize, base: u32) {
        self.push_deferred(language, from, to, base, None);
    }

    /// Emits `from..to` as one placeholder token on `base`, and notes the
    /// opened embedding rule `embedded` to run through `hand_over` after the
    /// outer pass finishes.
    #[cfg(feature = "_embedding")]
    #[cold]
    fn defer_embedded(
        &mut self,
        language: Language,
        from: usize,
        to: usize,
        base: u32,
        embedded: DeferredEmbed,
    ) {
        self.push_deferred(language, from, to, base, Some(embedded));
    }

    #[cfg(feature = "_embedding")]
    #[cold]
    fn push_deferred(
        &mut self,
        language: Language,
        from: usize,
        to: usize,
        base: u32,
        embedded: Option<DeferredEmbed>,
    ) {
        let token = self.parts.out.len();
        self.emit(to, base);
        if self.parts.out.len() > token
            && let Some(slot) = G::deferred(&mut self.x)
        {
            slot.get_or_insert_with(Box::default).groups.push(Deferred {
                language,
                token,
                from,
                to: to.min(self.s.len()),
                base,
                embedded,
            });
        }
    }

    /// Emits the spans the matcher recorded, in order. In a grammar with
    /// [`Grammar::NESTED_SPANS`], a span that lies inside one recorded before
    /// it takes that span's scopes too, as capture groups do. A span lexed
    /// again does not, and runs under the match's stack `base` and its own
    /// scopes, as vscode-textmate's `handleCaptures` does.
    fn emit_spans(&mut self, base: u32) {
        let mut open = 0;
        for i in self.span_base..self.spans.len() {
            let Some(&span) = self.spans.get(i) else {
                break;
            };
            if span.start == span.end {
                continue;
            }
            let mut outer = base;
            while open > 0 {
                let Some(&(end, node)) = self.scratch.open_spans.last() else {
                    break;
                };
                if end > span.start {
                    outer = node;
                    break;
                }
                self.emit(end, node);
                self.scratch.open_spans.pop();
                open -= 1;
            }
            self.emit(span.start, outer);
            let under = if span.retok.is_some() { base } else { outer };
            let mut named = self.path(under, span.scopes);
            if let Some(scope) = span.single {
                named = self.path_one(named, scope);
            }
            let node = span.dynamic.map_or(named, |dynamic| {
                self.dynamic_path(
                    named,
                    dynamic.prefix,
                    NameSource::Line {
                        start: dynamic.start,
                        end: dynamic.end,
                        case: G::dyn_name_case(dynamic.prefix),
                    },
                    dynamic.suffix,
                )
            });
            match span.retok {
                Some(rule)
                    if self
                        .s
                        .get(span.start..span.end)
                        .is_some_and(|text| G::skip_retok(rule, text)) =>
                {
                    self.emit(span.end, node);
                }
                Some(rule) => self.retokenise(rule, span.start, span.end, node),
                None if G::NESTED_SPANS
                    && self
                        .spans
                        .get(i + 1)
                        .is_some_and(|next| next.start < span.end) =>
                {
                    self.scratch.open_spans.push((span.end, node));
                    open += 1;
                }
                None => self.emit(span.end, node),
            }
        }
        for _ in 0..open {
            if let Some((end, node)) = self.scratch.open_spans.pop() {
                self.emit(end, node);
            }
        }
    }

    /// Lexes `start..end` again with the patterns of `rule`, in a stack whose
    /// innermost scopes are `node`. Whatever it opens is dropped at `end`.
    ///
    /// A rule it opens that embeds a language defers the rest of the text
    /// through `hand_over` when [`Grammar::DEFERS_NESTED`] is set, and
    /// otherwise leaves it in the rule's content scopes as plain text.
    /// Afterwards the groups are the inner matches', and the spans of the
    /// match being emitted are still recorded, so the next try clears both.
    pub(crate) fn retokenise(&mut self, rule: G::Rule, start: usize, end: usize, node: u32) {
        if self.at_depth_limit() {
            self.parts.report.record(Limit::Depth);
            self.emit(end, node);
            return;
        }
        let saved = (self.s, self.nl, self.pos, self.anchor, self.frames.len());
        #[cfg(feature = "_rule-tables")]
        let saved_word_memo = self.word_memo.replace((0, 0));
        let saved_embeds = if G::EMBEDS { self.embeds.take() } else { None };
        let saved_base = self.span_base;
        self.span_base = self.spans.len();
        let state = self.top().resolved.state;
        self.frames.push(Frame {
            rule,
            enter: Some(start),
            anchor: None,
            resolved: FrameResolved {
                name: node,
                content: node,
                state,
            },
            carried: 0,
            next_while: 0,
        });
        if G::DEPTH_HALTS {
            G::frame_pushed(self);
        }
        if let Some(text) = self.s.get(..end) {
            self.s = text;
            self.nl = false;
        }
        self.pos = start;
        self.anchor = None;
        self.tokenize();
        if G::EMBEDS
            && let Some((at, language, anchored)) = self.yielded.take()
        {
            let node = self.top().resolved.content;
            #[cfg(feature = "_embedding")]
            if G::DEFERS_NESTED {
                let parent = self
                    .frames
                    .len()
                    .checked_sub(2)
                    .and_then(|i| self.frames.get(i))
                    .map_or(0, |frame| frame.carried);
                let embedded = DeferredEmbed {
                    state: self.top().resolved.state,
                    embedding: Embedding {
                        at,
                        anchored,
                        language,
                        state: 0,
                        base: node,
                        parent,
                    },
                };
                self.defer_embedded(language, at, end, node, embedded);
            } else {
                self.emit(end, node);
            }
            #[cfg(not(feature = "_embedding"))]
            {
                let _ = (at, language, anchored);
                self.emit(end, node);
            }
        }
        let depth;
        (self.s, self.nl, self.pos, self.anchor, depth) = saved;
        #[cfg(feature = "_rule-tables")]
        self.word_memo.set(saved_word_memo);
        self.frames.truncate(depth);
        if G::DEPTH_HALTS {
            G::frames_popped(self);
        }
        if G::EMBEDS {
            self.embeds = saved_embeds;
        }
        self.spans.truncate(self.span_base);
        self.span_base = saved_base;
        self.dirty = true;
    }
}
