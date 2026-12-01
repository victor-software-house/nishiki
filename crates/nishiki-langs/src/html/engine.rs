//! The per-line engine: it runs the grammar's rules the way a `TextMate`
//! engine does, with hand-written matchers instead of regular expressions.
//!
//! At each position the engine tries the end pattern of the innermost rule.
//! Then it tries the rule's patterns in order.
//! It takes the first that matches at the earliest position.
//! A begin match opens a rule and an end match closes it, and each capture
//! group of a match names part of it.
//!
//! The corner cases of `TextMate` engines are kept because Shiki's output
//! depends on them:
//!
//! - `\G` matches only where the enclosing begin ended.
//! - A rule that opens and closes without advancing stays open for the rest of
//!   the line.
//! - A match rule that does not advance closes the rule it sits in.
//! - A capture group that the grammar tokenizes with patterns of its own is
//!   lexed on its text alone.
//!
//! The grammar's injection, which flags a bare `<`, joins the search and
//! wins only where it starts before every match of the current rule. In an
//! ERB document ERB's injection takes its place, and opens Ruby code there.

mod embed;
mod frames;
mod pattern;
mod search;
mod step;
mod vue;

use std::cell::Cell;
use std::cmp::Ordering;
use std::mem;

pub(crate) use frames::Scratch;
pub(super) use frames::{Frame, packed};
use nishiki_core::Stack;
pub(super) use pattern::{Document, Hit, Part, Pattern};
pub(crate) use search::GiveBack;

use super::scope::S;
use super::state::{self, Injection, ROOT_DERIVATIVE_FIRST, ROOT_EMBEDDED, ROOT_SVELTE, Rule};
use crate::Token;
use crate::arena::{Arena, ROOT};
use crate::language::{Context, Line};
use crate::limits::{Finished, Limit, Limits, LineReport, Steps};
use crate::scratch::Scratch as AllScratch;

/// Lexes one line.
pub(super) struct Lexer<'a> {
    pub(super) s: &'a [u8],
    /// The same text, for the CSS and JavaScript lexers.
    pub(super) text: &'a str,
    scratch: &'a mut AllScratch,
    pub(super) arena: &'a mut Arena,
    limits: &'a Limits,
    out: &'a mut Vec<Token>,
    report: &'a mut LineReport,
    /// Where the physical line's tokens start in `out`
    /// ([`Context::first_token`]).
    first_token: usize,
    /// The text ends here: the line, or the capture group being lexed.
    pub(super) lim: usize,
    /// Whether a line feed follows the text, where the line ends.
    pub(super) lf: bool,
    /// Steps spent on this line, counted in scans too, and lent to the
    /// languages this one embeds.
    steps: Steps,
    /// End of the last token.
    last: usize,
    /// Where the current search starts.
    pub(super) pos: usize,
    /// Where `\G` matches.
    pub(super) anchor: Option<usize>,
    /// The open rules, the root first.
    frames: Vec<Frame>,
    /// A search's last answer, as the position searched from and the place
    /// found. It contains only for the text it was found in.
    /// A region, which ends the text early, forgets it on the way in and out.
    /// It caches one of two searches, by document:
    /// - in an HTML or html-derivative document, the next `<` where the
    ///   grammar's injection applies ([`Lexer::find_lt`]);
    /// - in a Blade document, the next place where Blade's own rules match at a
    ///   heredoc's root ([`Lexer::find_blade_heredoc`]).
    ///
    /// The two never meet: `find_lt` runs only in the HTML and html-derivative
    /// arms of [`Lexer::search`], and `find_blade_heredoc` only in its Blade
    /// arm. A Blade document stays Blade for the whole line
    /// ([`Document::derivative_first`] keeps it).
    next_lt: Cell<(usize, Option<usize>)>,
    /// The grammar the document is lexed with.
    pub(super) document: Document,
    /// The last place found where ERB's or Blade's injection matches, kept
    /// like `next_lt`.
    next_erb: Cell<(usize, Option<usize>)>,
    /// Where the line goes back to the grammar that includes this one; none
    /// for a document or a body that takes whole lines.
    pub(super) give_back: Option<GiveBack<'a>>,
    /// Whether a match has been applied on this line.
    applied: bool,
    /// Where the line went back to the including grammar.
    given_back: Option<usize>,
}

impl<'a> Lexer<'a> {
    /// A lexer for `line` from `state`, with the open rules of `state` as its
    /// frames, from the root down, in a `document` of that grammar.
    pub(super) fn new(
        cx: &'a mut Context<'_>,
        line: Line<'a>,
        state: u32,
        document: Document,
    ) -> Self {
        let s = line.text.as_bytes();
        let steps = Steps::from_remaining(cx.limits, cx.work_remaining, s.len());
        let mut frames = mem::take(&mut cx.scratch.html.frames);
        #[cfg(any(feature = "lang-blade", feature = "lang-vue"))]
        if frames.capacity() == 0 {
            frames = cx.scratch.html.spare_frames();
        }
        frames.clear();
        let mut lexer = Lexer {
            s,
            text: line.text,
            scratch: &mut *cx.scratch,
            arena: &mut *cx.arena,
            limits: cx.limits,
            out: &mut *cx.out,
            report: &mut *cx.report,
            first_token: cx.first_token,
            lim: s.len(),
            lf: true,
            steps,
            last: line.start,
            pos: line.start,
            anchor: line.embedded.then_some(line.start),
            frames,
            next_lt: Cell::new((usize::MAX, None)),
            document,
            next_erb: Cell::new((usize::MAX, None)),
            give_back: None,
            applied: false,
            given_back: None,
        };
        let mut chain = mem::take(&mut lexer.scratch.html.chain);
        chain.clear();
        let mut id = state;
        loop {
            let frame = lexer.arena.frame(id);
            chain.push((id, frame));
            if Rule::from_code(frame.rule) == Rule::Root || frame.parent == ROOT {
                break;
            }
            id = frame.parent;
        }
        for (index, &(id, frame)) in chain.iter().rev().enumerate() {
            if index == 0 {
                if matches!(frame.carried, ROOT_DERIVATIVE_FIRST | ROOT_SVELTE) {
                    lexer.document = lexer.document.derivative_first();
                }
                lexer.frames.push(Frame {
                    rule: Rule::Root,
                    enter: None,
                    anchor: None,
                    name: frame.stack,
                    content: frame.stack,
                    state: id,
                    carried: frame.carried,
                    no_inject: matches!(
                        frame.carried,
                        ROOT_EMBEDDED | ROOT_DERIVATIVE_FIRST | ROOT_SVELTE
                    ),
                    injection: if matches!(
                        frame.carried,
                        state::ROOT_BLADE_HEREDOC | state::ROOT_BLADE_HEREDOC_SEALED
                    ) {
                        Injection::ShutOut
                    } else {
                        Injection::Applies
                    },
                });
                continue;
            }
            let rule = Rule::from_code(frame.rule);
            let top = *lexer.top();
            let (parent, injection) = lexer.frame_links(&top, rule);
            let no_inject = lexer.top().no_inject || rule.shuts_out_injection();
            let name = lexer.name_stack(parent, rule, frame.carried);
            lexer.frames.push(Frame {
                rule,
                enter: None,
                anchor: None,
                name,
                content: frame.stack,
                state: id,
                carried: frame.carried,
                no_inject,
                injection,
            });
        }
        lexer.scratch.html.chain = chain;
        lexer
    }

    /// Lexes the line and returns the state after it.
    pub(super) fn run(self) -> Finished {
        self.run_until().0
    }

    /// Lexes the line and returns the state after it, with the position
    /// where the line went back to the including grammar, if it did.
    ///
    /// A Vue body's `while` rule, `^(?!\s*</script[>\s])`, is checked first.
    /// Its `^` fails where a Markdown quote or list took the line's start.
    /// The check sits here, not in `tokenize`: before its loop, LLVM copied
    /// the loop's first block and gave `give_back_at` a second call.
    pub(super) fn run_until(mut self) -> (Finished, Option<usize>) {
        #[cfg(feature = "lang-vue")]
        if self.document == Document::Vue && self.top().rule == Rule::VueBodyWhile {
            self.vue_while();
        }
        self.tokenize();
        let state = self.top().state;
        self.keep_frames();
        (self.steps.finish(state), self.given_back)
    }

    /// Whether a root pattern matches at `p`, with the steps the test spent.
    /// The test lexes nothing.
    #[cfg(all(feature = "lang-html-derivative", feature = "lang-markdown"))]
    pub(super) fn opens_at(mut self, p: usize) -> (bool, u64) {
        let opens = self.match_at(Rule::Root, p).is_some();
        self.keep_frames();
        (opens, self.steps.into_spent())
    }

    // Bytes.

    /// The byte at `i`, with the line feed after the text where one follows,
    /// or 0 where no character stands.
    pub(super) fn at(&self, i: usize) -> u8 {
        match i.cmp(&self.lim) {
            Ordering::Less => self.s[i],
            Ordering::Equal if self.lf => b'\n',
            Ordering::Equal | Ordering::Greater => 0,
        }
    }

    /// The last position a pattern can match at: after the line feed.
    pub(super) fn end_pos(&self) -> usize {
        self.lim + usize::from(self.lf)
    }

    /// Counts `steps` of work against the line's budget.
    pub(super) fn spend(&self, steps: usize) {
        self.steps.spend(steps);
    }

    pub(super) fn over_budget(&self) -> bool {
        self.steps.exhausted()
    }

    // Scopes and tokens.

    /// The stack `base` with `scopes` on top; a node limit keeps the part
    /// that does not fit off.
    pub(super) fn path(&mut self, base: u32, scopes: &[S]) -> u32 {
        let mut stack = base;
        for scope in scopes {
            let Some(child) = self.arena.child(stack, scope.scope()) else {
                self.report.record(Limit::Nodes);
                break;
            };
            stack = child;
        }
        stack
    }

    /// The stack `base` with the scope `meta.tag.…` and the like on top,
    /// named by `parts` joined: made at run time from the text matched.
    pub(super) fn dynamic(&mut self, base: u32, parts: &[Part<'_>]) -> u32 {
        let mut buffer = mem::take(&mut self.scratch.html.name);
        buffer.clear();
        for part in parts {
            match *part {
                Part::Lit(text) => buffer.push_str(text),
                Part::Name(id) => buffer.push_str(self.arena.string(id)),
            }
        }
        let scope = self.arena.named_scope(&buffer);
        self.scratch.html.name = buffer;
        let Some(scope) = scope else {
            self.report.record(Limit::Nodes);
            return base;
        };
        let Some(child) = self.arena.child(base, scope) else {
            self.report.record(Limit::Nodes);
            return base;
        };
        child
    }

    /// The text of an interned name, copied out of the arena.
    pub(super) fn word(&self, id: u32) -> &str {
        self.arena.string(id)
    }

    /// Ends a token at `to` with `stack`.
    pub(super) fn tok(&mut self, stack: u32, to: usize) {
        let to = to.min(self.lim);
        if to > self.last {
            self.out.push(Token::from_parts(to, Stack::from_raw(stack)));
            self.last = to;
        }
    }

    /// Emits the text `from..to` under `base` with `scopes` on top.
    pub(super) fn capture(&mut self, base: u32, from: usize, to: usize, scopes: &[S]) {
        if from >= to {
            return;
        }
        self.tok(base, from);
        let stack = self.path(base, scopes);
        self.tok(stack, to);
    }

    /// Emits the text `from..to` under the stack `stack`.
    pub(super) fn capture_stack(&mut self, base: u32, from: usize, to: usize, stack: u32) {
        if from >= to {
            return;
        }
        self.tok(base, from);
        self.tok(stack, to);
    }

    /// Gives the rest of the text to the innermost rule's content.
    fn finish(&mut self) {
        let stack = self.top().content;
        self.tok(stack, self.lim);
    }

    /// The interned id of the text `from..to`, which a frame can carry.
    pub(super) fn intern(&mut self, from: usize, to: usize) -> u32 {
        let text = self.text.get(from..to).unwrap_or("");
        match self.arena.intern(text) {
            Some(id) if id < 1 << 24 => id,
            _ => {
                self.report.record(Limit::Nodes);
                0
            }
        }
    }
}
