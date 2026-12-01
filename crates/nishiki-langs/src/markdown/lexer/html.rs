//! Embedded `html-derivative` probing, raw-block closing tags, and give-backs.

use std::str;

use super::super::captures::Captures;
use super::super::scope::S;
use super::super::state::Container;
use super::Lexer;
use crate::arena::ROOT;
use crate::html::{self as html_lexer, GiveBack, Span};
use crate::language::{Context, Line};
use crate::limits::Limit;

impl Lexer<'_> {
    /// Whether the text the rules see is a line or a capture group.
    pub(super) fn span(&self) -> Span {
        if self.limit > self.line.len() {
            Span::Line
        } else {
            Span::Capture
        }
    }

    /// Whether one of html-derivative's root patterns matches at `start`.
    pub(super) fn html_opens(&mut self, start: usize) -> bool {
        if !matches!(self.line.as_bytes().get(start), Some(b'<' | b'&')) {
            return false;
        }
        let span = self.span();
        let text = &self.line[..self.limit.min(self.line.len())];
        let state = html_lexer::start_embedded(self.arena, ROOT);
        let mut cx = Context::new(
            &mut *self.scratch,
            &mut *self.arena,
            self.limits,
            &mut *self.out,
            &mut *self.report,
        )
        .with_first_token(self.first_token)
        .with_work_remaining(self.facts.steps.remaining(self.limits));
        let line = Line::new(text, start).with_anchor(true);
        let (opens, spent) = html_lexer::derivative_opens_at(&mut cx, line, state, span);
        self.facts.steps.add(spent);
        opens
    }

    /// Gives the line back from html-derivative, which gave it back at `at`,
    /// closing its container. A wrapper that closes where it opened would
    /// open again there, so, as in `TextMate`, it stays open and takes the
    /// rest of the text.
    pub(super) fn give_back_at(
        &mut self,
        at: usize,
        start: usize,
        end: usize,
        container: Container,
        content: u32,
    ) {
        self.last = self.last.max(at);
        if at == start && matches!(container, Container::HtmlWrap) {
            self.emit(end, content);
            self.pos = self.limit + 1;
            return;
        }
        if let Some(frame) = self.frames.pop() {
            self.anchor = frame.saved_anchor;
        }
        self.pos = at;
    }

    /// The closing match of a raw HTML block.
    ///
    /// The text before the closing tag goes to html-derivative from its
    /// start, as a capture group. The tag is named after its own spelling, as
    /// `$4` names it.
    pub(super) fn html_raw_end(&mut self, base: u32, captures: &Captures) {
        let mut groups = [(0, 0); 6];
        for (group, range) in captures.iter() {
            if let Some(slot) = groups.get_mut(group) {
                *slot = range;
            }
        }
        let [_, (text, close), _, _, (name, name_end), _] = groups;
        if text < close {
            let state = html_lexer::start_embedded(self.arena, base);
            let mut cx = Context::new(
                &mut *self.scratch,
                &mut *self.arena,
                self.limits,
                &mut *self.out,
                &mut *self.report,
            )
            .with_first_token(self.first_token)
            .with_work_remaining(self.facts.steps.remaining(self.limits));
            let line = Line::new(&self.line[..close], text);
            let (finished, _) =
                html_lexer::lex_derivative_until(&mut cx, line, state, Span::Capture, None);
            self.facts.steps.take_back(finished);
            self.last = self.last.max(close);
        }
        let mut buffer = [0_u8; 40];
        let tag = self.line.as_bytes().get(name..name_end).unwrap_or_default();
        let parts: [&[u8]; 3] = [b"meta.tag.structure.", tag, b".end.html"];
        let mut len = 0;
        for part in parts {
            for &b in part {
                if let Some(slot) = buffer.get_mut(len) {
                    *slot = b;
                    len += 1;
                }
            }
        }
        let named = str::from_utf8(&buffer[..len])
            .ok()
            .and_then(|scope| self.arena.named_scope(scope));
        let tag_stack = named
            .and_then(|scope| self.arena.child(base, scope))
            .unwrap_or_else(|| {
                self.report.record(Limit::Nodes);
                base
            });
        self.emit(close, base);
        let begin = self.child(tag_stack, S::HtmlTagBegin);
        self.emit(name, begin);
        let name_stack = self.child(tag_stack, S::HtmlTagName);
        self.emit(name_end, name_stack);
        let end_stack = self.child(tag_stack, S::HtmlTagEnd);
        self.emit(name_end + 1, end_stack);
    }
}

/// Where html-derivative gives the line back inside `container`:
/// none where it takes whole lines.
pub(super) fn html_give_back(container: Container) -> Option<GiveBack<'static>> {
    match container {
        Container::HtmlInline => Some(GiveBack::AtRoot),
        Container::HtmlWrap => Some(GiveBack::AfterTag),
        Container::Base
        | Container::Quote
        | Container::ListBullet
        | Container::ListOrdered
        | Container::Fence(_)
        | Container::FencePlain
        | Container::FencePhp
        | Container::Body(_)
        | Container::BodyPhp
        | Container::RawBlock
        | Container::Table
        | Container::Paragraph
        | Container::Comment
        | Container::BoldStar
        | Container::BoldUnder
        | Container::ItalicStar
        | Container::ItalicUnder
        | Container::FrontMatter
        | Container::FrontMatterBody
        | Container::HtmlRaw
        | Container::HtmlRawBody
        | Container::HtmlBlock => None,
    }
}
