//! The token and frame bookkeeping the hand-written state machines share.

use crate::arena::{Arena, Frame};
use crate::context::Context;
use crate::limits::{Limit, Limits, LineReport};
use crate::scope::Scope;
use crate::{Stack, Token};

/// Appends a line's tokens and opens and closes its contexts.
#[derive(Debug)]
pub struct Emitter<'a> {
    /// Shared scope stack and state arena.
    pub arena: &'a mut Arena,
    /// Per-line bounds.
    pub limits: &'a Limits,
    /// Output token buffer.
    pub out: &'a mut Vec<Token>,
    /// Limit report for this line.
    pub report: &'a mut LineReport,
    /// The current state.
    pub state: u32,
    /// The current state's frame.
    pub frame: Frame,
    /// The end of the last token.
    pub pos: usize,
}

impl<'a> Emitter<'a> {
    /// An emitter at `state`, whose next token starts at `pos`.
    #[inline]
    pub fn new<B>(cx: &'a mut Context<'_, B>, state: u32, pos: usize) -> Self {
        let frame = cx.arena.frame(state);
        Emitter {
            arena: &mut *cx.arena,
            limits: cx.limits,
            out: &mut *cx.out,
            report: &mut *cx.report,
            state,
            frame,
            pos,
        }
    }

    /// Emits the bytes up to `to` with the current context's stack and
    /// `scopes` on top; nothing when `to` is not past the last token.
    #[inline]
    pub fn tok(&mut self, to: usize, scopes: impl IntoIterator<Item = Scope>) {
        if to <= self.pos {
            return;
        }
        let stack = self.arena.path(self.frame.stack, scopes, self.report);
        self.out.push(Token {
            end: to,
            stack: Stack(stack),
        });
        self.pos = to;
    }

    /// Emits the bytes up to `to` with `stack`; nothing when `to` is not past
    /// the last token.
    #[inline]
    pub fn push_token(&mut self, to: usize, stack: u32) {
        if to <= self.pos {
            return;
        }
        self.out.push(Token {
            end: to,
            stack: Stack(stack),
        });
        self.pos = to;
    }

    /// Emits the bytes up to `to` with `scope` pushed onto `base`; nothing
    /// when `to` is not past the last token.
    #[inline]
    pub fn tok_from(&mut self, to: usize, base: u32, scope: Scope) {
        if to <= self.pos {
            return;
        }
        let stack = self.arena.child(base, scope).unwrap_or_else(|| {
            self.report.record(Limit::Nodes);
            base
        });
        self.out.push(Token {
            end: to,
            stack: Stack(stack),
        });
        self.pos = to;
    }

    /// Opens the context whose rule is `code`, with `carried`, whose text
    /// carries `scopes` on top of the current stack.
    /// It returns false when the depth or node limit keeps it closed, which
    /// the report records.
    #[inline]
    pub fn push(
        &mut self,
        code: u16,
        carried: u32,
        scopes: impl IntoIterator<Item = Scope>,
    ) -> bool {
        let open = usize::try_from(self.frame.depth.saturating_sub(1)).unwrap_or(usize::MAX);
        if self.limits.depth_reached(open) {
            self.report.record(Limit::Depth);
            return false;
        }
        let mut stack = Some(self.frame.stack);
        for scope in scopes {
            stack = stack.and_then(|stack| self.arena.child(stack, scope));
        }
        let Some(state) = stack.and_then(|stack| self.arena.push(self.state, code, carried, stack))
        else {
            self.report.record(Limit::Nodes);
            return false;
        };
        self.enter(state);
        true
    }

    /// Closes the current context.
    #[inline]
    pub fn pop(&mut self) {
        self.enter(self.frame.parent);
    }

    /// Makes `state` the current state.
    #[inline]
    pub fn enter(&mut self, state: u32) {
        self.state = state;
        self.frame = self.arena.frame(state);
    }
}
