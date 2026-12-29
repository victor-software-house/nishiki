//! Vue component bodies, directive expressions, dynamic arguments, and `while`
//! checks.

#[cfg(feature = "lang-vue")]
use super::Pattern;
use super::{Hit, Lexer};
#[cfg(all(
    feature = "lang-vue",
    any(feature = "lang-sass", feature = "lang-coffee")
))]
use crate::Language;
#[cfg(feature = "lang-vue")]
use crate::arena::Arena;
#[cfg(feature = "lang-vue")]
use crate::html::scope::S;
#[cfg(feature = "lang-vue")]
use crate::html::vue::{self as vue_rules, Lexed};
#[cfg(all(feature = "lang-vue", feature = "lang-json"))]
use crate::json;
#[cfg(all(feature = "lang-vue", feature = "lang-json5"))]
use crate::json5;
#[cfg(all(
    feature = "lang-vue",
    any(feature = "lang-sass", feature = "lang-coffee")
))]
use crate::language::Halt;
#[cfg(feature = "lang-vue")]
use crate::language::{Context, Line, StopReason, Stopped, cut_tokens};
#[cfg(feature = "lang-vue")]
use crate::limits::Finished;
#[cfg(all(feature = "lang-vue", feature = "lang-markdown"))]
use crate::markdown;
#[cfg(all(feature = "lang-vue", feature = "lang-sass"))]
use crate::sass;
#[cfg(all(feature = "lang-vue", feature = "lang-toml"))]
use crate::toml;
#[cfg(feature = "lang-vue")]
use crate::typescript::{self, Dialect};
#[cfg(feature = "lang-vue")]
use crate::{css, graphql, less, scss, yaml};

impl Lexer<'_> {
    /// The `while` rule of a Vue body, `^(?!\s*</script[>\s])`, at the start
    /// of the line: the body closes where it fails.
    #[cfg(feature = "lang-vue")]
    #[cold]
    #[inline(never)]
    pub(super) fn vue_while(&mut self) {
        let line = self.s.get(..self.lim).unwrap_or(self.s);
        if self.pos != 0 || vue_rules::script_end(line, vue_rules::blanks_end(line, 0)) {
            self.frames.pop();
        }
    }

    /// The text of a Vue body or directive value: the rest of the line up to
    /// where its rule ends.
    /// Its language's lexer reads it.
    /// A body in a language that nishiki does not lex is plain text.
    #[cfg(feature = "lang-vue")]
    #[cold]
    #[inline(never)]
    pub(super) fn vue_embedded(&mut self) -> Option<Hit> {
        let top = *self.top();
        let parent = self
            .frames
            .get(self.frames.len().saturating_sub(2))
            .copied()
            .unwrap_or(top);
        let pos = self.pos;
        self.tok(top.content, pos);
        let (lexed, halt) = vue_rules::target(top.rule, parent.rule, parent.carried);
        let end = halt.unwrap_or(vue_rules::never);
        let Some(lexed) = lexed else {
            let at = vue_rules::halt_at(self.s.get(..self.lim).unwrap_or(self.s), pos, end);
            self.spend(at.unwrap_or(self.lim).saturating_sub(pos) / 16 + 1);
            let Some(at) = at else {
                self.finish();
                self.pos = self.lim;
                return None;
            };
            self.tok(top.content, at);
            self.pos = at;
            return Some(Hit::new(Pattern::End, at, at));
        };
        let mut inner = self.cx.arena.frame(top.state).carried;
        if inner == 0 {
            inner = vue_start(self.cx.arena, lexed, top.content);
        }
        #[cfg(feature = "lang-markdown")]
        let runs_when_empty = matches!(lexed, Lexed::Markdown);
        #[cfg(not(feature = "lang-markdown"))]
        let runs_when_empty = false;
        if pos >= self.lim && !runs_when_empty {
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
        let (next, stopped) = vue_lex(&mut cx, lexed, line, inner, end);
        let next = self.steps.take_back(next);
        match stopped {
            Some(Stopped {
                at,
                reason: StopReason::Halt,
            }) => {
                self.advance_to(pos, Some(at));
                Some(Hit::new(Pattern::End, at, at))
            }
            #[cfg(feature = "_rule-engine")]
            Some(Stopped {
                at,
                reason: StopReason::PopHost,
            }) => {
                self.advance_to(pos, None);
                self.pop_body(at);
                None
            }
            None => {
                self.advance_to(pos, None);
                self.keep_inner(next);
                None
            }
        }
    }

    /// Emits the dynamic argument `from..to` of a Vue directive, such as
    /// `eventName` in `v-on:[eventName]`, as a TypeScript expression on
    /// `base`.
    ///
    /// The grammar's capture contains `source.ts#expression`.
    /// `TextMate` lexes such a capture as a line of its own that ends at `to`.
    /// So the expression lexes the line cut at `to`, from a fresh state, and
    /// whatever it leaves open closes there.
    #[cfg(feature = "lang-vue")]
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn vue_argument(&mut self, base: u32, from: usize, to: usize) {
        if from >= to {
            return;
        }
        self.tok(base, from);
        let stack = self.path(base, &[S::TsEmbedded]);
        let state = typescript::start_expression(self.cx.arena, stack);
        let lent = self.steps.lend(self.cx.limits);
        let mut cx = Context::new(
            self.cx.scratch,
            self.cx.arena,
            &lent,
            self.cx.out,
            self.cx.report,
        )
        .with_first_token(self.cx.first_token);
        let line = Line::new(self.text.get(..to).unwrap_or(self.text), from);
        let (next, _) = typescript::lex_until(
            &mut cx,
            Dialect::TypeScript,
            line,
            state,
            &vue_rules::never,
            None,
        );
        self.steps.take_back(next);
        self.last = to;
    }

    /// Pops the Vue body on top, as vscode-textmate does where the language
    /// it embeds matched an empty text at its root without advancing
    /// ([`StopReason::PopHost`]).
    /// The rest of the line from `at` sits on the rule below, in place of the
    /// tokens the language gave it.
    /// The line stops there.
    #[cfg(feature = "lang-vue")]
    #[cold]
    fn pop_body(&mut self, at: usize) {
        cut_tokens(self.cx.out, self.cx.first_token, at);
        self.last = at;
        self.frames.pop();
        self.finish();
        self.pos = self.lim;
    }

    /// Without Vue, no frame is a Vue body.
    #[cfg(not(feature = "lang-vue"))]
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "takes `&mut self` as the Vue build's method does, so call sites need no cfg"
    )]
    pub(super) fn vue_embedded(&mut self) -> Option<Hit> {
        self.search()
    }
}

/// The start state of `lexed` for a Vue body or directive value whose text
/// sits on `base`.
#[cfg(feature = "lang-vue")]
fn vue_start(arena: &mut Arena, lexed: Lexed, base: u32) -> u32 {
    match lexed {
        Lexed::Css => css::start_embedded(arena, base),
        Lexed::Scss => scss::start_embedded(arena, base),
        Lexed::Less => less::start_embedded(arena, base),
        Lexed::Script(Dialect::JavaScript | Dialect::TypeScript | Dialect::Jsx | Dialect::Tsx) => {
            typescript::start_embedded(arena, base)
        }
        Lexed::Yaml => yaml::start_embedded(arena, base),
        Lexed::Graphql => graphql::start_embedded(arena, base),
        #[cfg(feature = "lang-sass")]
        Lexed::Sass => sass::start_embedded(arena, base),
        #[cfg(feature = "lang-coffee")]
        Lexed::Coffee => Language::CoffeeScript.start_embedded(arena, base),
        #[cfg(feature = "lang-markdown")]
        Lexed::Markdown => markdown::start_embedded(arena, base),
        #[cfg(feature = "lang-json")]
        Lexed::Json(_) => json::start_embedded(arena, base),
        #[cfg(feature = "lang-json5")]
        Lexed::Json5 => json5::start_embedded(arena, base),
        #[cfg(feature = "lang-toml")]
        Lexed::Toml => toml::start_embedded(arena, base),
        Lexed::Expression => typescript::start_expression(arena, base),
        Lexed::TypeParameters => typescript::start_generic_attribute(arena, base),
        Lexed::StyleAttribute => css::start_vue_style_attribute(arena, base),
    }
}

/// Lexes the text of a Vue body or directive value with `lexed`, from
/// `state`, up to where `end` contains while the lexer has no rule open.
#[cfg(feature = "lang-vue")]
fn vue_lex(
    cx: &mut Context<'_>,
    lexed: Lexed,
    line: Line<'_>,
    state: u32,
    end: vue_rules::VueHalt,
) -> (Finished, Option<Stopped>) {
    match lexed {
        Lexed::Css => css::lex_until(cx, line, state, &end, None),
        Lexed::Scss => scss::lex_until(cx, line, state, &end, None),
        Lexed::Less => less::lex_until(cx, line, state, &end, None),
        Lexed::Script(dialect) => typescript::lex_until(cx, dialect, line, state, &end, None),
        Lexed::Expression => {
            typescript::lex_until(cx, Dialect::TypeScript, line, state, &end, None)
        }
        Lexed::Yaml => yaml::lex_until(cx, line, state, &end, None),
        Lexed::Graphql => graphql::lex_until(cx, line, state, &end, None),
        #[cfg(feature = "lang-sass")]
        Lexed::Sass => engine_until(cx, Language::Sass, line, state, &end),
        #[cfg(feature = "lang-coffee")]
        Lexed::Coffee => engine_until(cx, Language::CoffeeScript, line, state, &end),
        #[cfg(feature = "lang-markdown")]
        Lexed::Markdown => markdown::lex_until(cx, line, state, &end, None),
        #[cfg(feature = "lang-json")]
        Lexed::Json(dialect) => json::lex_until(cx, dialect, line, state, &end, None),
        #[cfg(feature = "lang-json5")]
        Lexed::Json5 => json5::lex_until(cx, line, state, &end, None),
        #[cfg(feature = "lang-toml")]
        Lexed::Toml => toml::lex_until(cx, line, state, &end),
        Lexed::TypeParameters => {
            typescript::lex_until(cx, Dialect::TypeScript, line, state, &end, None)
        }
        Lexed::StyleAttribute => css::lex_until(cx, line, state, &end, None),
    }
}

/// Lexes a Vue body in `language`, through its `Language` row, like
/// [`vue_lex`].
/// A language that cannot halt lexes the whole line, as `rules::lex_until`
/// does.
#[cfg(all(
    feature = "lang-vue",
    any(feature = "lang-sass", feature = "lang-coffee")
))]
fn engine_until(
    cx: &mut Context<'_>,
    language: Language,
    line: Line<'_>,
    state: u32,
    end: &dyn Halt,
) -> (Finished, Option<Stopped>) {
    language
        .lex_until(cx, line, state, end, None)
        .unwrap_or_else(|| (language.lex_embedded(cx, line, state), None))
}
