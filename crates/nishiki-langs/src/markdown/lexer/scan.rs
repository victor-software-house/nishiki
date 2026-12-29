//! Candidate start checks and rule matching for the Markdown lexer.

use super::super::captures::Captures;
#[cfg(feature = "lang-html-derivative")]
use super::super::html;
use super::super::inline::Emphasis;
use super::super::rules::{self, End, List, Pattern};
use super::super::state::{Container, Fence};
use super::super::text::Cx;
use super::super::{block, inline};
use super::{Hit, Lexer, Rule};
use crate::Language;
use crate::markdown::rules::BlockPlace;

/// Where the rules of a container can start a match, so that the lexer tries
/// them only at those positions. A position it skips is one where every rule
/// fails at its first byte, so the matches do not change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Starts {
    /// Nowhere: the container has no rule and no closing rule.
    Nowhere,
    /// Where `^` or `\G` matches, and at a blank or `[` (a definition may
    /// start anywhere).
    Block,
    /// Where `^` or `\G` matches only.
    Anchored,
    /// At a byte that opens an inline rule, and at the start of the line,
    /// where a setext underline may.
    Inline,
    /// At `-`, where `-->` starts.
    Dash,
    /// Anywhere.
    Anywhere,
}

impl Starts {
    fn of(container: Container) -> Self {
        if rules::injects_vue_fence(container) {
            return Self::Anchored;
        }
        match container {
            Container::Base | Container::Quote | Container::ListBullet | Container::ListOrdered => {
                Self::Block
            }
            Container::Body(lang) if lang == Language::Markdown => Self::Block,
            Container::Fence(_) | Container::FencePlain | Container::FrontMatter => Self::Anchored,
            #[cfg(feature = "lang-html")]
            Container::FencePhp => Self::Anchored,
            #[cfg(feature = "lang-html")]
            Container::BodyPhp => Self::Nowhere,
            Container::Body(_)
            | Container::FrontMatterBody
            | Container::RawBlock
            | Container::HtmlRawBody
            | Container::HtmlBlock
            | Container::HtmlInline
            | Container::HtmlWrap => Self::Nowhere,
            Container::Comment => Self::Dash,
            Container::HtmlRaw | Container::Table => Self::Anywhere,
            Container::Paragraph
            | Container::BoldStar
            | Container::BoldUnder
            | Container::ItalicStar
            | Container::ItalicUnder => Self::Inline,
        }
    }

    fn of_list(list: List) -> Self {
        match list {
            List::Heading => Self::Anywhere,
            List::Inline | List::HeadingText | List::LinkText | List::StrikeText => Self::Inline,
        }
    }

    fn may_start(self, cx: &Cx<'_>, p: usize) -> bool {
        match self {
            Self::Nowhere => false,
            Self::Anywhere => true,
            Self::Anchored => cx.at_start(p),
            Self::Block => {
                cx.at_start(p)
                    || cx.get(p).is_some_and(|b| {
                        b == b'[' || b.is_ascii_whitespace() || b == 0x0b || b >= 0x80
                    })
            }
            Self::Inline => cx.get(p).is_some_and(|b| {
                matches!(
                    b,
                    b'&' | b'<' | b'*' | b'_' | b'`' | b'~' | b'\\' | b'!' | b'['
                ) || (p == 0 && matches!(b, b'-' | b'='))
            }),
            Self::Dash => cx.get(p) == Some(b'-'),
        }
    }
}

/// The bytes that open an inline rule, as a table.
#[expect(
    clippy::as_conversions,
    reason = "`usize::from` is not `const`, and a byte always fits"
)]
const INLINE_START: [bool; 256] = {
    let mut table = [false; 256];
    let mut bytes: &[u8] = b"&<*_`~\\![";
    while let Some((&b, rest)) = bytes.split_first() {
        let idx = b as usize;
        if idx < table.len()
            && let Some((slot, _)) = table.split_at_mut(idx).1.split_first_mut()
        {
            *slot = true;
        }
        bytes = rest;
    }
    table
};

impl Lexer<'_> {
    /// The first match at or after the cursor: the closing rule first at each
    /// position, then the container's rules in order.
    ///
    /// In inline text it skips to the next byte that opens an inline rule.
    /// The first byte of the line may also start a setext underline.
    pub(super) fn find(&mut self, captures: &mut Captures) -> Option<Hit> {
        let (end, list, starts) = self.frames.last().map_or_else(
            || (None, rules::patterns(Container::Base), Starts::Block),
            |frame| match frame.rule {
                Rule::Open(container) => (
                    rules::end(container).map(|end| (end, container)),
                    rules::patterns(container),
                    Starts::of(container),
                ),
                Rule::Capture(list) => (None, rules::list_patterns(list), Starts::of_list(list)),
            },
        );
        let line = self.line.as_bytes();
        let mut start = self.pos;
        if starts == Starts::Nowhere {
            return None;
        }
        while start <= self.limit {
            match starts {
                Starts::Nowhere => return None,
                Starts::Inline => {
                    let stop = self.limit.min(line.len());
                    if start >= stop {
                        return None;
                    }
                    let first = start == 0 && matches!(line.first(), Some(b'-' | b'='));
                    if !first {
                        start +=
                            line.get(start..stop)
                                .unwrap_or_default()
                                .iter()
                                .position(|&b| {
                                    INLINE_START.get(usize::from(b)).copied().unwrap_or(false)
                                })?;
                    }
                }
                Starts::Anchored => {
                    if !starts.may_start(&cx!(self), start) {
                        if let Some(anchor) = self.anchor
                            && anchor > start
                        {
                            start = anchor;
                            continue;
                        }
                        return None;
                    }
                }
                Starts::Block | Starts::Dash | Starts::Anywhere => {
                    if !starts.may_start(&cx!(self), start) {
                        start += 1;
                        continue;
                    }
                }
            }
            if let Some((end, container)) = end
                && let Some(hit) = self.try_end(end, container, start, captures)
            {
                return Some(hit);
            }
            let byte = line.get(start).copied().unwrap_or(b'\n');
            let (place, first) = if starts == Starts::Block {
                let cx = cx!(self);
                let place = if cx.at_start(start) { BlockPlace::Start } else { BlockPlace::Later };
                (place, cx.at(cx.skip_space(start)))
            } else {
                (BlockPlace::Later, 0)
            };
            for &rule in list {
                let skip = match starts {
                    Starts::Inline => !rule.opens_with(byte),
                    Starts::Block => !rule.opens_block(place, byte, first),
                    Starts::Nowhere | Starts::Anchored | Starts::Dash | Starts::Anywhere => false,
                };
                if skip {
                    #[cfg(debug_assertions)]
                    {
                        let hit = self.try_rule(rule, start, captures);
                        assert!(
                            hit.is_none(),
                            "{rule:?} matches at byte {start} outside the bytes it opens with"
                        );
                    }
                    continue;
                }
                if let Some(hit) = self.try_rule(rule, start, captures) {
                    return Some(hit);
                }
            }
            start += 1;
        }
        None
    }

    /// The match of the open container's closing rule at `start`.
    ///
    /// Front matter's closing rule applies last, so on the first line that
    /// it would close, the front matter begins instead.
    fn try_end(
        &self,
        end: End,
        container: Container,
        start: usize,
        captures: &mut Captures,
    ) -> Option<Hit> {
        captures.clear();
        let cx = cx!(self);
        let end_pos = match end {
            End::Fence => {
                let carried = self.frames.last().map_or(0, |frame| frame.carried);
                block::fence_close(&cx, start, Fence::from_carried(carried), captures)
            }
            End::FrontMatter => {
                if self.first_line {
                    return None;
                }
                let carried = self.frames.last().map_or(3, |frame| frame.carried);
                let dashes = usize::try_from(carried).unwrap_or(3);
                block::front_matter_close(&cx, start, dashes, captures)
            }
            End::Comment => block::comment_close(&cx, start, captures),
            #[cfg(feature = "lang-html-derivative")]
            End::HtmlRaw => html::raw_close(&cx, start, captures),
            End::Bold => {
                let mark = if container == Container::BoldStar { b'*' } else { b'_' };
                inline::bold_close(&cx, start, mark, captures)
            }
            End::Italic => {
                let mark = if container == Container::ItalicStar { b'*' } else { b'_' };
                inline::italic_close(&cx, start, mark, captures)
            }
        }?;
        Some(Hit {
            rule: None,
            start,
            end: end_pos,
        })
    }

    /// The match of `rule` at `start`.
    ///
    /// A link definition leads with `\s*`, so only the start of a run of
    /// blanks can start one.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per rule; the tables are borrowed in the arms that read them"
    )]
    pub(super) fn try_rule(
        &mut self,
        rule: Pattern,
        start: usize,
        captures: &mut Captures,
    ) -> Option<Hit> {
        captures.clear();
        #[cfg(feature = "lang-html-derivative")]
        if rule == Pattern::Html {
            return self.html_opens(start).then_some(Hit {
                rule: Some(rule),
                start,
                end: start,
            });
        }
        let cx = cx!(self);
        let mut rule = rule;
        let end = match rule {
            Pattern::FrontMatter => {
                if !self.first_line || self.frames.len() != 1 {
                    return None;
                }
                block::front_matter_open(&cx, start)
            }
            Pattern::FrontMatterBegin => block::front_matter_begin(&cx, start, captures),
            Pattern::Separator => block::separator(&cx, start),
            Pattern::Heading => block::heading(&cx, start, captures),
            Pattern::Quote => block::quote(&cx, start, captures),
            Pattern::Bullet => block::bullet(&cx, start, captures),
            Pattern::Ordered => block::ordered(&cx, start, captures),
            Pattern::Fence | Pattern::VueFence => {
                let open = if rule == Pattern::VueFence {
                    block::injected_fence_open(&cx, start, captures)
                } else {
                    block::fence_open(&cx, start, captures)
                }?;
                let end = open.end;
                rule =
                    if open.embed.is_none() { Pattern::FencePlain } else { Pattern::FenceLanguage };
                self.opened = Some(open);
                Some(end)
            }
            Pattern::RawBlock => block::raw_block(&cx, start),
            Pattern::LinkDefinition => {
                if start > self.pos && cx.space_before(start) > 0 {
                    return None;
                }
                block::link_definition(&cx, start, captures)
            }
            Pattern::Comment => block::comment_open(&cx, start, captures),
            Pattern::Table => block::table(&cx, start, captures),
            Pattern::Paragraph => block::paragraph(&cx, start),
            Pattern::EmbedBegin => embed_begin(&cx, start),
            Pattern::TablePipe => (cx.get(start) == Some(b'|')).then_some(start + 1),
            Pattern::TableSeparator => block::table_separator(&cx, start, captures),
            Pattern::TableCell => block::table_cell(&cx, start, captures),
            Pattern::Setext1 => block::setext(&cx, start, b'='),
            Pattern::Setext2 => block::setext(&cx, start, b'-'),
            Pattern::Level1 => block::heading_part(&cx, start, 1, captures),
            Pattern::Level2 => block::heading_part(&cx, start, 2, captures),
            Pattern::Level3 => block::heading_part(&cx, start, 3, captures),
            Pattern::Level4 => block::heading_part(&cx, start, 4, captures),
            Pattern::Level5 => block::heading_part(&cx, start, 5, captures),
            Pattern::Level6 => block::heading_part(&cx, start, 6, captures),
            Pattern::Ampersand => inline::ampersand(&cx, start),
            Pattern::Bracket => inline::bracket(&cx, start),
            Pattern::Bold => inline::emphasis_open(
                &cx,
                &mut self.scratch.markdown.runs,
                start,
                Emphasis::Bold,
                captures,
            ),
            Pattern::Italic => inline::emphasis_open(
                &cx,
                &mut self.scratch.markdown.runs,
                start,
                Emphasis::Italic,
                captures,
            ),
            Pattern::Raw => inline::raw(&cx, &mut self.scratch.markdown.runs, start, captures),
            Pattern::Strike => {
                inline::strikethrough(&cx, &mut self.scratch.markdown.runs, start, captures)
            }
            Pattern::Escape => inline::escape(&cx, start),
            Pattern::ImageInline => {
                inline::image_inline(&cx, &mut self.scratch.markdown.runs, start, captures)
            }
            Pattern::ImageReference => inline::image_reference(&cx, start, captures),
            Pattern::LinkEmail => inline::link_email(&cx, start, captures),
            Pattern::LinkInternet => inline::link_internet(&cx, start, captures),
            Pattern::LinkInline => {
                inline::link_inline(&cx, &mut self.scratch.markdown.runs, start, captures)
            }
            Pattern::LinkReference => inline::link_reference(&cx, start, captures),
            Pattern::LinkReferenceLiteral => inline::link_reference_literal(&cx, start, captures),
            Pattern::LinkReferenceShortcut => inline::link_reference_shortcut(&cx, start, captures),
            Pattern::FenceLanguage | Pattern::FencePlain => None,
            #[cfg(feature = "lang-html-derivative")]
            Pattern::HtmlRaw => html::raw_open(&cx, start),
            #[cfg(feature = "lang-html-derivative")]
            Pattern::HtmlRawBody => Some(cx.skip_space(start)),
            #[cfg(feature = "lang-html-derivative")]
            Pattern::HtmlBlock => html::block_open(&cx, start),
            #[cfg(feature = "lang-html-derivative")]
            Pattern::HtmlWrap => html::wrap_open(&cx, start),
            #[cfg(feature = "lang-html-derivative")]
            Pattern::Html => None,
        }?;
        Some(Hit {
            rule: Some(rule),
            start,
            end,
        })
    }
}

/// `(^|\G)(\s*)(.*)`, the rule that starts the lines of an embedded
/// language. It matches at the end of the fence's opening line, where `\G`
/// is, and takes no text. On a line it only matches for itself, it takes the
/// whole line.
fn embed_begin(cx: &Cx<'_>, p: usize) -> Option<usize> {
    if !cx.at_start(p) {
        return None;
    }
    let text = cx.skip_space(p);
    if text >= cx.end {
        return Some(cx.end);
    }
    Some(cx.skip(text, |b| b != b'\n'))
}
