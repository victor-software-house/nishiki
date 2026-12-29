//! Embedded language hand-offs for `<style>` CSS, `<script>` JavaScript,
//! event handlers, ERB Ruby, and Blade PHP.

use super::{Document, Hit, Lexer, Pattern};
use crate::{
    case_fold, css,
    html::{
        blade::{self, BladeRule, PhpHalt},
        erb,
        state::{Injection, ROOT_SVELTE, Rule},
    },
    language::{Context, Halt, Line, StopReason, Stopped},
    limits::Finished,
    typescript::{self, Dialect},
};

/// How a `<script>`'s JavaScript is lexed, by the document around it.
#[derive(Clone, Copy, Debug)]
enum Script {
    /// As JavaScript.
    Plain,
    /// As JavaScript that also stops where ERB code begins.
    Erb,
    /// As JavaScript with Svelte's `$` prefixes, in a Svelte document
    /// ([`ROOT_SVELTE`]).
    Svelte,
}

impl Lexer<'_> {
    /// The CSS or JavaScript of the innermost rule.
    /// It is the rest of the line up to the end tag that the embedded lexer
    /// halts at.
    /// That end tag is then the rule's end.
    pub(super) fn embedded(&mut self) -> Option<Hit> {
        let top = *self.top();
        let pos = self.pos;
        self.tok(top.content, pos);
        let mut inner = self.cx.arena.frame(top.state).carried;
        let css = top.rule == Rule::BodyCss;
        if inner == 0 {
            inner = if css {
                css::start_embedded(self.cx.arena, top.content)
            } else {
                typescript::start_script(self.cx.arena, top.content)
            };
        }
        if pos >= self.lim {
            return None;
        }
        let lent = self.steps.lend(self.cx.limits);
        let mut cx = Context::new(
            self.cx.scratch,
            self.cx.arena,
            &lent,
            self.cx.out,
            self.cx.report,
        )
        .with_first_token(self.cx.first_token);
        let line = Line::new(self.text, pos);
        let script = match self.document {
            Document::Erb => Script::Erb,
            Document::Html
            | Document::DerivativeFirst
            | Document::Derivative
            | Document::Blade
            | Document::Vue
                if self
                    .frames
                    .first()
                    .is_some_and(|root| root.carried == ROOT_SVELTE) =>
            {
                Script::Svelte
            }
            Document::Html
            | Document::DerivativeFirst
            | Document::Derivative
            | Document::Blade
            | Document::Vue => Script::Plain,
        };
        let (next, halt) = if css {
            Self::lex_style(&mut cx, line, inner, self.document)
        } else {
            Self::lex_script(&mut cx, line, inner, script)
        };
        let next = self.steps.take_back(next);
        self.advance_to(pos, halt);
        let end_tag = if css { style_end } else { script_end };
        match halt {
            None => {
                self.keep_inner(next);
                None
            }
            Some(at) if end_tag(self.s, at) => Some(Hit::new(Pattern::End, at, at)),
            Some(at) => {
                self.keep_inner(next);
                self.erb_hit(at)
            }
        }
    }

    /// Moves past the text that an embedded lexer took from `pos`: up to its
    /// halt, or the end of the text.
    pub(super) fn advance_to(&mut self, pos: usize, halt: Option<usize>) {
        let to = halt.unwrap_or(self.lim);
        self.spend(to.saturating_sub(pos) + 1);
        if to > pos {
            self.last = to;
            self.pos = to;
        }
    }

    /// Lexes CSS up to `</style>`, and in an ERB document up to ERB code too.
    /// It stays out of line, so `tokenize` never builds the `&dyn Halt` it
    /// passes. Inlined, that value cost every HTML line a store.
    #[cold]
    #[inline(never)]
    fn lex_style(
        cx: &mut Context<'_>,
        line: Line<'_>,
        state: u32,
        document: Document,
    ) -> (Finished, Option<usize>) {
        let (next, stopped) = if matches!(document, Document::Erb) {
            css::lex_until(cx, line, state, &style_end_or_erb, None)
        } else {
            css::lex_until(cx, line, state, &style_end, None)
        };
        (next, resumes_at(stopped))
    }

    /// Lexes JavaScript up to `</script>`, as `script` sets.
    /// It stays out of line, as [`Lexer::lex_style`] does.
    #[cold]
    #[inline(never)]
    fn lex_script(
        cx: &mut Context<'_>,
        line: Line<'_>,
        state: u32,
        script: Script,
    ) -> (Finished, Option<usize>) {
        let dialect = Dialect::JavaScript;
        let (next, stopped) = match script {
            Script::Plain => typescript::lex_until(cx, dialect, line, state, &script_end, None),
            Script::Erb => {
                typescript::lex_until(cx, dialect, line, state, &script_end, Some(&erb::begins))
            }
            #[cfg(any(feature = "lang-svelte", feature = "_textmate"))]
            Script::Svelte => {
                typescript::lex_until_svelte(cx, dialect, line, state, &script_end, None)
            }
            #[cfg(not(any(feature = "lang-svelte", feature = "_textmate")))]
            Script::Svelte => typescript::lex_until(cx, dialect, line, state, &script_end, None),
        };
        (next, resumes_at(stopped))
    }

    /// Lexes the Ruby of ERB code up to the code's end.
    /// It stays out of line, as [`Lexer::lex_style`] does.
    #[cold]
    #[inline(never)]
    fn lex_erb_ruby(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> (Finished, Option<usize>) {
        let (next, stopped) = erb::lex_ruby(cx, line, state, &erb::ruby_halt);
        (next, resumes_at(stopped))
    }

    /// The Ruby of ERB code: the rest of the line up to the code's end, or up
    /// to the comment pattern.
    /// The code tries that pattern before Ruby's patterns.
    /// Both halt the Ruby lexer.
    pub(super) fn ruby(&mut self) -> Option<Hit> {
        let top = *self.top();
        let pos = self.pos;
        self.tok(top.content, pos);
        let mut inner = self.cx.arena.frame(top.state).carried;
        if inner == 0 {
            inner = erb::ruby_start(self.cx.arena, top.content);
        }
        if pos >= self.lim {
            return None;
        }
        let lent = self.steps.lend(self.cx.limits);
        let mut cx = Context::new(
            self.cx.scratch,
            self.cx.arena,
            &lent,
            self.cx.out,
            self.cx.report,
        )
        .with_first_token(self.cx.first_token);
        let line = Line::new(self.text.get(..self.lim).unwrap_or(self.text), pos);
        let (next, halt) = Self::lex_erb_ruby(&mut cx, line, inner);
        let next = self.steps.take_back(next);
        self.advance_to(pos, halt);
        let text = self.s.get(..self.lim).unwrap_or(self.s);
        let Some(at) = halt else {
            self.keep_inner(next);
            return None;
        };
        if let Some(end) = erb::code_end(text, at) {
            Some(Hit::new(Pattern::End, at, end).with([end - 1, 0, 0, 0, 0], 0))
        } else {
            self.keep_inner(next);
            let to = erb::hash_comment_end(text, at)?;
            Some(Hit::new(Pattern::ErbHash, at, to))
        }
    }

    /// Lexes the PHP of a Blade rule up to its halts: the rule's end, and
    /// Blade's injection where it applies.
    /// It stays out of line, as [`Lexer::lex_style`] does.
    #[cold]
    #[inline(never)]
    fn lex_blade_php(
        cx: &mut Context<'_>,
        line: Line<'_>,
        state: u32,
        rule: BladeRule,
        injection: Injection,
    ) -> (Finished, Option<usize>) {
        let halt = PhpHalt { rule, injection };
        let begins: &dyn Halt = &blade::begins;
        let after = (injection == Injection::Applies).then_some(begins);
        let (next, stopped) = blade::lex_php(cx, line, state, (&halt, after));
        (next, resumes_at(stopped))
    }

    /// The PHP of a Blade rule: the rest of the line up to the rule's end.
    /// It stops sooner where Blade's injection opens, at any depth of the PHP.
    /// The PHP's state stays the rule's carried value while a rule of the
    /// injection is open inside it.
    #[cold]
    #[inline(never)]
    pub(super) fn blade_php(&mut self) -> Option<Hit> {
        let top = *self.top();
        let rule = top.rule.blade()?;
        let pos = self.pos;
        self.tok(top.content, pos);
        let mut inner = self.cx.arena.frame(top.state).carried;
        if inner == 0 {
            if pos >= self.lim {
                return None;
            }
            inner = blade::php_start(self.cx.arena, top.content);
        }
        let lent = self.steps.lend(self.cx.limits);
        let mut cx = Context::new(
            self.cx.scratch,
            self.cx.arena,
            &lent,
            self.cx.out,
            self.cx.report,
        )
        .with_first_token(self.cx.first_token);
        let line = Line::new(self.text.get(..self.lim).unwrap_or(self.text), pos);
        let (next, halt) = Self::lex_blade_php(&mut cx, line, inner, rule, top.injection);
        let next = self.steps.take_back(next);
        self.advance_to(pos, halt);
        let Some(at) = halt else {
            self.keep_inner(next);
            return None;
        };
        let text = self.s.get(..self.lim).unwrap_or(self.s);
        if top.injection != Injection::ShutOut
            && let Some((blade, end)) = blade::at(text, at)
        {
            self.keep_inner(next);
            return Some(Hit::new(Pattern::blade(blade), at, end));
        }
        rule.php_end(text, at)
            .map(|end| Hit::new(Pattern::End, at, end))
    }

    /// Lexes the text `from..to` with the JavaScript lexer, from a fresh
    /// state, under `base`.
    /// It does so as `TextMate` lexes a capture group again.
    /// The text before `from` stays visible to lookbehinds, and no line feed
    /// follows `to`.
    pub(in crate::html) fn javascript(&mut self, from: usize, to: usize, base: u32) {
        if from >= to {
            return;
        }
        self.tok(base, from);
        self.spend(to - from);
        let state = typescript::start_embedded(self.cx.arena, base);
        let lent = self.steps.lend(self.cx.limits);
        let mut cx = Context::new(
            self.cx.scratch,
            self.cx.arena,
            &lent,
            self.cx.out,
            self.cx.report,
        )
        .with_first_token(self.cx.first_token);
        let text = self.text.get(..to).unwrap_or(self.text);
        let line = Line::new(text, from);
        let finished = typescript::lex_capture(&mut cx, line, state);
        self.steps.take_back(finished);
        self.last = self.last.max(to);
    }
}

/// Where the HTML goes on after a language it embeds in a `<style>`,
/// `<script>` or ERB body stopped as `stopped` shows: where a halt held.
/// A language that popped the body lexed the rest of the line, as one that
/// did not stop did.
fn resumes_at(stopped: Option<Stopped>) -> Option<usize> {
    match stopped {
        Some(Stopped {
            at,
            reason: StopReason::Halt,
        }) => Some(at),
        Some(Stopped {
            reason: StopReason::PopHost,
            at: _,
        })
        | None => None,
    }
}

/// The end of a `<style>` element's CSS: `</style`, in any case.
fn style_end(s: &[u8], p: usize) -> bool {
    end_tag_at(s, p, b"</style")
}

/// The end of a `<style>` element's CSS in an ERB document, or a place where
/// ERB's injection opens.
fn style_end_or_erb(s: &[u8], p: usize) -> bool {
    style_end(s, p) || erb::begins(s, p)
}

/// The end of a `<script>` element's JavaScript: `</script`, in any case.
fn script_end(s: &[u8], p: usize) -> bool {
    end_tag_at(s, p, b"</script")
}

/// Whether the end tag `tag`, `</` and a lower-case name, stands at `p` of
/// `s` in any case. It is compared as ASCII. A fold such as `ſ` can start
/// with a byte above ASCII. Only a `</` followed by such a byte is read
/// through the folds ([`case_fold::literal_end`]), out of line.
fn end_tag_at(s: &[u8], p: usize, tag: &[u8]) -> bool {
    s.get(p..p + tag.len())
        .is_some_and(|text| text.eq_ignore_ascii_case(tag))
        || s.get(p..p + 2) == Some(b"</")
            && s.get(p + 2).is_some_and(|b| !b.is_ascii())
            && folded_end_tag_at(s, p, tag)
}

/// [`end_tag_at`] through the folds.
#[cold]
fn folded_end_tag_at(s: &[u8], p: usize, tag: &[u8]) -> bool {
    case_fold::literal_end(s, p, tag).is_some()
}
