//! The per-line loop, `while` checks, match dispatch, and capture groups.

#[cfg(feature = "lang-vue")]
use super::vue::{VueLine, vue_body_line};
use super::{Frame, Hit, Lexer, Rule, embed::embeds};
#[cfg(feature = "lang-vue")]
use crate::Language;
#[cfg(feature = "lang-html-derivative")]
use crate::markdown::html;
use crate::{
    limits::Limit,
    markdown::{
        block,
        captures::{Captures, NESTING},
        rules::{self, Capture, List, Pattern},
        state::Container,
        text::Cx,
    },
};

impl Lexer<'_> {
    /// Runs the `while` rule of each open container, outermost first. The
    /// first that fails closes its container and everything inside it. Only
    /// a quote's rule has capture groups.
    pub(super) fn check_whiles(&mut self, captures: &mut Captures) {
        let mut index = 0;
        while index < self.frames.len() {
            let Some(Rule::Open(container)) = self.frames.get(index).map(|frame| frame.rule) else {
                break;
            };
            captures.clear();
            let cx = cx!(self);
            let pos = self.pos;
            let end = match container {
                Container::Quote => block::quote_while(&cx, pos, captures),
                Container::ListBullet | Container::ListOrdered => block::list_while(&cx, pos),
                Container::FrontMatterBody => {
                    let dashes = index
                        .checked_sub(1)
                        .and_then(|outer| self.frames.get(outer))
                        .map_or(3, |outer| usize::try_from(outer.carried).unwrap_or(3));
                    let mut captures = Captures::new();
                    block::front_matter_close(&cx, pos, dashes, &mut captures)
                        .is_none()
                        .then_some(pos)
                }
                #[cfg(feature = "lang-vue")]
                Container::Body(Language::Vue) => {
                    match vue_body_line(
                        &cx,
                        self.parts.arena,
                        &mut self.frames,
                        &mut self.anchor,
                        index,
                        pos,
                    ) {
                        VueLine::Keep => {
                            index += 1;
                            continue;
                        }
                        VueLine::Advance(end) => Some(end),
                        VueLine::Close => None,
                    }
                }
                Container::Body(_) => {
                    (cx.at_start(pos) && !block::is_fence_line(&cx, pos)).then_some(pos)
                }
                #[cfg(feature = "lang-html")]
                Container::BodyPhp => {
                    (cx.at_start(pos) && !block::is_fence_line(&cx, pos)).then_some(pos)
                }
                Container::RawBlock => block::raw_block(&cx, pos),
                Container::Table => block::table_while(&cx, pos).then_some(pos),
                Container::Paragraph => block::paragraph_while(&cx, pos),
                #[cfg(feature = "lang-html-derivative")]
                Container::HtmlRawBody => html::raw_while(&cx, pos),
                #[cfg(feature = "lang-html-derivative")]
                Container::HtmlBlock => html::block_while(&cx, pos),
                #[cfg(not(feature = "lang-html-derivative"))]
                Container::HtmlRawBody | Container::HtmlBlock => None,
                #[cfg(feature = "lang-html")]
                Container::FencePhp => {
                    index += 1;
                    continue;
                }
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
                | Container::HtmlWrap => {
                    index += 1;
                    continue;
                }
            };
            let Some(end) = end else {
                self.frames.truncate(index);
                break;
            };
            let Some(node) = self.frames.get(index).map(|frame| frame.content) else {
                break;
            };
            self.emit(pos, node);
            self.captures(node, end, captures, |group| {
                rules::capture(Pattern::Quote, group)
            });
            self.emit(end, node);
            self.pos = self.pos.max(end);
            self.anchor = Some(end);
            index += 1;
        }
    }

    /// Takes the next match from the cursor. False when nothing matches, or
    /// the line has spent its work.
    pub(super) fn step(&mut self, captures: &mut Captures) -> bool {
        if self.facts.steps.step() {
            self.parts.report.record(Limit::Work);
            return false;
        }
        let from = (self.pos, self.frames.len());
        if self.frames.last().is_some_and(|frame| embeds(frame.rule)) && self.embedded() {
            false
        } else if let Some(hit) = self.find(captures) {
            self.apply(&hit, captures);
            debug_assert!(
                (self.pos, self.frames.len()) != from,
                "the Markdown lexer made no progress at byte {}",
                from.0
            );
            true
        } else {
            false
        }
    }

    /// Applies a match: closes, opens or scopes.
    /// `captures` contains the match's capture groups.
    /// The rules that a group hands text to fill groups of their own, in
    /// [`Lexer::subrun`], so `captures` stays as the match left it.
    pub(super) fn apply(&mut self, hit: &Hit, captures: &Captures) {
        match hit.rule {
            None => self.close(hit, captures),
            Some(rule) => match self.opens(rule, hit.start) {
                Some(container) => self.open(container, rule, hit, captures),
                None => self.scope_match(rule, hit, captures),
            },
        }
    }

    fn scope_match(&mut self, rule: Pattern, hit: &Hit, captures: &Captures) {
        let parent = self.content();
        self.emit(hit.start, parent);
        let node = rules::match_name(rule).map_or(parent, |scope| self.child(parent, scope));
        self.captures(node, hit.end, captures, |group| rules::capture(rule, group));
        self.emit(hit.end, node);
        self.pos = self.pos.max(hit.end);
    }

    /// Gives each capture group of a match its scope, or its rules, in group
    /// order. A group that lies inside an earlier one is scoped inside it. A
    /// group that is empty, or starts after the match, does nothing.
    pub(super) fn captures(
        &mut self,
        base: u32,
        match_end: usize,
        captures: &Captures,
        capture: impl Fn(usize) -> Capture,
    ) {
        let mut open = [(0_u32, 0_usize); NESTING];
        let mut depth: usize = 0;
        for (group, (start, end)) in captures.iter() {
            let capture = capture(group);
            if capture.is_none() || start == end {
                continue;
            }
            if start > match_end {
                break;
            }
            while let Some(&(node, end)) = depth.checked_sub(1).and_then(|i| open.get(i))
                && end <= start
            {
                self.emit(end, node);
                depth -= 1;
            }
            let outer = depth
                .checked_sub(1)
                .and_then(|i| open.get(i))
                .map_or(base, |&(node, _)| node);
            self.emit(start, outer);
            if let Some(list) = capture.list {
                let node = capture.scope.map_or(base, |scope| self.child(base, scope));
                self.subrun(list, start, end, node);
            } else if let Some(scope) = capture.scope {
                debug_assert!(depth < NESTING, "group {group} nests past {NESTING}");
                if let Some(slot) = open.get_mut(depth) {
                    let node = self.child(outer, scope);
                    *slot = (node, end);
                    depth += 1;
                }
            }
        }
        for &(node, end) in open.get(..depth).unwrap_or_default().iter().rev() {
            self.emit(end, node);
        }
    }

    /// Lexes the text from `start` to `end` with `list`'s rules alone, as a
    /// capture group that has rules of its own is. The line looks as if it
    /// ended at `end`, and every container the text opens ends with it.
    /// Its rules fill a table of groups of their own, so the match that
    /// called it keeps its groups.
    fn subrun(&mut self, list: List, start: usize, end: usize, node: u32) {
        if self.at_depth_limit() {
            self.parts.report.record(Limit::Depth);
            self.emit(end, node);
            return;
        }
        let saved = (self.limit, self.pos, self.anchor);
        self.frames.push(Frame {
            rule: Rule::Capture(list),
            name: node,
            content: node,
            saved_anchor: None,
            carried: 0,
            state: None,
        });
        let floor = self.frames.len();
        self.limit = end;
        self.pos = start;
        self.anchor = None;
        let mut captures = Captures::new();
        while self.step(&mut captures) {}
        let top = self.content();
        self.emit(end, top);
        self.frames.truncate(floor - 1);
        (self.limit, self.pos, self.anchor) = saved;
    }
}
