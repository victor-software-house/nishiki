//! Vue fence injections and Vue fence body continuation inside Markdown.

use nishiki_core::Stack;

use super::{Frame, Lexer, Rule, embed::embedded_language};
#[cfg(any(feature = "lang-html", feature = "lang-html-derivative"))]
use crate::html as html_lexer;
#[cfg(feature = "lang-html-derivative")]
use crate::markdown::html;
use crate::{
    Language, Token,
    arena::{Arena, ROOT},
    language::{Context, Halt, Line, StopReason, Stopped},
    limits::Finished,
    markdown::{
        block,
        captures::Captures,
        scope::S,
        state::{Container, Fence},
        text::{Cx, LineFacts},
    },
    vue::{self, VueWhile},
};

impl Lexer<'_> {
    /// Whether a fence run may start at `p`, where `^` or `\G` holds.
    /// Only there can [`Self::vue_fence_ahead`] find a `vue` fence.
    #[inline(never)]
    pub(super) fn vue_fence_may_open(&self, p: usize) -> bool {
        if !(p == 0 || self.anchor == Some(p)) {
            return false;
        }
        let end = self.limit.min(self.line.len());
        let bytes = self.line.as_bytes().get(..end).unwrap_or_default();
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
        let Some(body) = self.frames.last() else {
            return false;
        };
        let state = body.carried;
        let current = body.content;
        let mut captures = Captures::new();
        let cx = cx!(self);
        if block::vue_fence_open(&cx, self.pos, &mut captures).is_none() {
            return false;
        }
        let content = match lang {
            Language::Vue => vue::innermost_stack(self.parts.arena, state),
            #[cfg(feature = "lang-html")]
            Language::Html => html_lexer::innermost_stack(self.parts.arena, state),
            #[cfg(feature = "lang-html-derivative")]
            Language::HtmlDerivative if state != ROOT => {
                html_lexer::innermost_stack(self.parts.arena, state)
            }
            _ if state == ROOT => current,
            _ => self.parts.arena.frame(state).stack,
        };
        if let Some(body) = self.frames.last_mut() {
            body.content = content;
        }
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
            name: _,
            saved_anchor: _,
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
    macro_rules! opt {
        ($feat:literal, $variant:ident) => {{
            #[cfg(feature = $feat)]
            {
                matches!(lang, Language::$variant)
            }
            #[cfg(not(feature = $feat))]
            {
                false
            }
        }};
    }
    matches!(
        lang,
        Language::TypeScript
            | Language::JavaScript
            | Language::Jsx
            | Language::Tsx
            | Language::Css
            | Language::Scss
    ) || opt!("lang-bat", Bat)
        || opt!("lang-c", C)
        || opt!("lang-coffee", CoffeeScript)
        || opt!("lang-cpp", Cpp)
        || opt!("lang-csharp", CSharp)
        || opt!("lang-dart", Dart)
        || opt!("lang-elixir", Elixir)
        || opt!("lang-git-rebase", GitRebase)
        || opt!("lang-go", Go)
        || opt!("lang-java", Java)
        || opt!("lang-julia", Julia)
        || opt!("lang-latex", Latex)
        || opt!("lang-log", Log)
        || opt!("lang-lua", Lua)
        || opt!("lang-make", Make)
        || opt!("lang-perl", Perl)
        || opt!("lang-php", Php)
        || opt!("lang-powershell", PowerShell)
        || opt!("lang-python", Python)
        || opt!("lang-r", R)
        || opt!("lang-ruby", Ruby)
        || opt!("lang-scala", Scala)
        || opt!("lang-sql", Sql)
        || opt!("lang-swift", Swift)
        || opt!("lang-vb", Vb)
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

    fn emit_anchored_capture(
        &self,
        arena: &mut Arena,
        out: &mut Vec<Token>,
        base: u32,
        s: &[u8],
        p: usize,
    ) -> bool {
        emit_vue_fence_capture(self.facts, arena, out, base, s, p)
    }
}

/// Emits the opening line of a `vue` fence that matches at `p` inside a
/// capture group retokenised up to `s.len()`.
///
/// The capture ends with the line, so the fence closes there and leaves the
/// outer rule's state as it is.
pub(in crate::markdown) fn emit_vue_fence_capture(
    facts: &LineFacts,
    arena: &mut Arena,
    out: &mut Vec<Token>,
    base: u32,
    s: &[u8],
    p: usize,
) -> bool {
    let cx = Cx {
        line: s,
        end: s.len(),
        anchor: Some(p),
        facts,
    };
    let mut captures = Captures::new();
    if block::vue_fence_open(&cx, p, &mut captures).is_none() {
        return false;
    }
    let fence = arena.child(base, S::Fence.scope()).unwrap_or(base);
    let mut last = p;
    let mut push = |to: usize, node: u32| {
        let to = to.min(s.len());
        if to > last {
            out.push(Token::from_parts(to, Stack::from_raw(node)));
            last = to;
        }
    };
    for (group, (start, end)) in captures.iter() {
        if end <= start {
            continue;
        }
        let scope = match group {
            3 => S::FencePunct,
            4 => S::FenceLang,
            5 => S::FenceAttrs,
            _ => continue,
        };
        push(start, fence);
        let named = arena.child(fence, scope.scope()).unwrap_or(fence);
        push(end, named);
    }
    push(s.len(), fence);
    true
}

/// Lexes a fence's line in `lang` up to where a `vue` fence opens, if one
/// does.
/// The scratch then marks the stop for [`Lexer::hand_back`].
///
/// It costs a call at each rule the language opens, so only a line that
/// [`block::vue_fence_later`] passes takes it.
#[cold]
#[inline(never)]
pub(super) fn lex_to_vue_fence(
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

/// What [`vue_body_line`] returns for a Vue body frame during `check_whiles`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VueLine {
    /// Keep the body open without changing the cursor or anchor.
    Keep,
    /// A `while` rule inside the Vue state matched up to this offset; advance
    /// the cursor and `\G` anchor together.
    Advance(usize),
    /// The closing fence matched at Vue's root, so close the body frame.
    Close,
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
///   script body or an embedded Markdown container can end it, and the
///   containers inside close with it.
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
) -> VueLine {
    let Some(body) = frames.get_mut(index) else {
        return VueLine::Keep;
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
        match vue_state_while(cx, arena, carried, pos) {
            WhileOutcome::None => VueLine::Keep,
            WhileOutcome::Matched(at) => VueLine::Advance(at),
            WhileOutcome::Failed => {
                frames.truncate(index + 1);
                VueLine::Keep
            }
        }
    } else if !vue::at_root(arena, carried) {
        VueLine::Keep
    } else {
        let fence = index
            .checked_sub(1)
            .and_then(|outer| frames.get(outer))
            .map_or(0, |outer| outer.carried);
        let mut captures = Captures::new();
        if block::fence_close(cx, pos, Fence::from_carried(fence), &mut captures).is_none() {
            VueLine::Keep
        } else {
            VueLine::Close
        }
    }
}

/// Outcome of checking the `while` rules of a Vue state beneath a nested
/// Markdown container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WhileOutcome {
    /// No open rule inside the Vue state has a `while` pattern.
    None,
    /// Every open `while` pattern matched, leaving `\G` at the returned offset.
    Matched(usize),
    /// A `while` pattern failed, closing its rule and any container inside it.
    Failed,
}

/// Checks any open `while` rule inside Vue's `state` at `pos` of `cx`.
///
/// - A `<script>` body's `^(?!\s*</script[>\s])` sets `\G` when it matches and
///   closes nested containers when it fails.
/// - A `lang="md"` body checks the open containers of its inner Markdown state
///   outermost-first, closing nested containers when one fails (such as an HTML
///   block on a whitespace-only line).
fn vue_state_while(cx: &Cx<'_>, arena: &Arena, state: u32, pos: usize) -> WhileOutcome {
    match vue::while_state(arena, state) {
        VueWhile::None => WhileOutcome::None,
        VueWhile::Script if vue::script_while_holds(cx.line, pos) => WhileOutcome::Matched(pos),
        VueWhile::Script => WhileOutcome::Failed,
        VueWhile::Markdown(md_state) => markdown_state_while(cx, arena, md_state, pos),
    }
}

/// Checks the open `while` rules of an embedded Markdown state `state`
/// outermost-first at `pos` of `cx`.
#[cold]
#[inline(never)]
fn markdown_state_while(cx: &Cx<'_>, arena: &Arena, state: u32, pos: usize) -> WhileOutcome {
    let mut chain = Vec::new();
    let mut id = state;
    while id != ROOT {
        let frame = arena.frame(id);
        chain.push(frame);
        id = frame.parent;
    }
    chain.reverse();
    let mut at = pos;
    let mut local_anchor = cx.anchor;
    let mut matched = false;
    let mut captures = Captures::new();
    for (idx, frame) in chain.iter().enumerate() {
        let container = Container::from_code(frame.rule);
        let sub_cx = Cx {
            anchor: local_anchor,
            ..*cx
        };
        captures.clear();
        let end = match container {
            Container::Quote => block::quote_while(&sub_cx, at, &mut captures),
            Container::ListBullet | Container::ListOrdered => block::list_while(&sub_cx, at),
            Container::FrontMatterBody => {
                let dashes = idx
                    .checked_sub(1)
                    .and_then(|outer| chain.get(outer))
                    .map_or(3, |outer| usize::try_from(outer.carried).unwrap_or(3));
                block::front_matter_close(&sub_cx, at, dashes, &mut captures)
                    .is_none()
                    .then_some(at)
            }
            Container::Body(Language::Vue) => {
                match vue_state_while(&sub_cx, arena, frame.carried, at) {
                    WhileOutcome::None => continue,
                    WhileOutcome::Matched(next) => Some(next),
                    WhileOutcome::Failed => None,
                }
            }
            Container::Body(_) => {
                (sub_cx.at_start(at) && !block::is_fence_line(&sub_cx, at)).then_some(at)
            }
            #[cfg(feature = "lang-html")]
            Container::BodyPhp => {
                (sub_cx.at_start(at) && !block::is_fence_line(&sub_cx, at)).then_some(at)
            }
            Container::RawBlock => block::raw_block(&sub_cx, at),
            Container::Table => block::table_while(&sub_cx, at).then_some(at),
            Container::Paragraph => block::paragraph_while(&sub_cx, at),
            #[cfg(feature = "lang-html-derivative")]
            Container::HtmlRawBody => html::raw_while(&sub_cx, at),
            #[cfg(feature = "lang-html-derivative")]
            Container::HtmlBlock => html::block_while(&sub_cx, at),
            #[cfg(not(feature = "lang-html-derivative"))]
            Container::HtmlRawBody | Container::HtmlBlock => None,
            #[cfg(feature = "lang-html")]
            Container::FencePhp => continue,
            Container::Base
            | Container::Fence(_)
            | Container::FencePlain
            | Container::FrontMatter
            | Container::Comment
            | Container::BoldStar
            | Container::BoldUnder
            | Container::ItalicStar
            | Container::ItalicUnder
            | Container::HtmlRaw
            | Container::HtmlInline
            | Container::HtmlWrap => continue,
        };
        let Some(end) = end else {
            return WhileOutcome::Failed;
        };
        at = at.max(end);
        local_anchor = Some(end);
        matched = true;
    }
    if matched { WhileOutcome::Matched(at) } else { WhileOutcome::None }
}
