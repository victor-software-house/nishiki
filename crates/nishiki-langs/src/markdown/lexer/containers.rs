//! Opening and closing containers, carried frame state, and depth limits.

use super::{Frame, Hit, Lexer, Rule};
use crate::{
    Language,
    arena::ROOT,
    limits::Limit,
    markdown::{
        block,
        captures::Captures,
        rules::{self, End, Pattern},
        state::Container,
    },
};

impl Lexer<'_> {
    /// The container a rule opens, or none for a rule that only scopes text.
    pub(super) fn opens(&self, rule: Pattern, start: usize) -> Option<Container> {
        let byte = self.line.as_bytes().get(start).copied();
        Some(match rule {
            Pattern::FrontMatter => Container::FrontMatter,
            Pattern::FrontMatterBegin => Container::FrontMatterBody,
            Pattern::Quote => Container::Quote,
            Pattern::Bullet => Container::ListBullet,
            Pattern::Ordered => Container::ListOrdered,
            Pattern::FenceLanguage => self.opened.as_ref().and_then(|open| open.embed)?.fence(),
            Pattern::FencePlain => Container::FencePlain,
            Pattern::EmbedBegin => match self.frames.last()?.rule {
                Rule::Open(Container::Fence(lang)) => Container::Body(lang),
                #[cfg(feature = "lang-html")]
                Rule::Open(Container::FencePhp) => Container::BodyPhp,
                Rule::Open(_) | Rule::Capture(_) => return None,
            },
            Pattern::RawBlock => Container::RawBlock,
            Pattern::Comment => Container::Comment,
            Pattern::Table => Container::Table,
            Pattern::Paragraph => Container::Paragraph,
            Pattern::Bold if byte == Some(b'*') => Container::BoldStar,
            Pattern::Bold => Container::BoldUnder,
            Pattern::Italic if byte == Some(b'*') => Container::ItalicStar,
            Pattern::Italic => Container::ItalicUnder,
            #[cfg(feature = "lang-html-derivative")]
            Pattern::HtmlRaw => Container::HtmlRaw,
            #[cfg(feature = "lang-html-derivative")]
            Pattern::HtmlRawBody => Container::HtmlRawBody,
            #[cfg(feature = "lang-html-derivative")]
            Pattern::HtmlBlock => Container::HtmlBlock,
            #[cfg(feature = "lang-html-derivative")]
            Pattern::Html => Container::HtmlInline,
            #[cfg(feature = "lang-html-derivative")]
            Pattern::HtmlWrap => Container::HtmlWrap,
            Pattern::Separator
            | Pattern::Heading
            | Pattern::Fence
            | Pattern::VueFence
            | Pattern::LinkDefinition
            | Pattern::TablePipe
            | Pattern::TableSeparator
            | Pattern::TableCell
            | Pattern::Setext1
            | Pattern::Setext2
            | Pattern::Level1
            | Pattern::Level2
            | Pattern::Level3
            | Pattern::Level4
            | Pattern::Level5
            | Pattern::Level6
            | Pattern::Ampersand
            | Pattern::Bracket
            | Pattern::Raw
            | Pattern::Strike
            | Pattern::Escape
            | Pattern::ImageInline
            | Pattern::ImageReference
            | Pattern::LinkEmail
            | Pattern::LinkInternet
            | Pattern::LinkInline
            | Pattern::LinkReference
            | Pattern::LinkReferenceLiteral
            | Pattern::LinkReferenceShortcut => return None,
        })
    }

    /// Keeps a container that cannot open out of the tree.
    ///
    /// Its opening text stays in the container that is open. So does the rest
    /// of the line when it opens with no text. A refusal with no text ends
    /// the window, which moves the cursor past it. Otherwise the rule would
    /// match again at its end and be refused again without progress.
    fn refuse(&mut self, hit: &Hit, parent: u32) {
        if hit.end > hit.start {
            self.emit(hit.end, parent);
            self.pos = hit.end;
        } else {
            self.emit(self.limit, parent);
            self.pos = self.limit + 1;
        }
    }

    /// Opens `container` for a match of `rule`.
    ///
    /// A container opened outside a capture group stays open between lines,
    /// so it is a state. A paragraph opens on nearly every line in the same
    /// state, so the last one opened is reused.
    pub(super) fn open(
        &mut self,
        container: Container,
        rule: Pattern,
        hit: &Hit,
        captures: &Captures,
    ) {
        let parent = self.content();
        self.emit(hit.start, parent);
        let opened = self.opened.take();
        if self.at_depth_limit() {
            self.parts.report.record(Limit::Depth);
            self.refuse(hit, parent);
            return;
        }
        let in_capture = self
            .frames
            .iter()
            .any(|frame| matches!(frame.rule, Rule::Capture(_)));
        let parent_state = if in_capture {
            None
        } else {
            self.frames.iter().rev().find_map(|frame| frame.state)
        };
        let cached = match (container, parent_state, self.scratch.markdown.paragraph) {
            (Container::Paragraph, Some(from), Some((was, stack, state))) if from == was => {
                Some((stack, state))
            }
            _ => None,
        };
        let (name, content, carried, state) = if let Some((stack, state)) = cached {
            (stack, stack, 0, Some(state))
        } else {
            let name = self.path(parent, rules::names(container));
            let content = self.path(name, rules::content_name(container));
            let carried = self.carried(container, opened, content);
            let state = if in_capture {
                None
            } else {
                let Some(state) = self.parts.arena.push(
                    parent_state.unwrap_or(ROOT),
                    container.code(),
                    carried,
                    content,
                ) else {
                    self.parts.report.record(Limit::Nodes);
                    self.refuse(hit, parent);
                    return;
                };
                if let (Container::Paragraph, Some(from)) = (container, parent_state) {
                    self.scratch.markdown.paragraph = Some((from, content, state));
                }
                Some(state)
            };
            (name, content, carried, state)
        };
        self.anchored = self.anchored.min(self.frames.len());
        self.frames.push(Frame {
            rule: Rule::Open(container),
            name,
            content: name,
            saved_anchor: self.anchor,
            carried,
            state,
        });
        self.captures(name, hit.end, captures, |group| rules::capture(rule, group));
        self.emit(hit.end, name);
        if let Some(frame) = self.frames.last_mut() {
            frame.content = content;
        }
        self.anchor = Some(hit.end);
        self.pos = self.pos.max(hit.end);
    }

    /// The carried value of a frame that opens `container`, whose content
    /// scopes are `content`.
    ///
    /// A fence keeps what its opening line held in `opened`.
    /// A body that another language lexes keeps that language's first state.
    /// Front matter keeps the number of its dashes.
    fn carried(
        &mut self,
        container: Container,
        opened: Option<block::FenceOpen>,
        content: u32,
    ) -> u32 {
        match container {
            Container::Fence(_) | Container::FencePlain => {
                opened.map_or(0, |open| open.fence.carried())
            }
            Container::Body(lang) if lang != Language::Markdown => {
                lang.start_embedded(self.parts.arena, content)
            }
            #[cfg(feature = "lang-html")]
            Container::FencePhp => opened.map_or(0, |open| open.fence.carried()),
            #[cfg(feature = "lang-html")]
            Container::BodyPhp => Language::Html.start_embedded(self.parts.arena, content),
            #[cfg(feature = "lang-yaml")]
            Container::FrontMatterBody => Language::Yaml.start_embedded(self.parts.arena, content),
            #[cfg(not(feature = "lang-yaml"))]
            Container::FrontMatterBody => 0,
            #[cfg(feature = "lang-html-derivative")]
            Container::HtmlRawBody
            | Container::HtmlBlock
            | Container::HtmlInline
            | Container::HtmlWrap => {
                Language::HtmlDerivative.start_embedded(self.parts.arena, content)
            }
            #[cfg(not(feature = "lang-html-derivative"))]
            Container::HtmlRawBody
            | Container::HtmlBlock
            | Container::HtmlInline
            | Container::HtmlWrap => 0,
            Container::FrontMatter => {
                let dashes = self.line.bytes().take_while(|&b| b == b'-').count();
                u32::try_from(dashes).unwrap_or(u32::MAX)
            }
            Container::Base
            | Container::Quote
            | Container::ListBullet
            | Container::ListOrdered
            | Container::Body(_)
            | Container::RawBlock
            | Container::Table
            | Container::Paragraph
            | Container::Comment
            | Container::BoldStar
            | Container::BoldUnder
            | Container::ItalicStar
            | Container::ItalicUnder
            | Container::HtmlRaw => 0,
        }
    }

    pub(super) fn close(&mut self, hit: &Hit, captures: &Captures) {
        let Some(frame) = self.frames.last().copied() else {
            return;
        };
        let Rule::Open(container) = frame.rule else {
            return;
        };
        self.emit(hit.start, frame.content);
        if let Some(end) = rules::end(container) {
            self.end_captures(end, frame.name, hit.end, captures);
        }
        self.emit(hit.end, frame.name);
        self.frames.pop();
        self.anchor = frame.saved_anchor;
        self.pos = self.pos.max(hit.end);
    }

    /// The capture groups of `end`'s match, which ends at `match_end`.
    fn end_captures(&mut self, end: End, base: u32, match_end: usize, captures: &Captures) {
        match end {
            #[cfg(feature = "lang-html-derivative")]
            End::HtmlRaw => self.html_raw_end(base, captures),
            End::FrontMatter | End::Fence | End::Comment | End::Bold | End::Italic => {
                self.captures(base, match_end, captures, |group| {
                    rules::end_capture(end, group)
                });
            }
        }
    }
}
