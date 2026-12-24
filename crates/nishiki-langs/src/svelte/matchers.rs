//! The matchers: for each regular expression of the grammar, the function that
//! decides whether it matches at a position and where.
//! A matcher records the capture groups the grammar names with
//! [`Lexer::capture`]. The engine names them.
//!
//! Each follows its expression as an Oniguruma-style backtracking matcher
//! would.
//! Where a quantifier could give characters back, the doc comment shows why it
//! cannot matter.

mod attributes;
mod bodies;
mod special_tags;
mod tags;

use bodies::Body;
use special_tags::PLAIN_MODES;

use super::engine::Lexer;
use super::grammar::Pattern;
use crate::rules::Chars;
use crate::svelte::matchers::tags::Slash;

impl Lexer<'_> {
    /// Whether `pattern` matches at `p`, and where its match ends.
    ///
    /// The arms follow the grammar's order: bodies, comments, special tags,
    /// tags, attributes and text.
    /// It is `#[inline]`, because the scan calls it from `engine`
    /// (`bench/AGENTS.md` rule 13).
    #[expect(clippy::too_many_lines, reason = "one arm per pattern of the grammar")]
    #[inline]
    pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        match pattern {
            Pattern::Body => self.body_at(p).map(|(_, end)| end),
            Pattern::BodyJavaScript => self.body_opens(p, Body::JavaScript),
            Pattern::BodyTypeScriptBlock => self.body_opens(p, Body::TypeScript),
            Pattern::BodyCss => self.body_opens(p, Body::Css),
            Pattern::BodyPostCss => self.body_opens(p, Body::PostCss),
            Pattern::BodyCoffeeScript => self.body_opens(p, Body::CoffeeScript),
            Pattern::BodyScss => self.body_opens(p, Body::Scss),
            Pattern::BodyLess => self.body_opens(p, Body::Less),
            Pattern::BodySass => self.body_opens(p, Body::Sass),
            Pattern::BodyTypeScriptLine => self.body_ts_line(p),
            Pattern::BodyTemplate => self.template_opens(p),
            Pattern::BodyJavaScriptEnd
            | Pattern::BodyCssEnd
            | Pattern::BodyPostCssEnd
            | Pattern::BodyCoffeeScriptEnd
            | Pattern::BodyScssEnd
            | Pattern::BodyLessEnd
            | Pattern::BodySassEnd => self.starts(p, b"</").then_some(p),
            Pattern::TagsLangAt0End => {
                (self.starts(p, b"</") || self.starts(p, b"/>")).then_some(p)
            }
            Pattern::BodyTypeScriptLineEnd => self.body_ts_line_end(p),
            Pattern::BodyTypeScriptBlockWhile => self.body_ts_block_while(p),
            Pattern::BodyTemplateEnd => self.starts(p, b"</template").then_some(p),

            Pattern::Comments => self.lit(p, b"<!--"),
            Pattern::CommentsEnd => self.lit(p, b"-->"),
            Pattern::CommentsAt0 => self.comment_component(p),
            Pattern::CommentsAt0End => self.starts(p, b"-->").then_some(p),
            Pattern::CommentsAt0At0 => self.comment_component_body(p),
            Pattern::CommentsAt1 => self.comment_invalid(p),

            Pattern::NestedSpecialTagsKeywordsGroup2At0 => self.if_else_keyword(p),
            Pattern::NestedSpecialTagsKeywordsGroup2At1 => self.lit_in(p, &[b"each", b"key"]),
            Pattern::NestedSpecialTagsKeywordsGroup2At2 => {
                self.lit_in(p, &[b"await", b"then", b"catch"])
            }
            Pattern::NestedSpecialTagsKeywordsGroup2At3 => self.lit(p, b"snippet"),
            Pattern::NestedSpecialTagsKeywordsGroup2At4 => self.lit(p, b"html"),
            Pattern::NestedSpecialTagsKeywordsGroup2At5 => self.lit(p, b"render"),
            Pattern::NestedSpecialTagsKeywordsGroup2At6 => self.lit(p, b"debug"),
            Pattern::NestedSpecialTagsKeywordsGroup2At7 => self.lit(p, b"const"),
            Pattern::SpecialTagsKeywords => self.special_tag_keyword(p),
            Pattern::SpecialTagsVoid => self.special_tag(p, |b| b == b':' || b == b'@'),
            Pattern::SpecialTagsBlockBegin => self.special_tag(p, |b| b == b'#'),
            Pattern::SpecialTagsBlockEnd => self.special_tag(p, |b| b == b'/'),
            Pattern::SpecialTagsBlockBeginEnd
            | Pattern::SpecialTagsBlockEndEnd
            | Pattern::AttributesAttachEnd
            | Pattern::AttributesInterpolatedEnd => self.lit_capture1(p, b"}"),

            Pattern::SpecialTagsModesAt0 => self.mode(p, PLAIN_MODES),
            Pattern::SpecialTagsModesAt1 => self.mode(p, &[b"snippet"]),
            Pattern::SpecialTagsModesAt2 => self.mode(p, &[b"const"]),
            Pattern::SpecialTagsModesAt3 => self.mode(p, &[b"each"]),
            Pattern::SpecialTagsModesAt4 => self.mode(p, &[b"await"]),
            Pattern::SpecialTagsModesAt5 => self.mode(p, &[b"debug"]),
            Pattern::SpecialTagsModesAt0End
            | Pattern::SpecialTagsModesAt1End
            | Pattern::SpecialTagsModesAt1At2End
            | Pattern::SpecialTagsModesAt1At3End
            | Pattern::SpecialTagsModesAt2End
            | Pattern::SpecialTagsModesAt2At3End
            | Pattern::SpecialTagsModesAt3End
            | Pattern::SpecialTagsModesAt3At1End
            | Pattern::SpecialTagsModesAt4End
            | Pattern::SpecialTagsModesAt4At1End
            | Pattern::SpecialTagsModesAt5End => (self.at(p) == b'}').then_some(p),
            Pattern::SpecialTagsModesAt1At0 => self.snippet_generics_head(p),
            Pattern::SpecialTagsModesAt1At1 => (self.prev(p) == Some(b'<')).then_some(p),
            Pattern::SpecialTagsModesAt1At1End => (self.at(p) == b'>').then_some(p),
            Pattern::SpecialTagsModesAt1At2 => self.after_type_parameters(p).then_some(p),
            Pattern::SpecialTagsModesAt2At1 => self.const_binding(p),
            Pattern::SpecialTagsModesAt2At1End => matches!(self.at(p), b':' | b'=').then_some(p),
            Pattern::SpecialTagsModesAt2At2 => (self.at(p) == b':').then_some(p),
            Pattern::SpecialTagsModesAt2At2End | Pattern::SpecialTagsModesAt2At3 => {
                (self.at(p) == b'=').then_some(p)
            }
            Pattern::DestructuringConstAt0 | Pattern::DestructuringAt0 => {
                (self.at(p) == b'{').then_some(p)
            }
            Pattern::DestructuringConstAt0End
            | Pattern::DestructuringAt0End
            | Pattern::InterpolationAt0At0End => (self.prev(p) == Some(b'}')).then_some(p),
            Pattern::DestructuringConstAt1 | Pattern::DestructuringAt1 => {
                (self.at(p) == b'[').then_some(p)
            }
            Pattern::DestructuringConstAt1End | Pattern::DestructuringAt1End => {
                (self.prev(p) == Some(b']')).then_some(p)
            }
            Pattern::SpecialTagsModesAt3At0 | Pattern::SpecialTagsModesAt4At0 => self.mode_at_g(p),
            Pattern::SpecialTagsModesAt3At0End => self.each_expression_ends(p).then_some(p),
            Pattern::SpecialTagsModesAt3At1 => self.each_as_or_delim(p),
            Pattern::SpecialTagsModesAt3At1At1 => self.lit(p, b"("),
            Pattern::SpecialTagsModesAt3At1At1End => self.each_index_close(p),
            Pattern::SpecialTagsModesAt3At1At2 => self.each_ident(p),
            Pattern::SpecialTagsModesAt3At1At3 | Pattern::SpecialTagsModesAt5At1 => {
                self.lit(p, b",")
            }
            Pattern::SpecialTagsModesAt4At0End => self.await_then_or_close(p),
            Pattern::SpecialTagsModesAt4At1 => self.await_after_then(p),
            Pattern::SpecialTagsModesAt5At0 => self.ident(p),

            Pattern::TagsNameAt0 => self.svelte_tag_name(p),
            Pattern::TagsNameAt1 => self.lit(p, b"slot"),
            Pattern::TagsNameAt2 => self.component_name(p),
            Pattern::TagsNameAt3 => self.custom_element_name(p),
            Pattern::TagsNameAt4 => self.html_tag_name(p),
            Pattern::NestedTagsNameAt2Group1At1 => self.lit(p, b"."),
            Pattern::TagsStartNode | Pattern::TagsGeneralStart => self.tag_open(p),
            Pattern::TagsGeneralEnd => self.tag_close_open(p),
            Pattern::TagsEndNode => self.end_node(p),
            Pattern::TagsLang => self.tag_lang_open(p),
            Pattern::TagsLangEnd => self.tag_lang_end(p),
            Pattern::TagsLangAt0 => self.at_g(p).then(|| self.lang_attribute(p)).flatten(),
            Pattern::SpecialTagsModesAt1At3
            | Pattern::TagsLangStartAttributes
            | Pattern::TagsStartAttributes => self.at_g(p).then_some(p),
            Pattern::TagsLangStartAttributesEnd => self.tag_lang_attrs_end(p),
            Pattern::GenericsDoubleQuoted => self.generics(p, b'"'),
            Pattern::GenericsSingleQuoted => self.generics(p, b'\''),
            Pattern::GenericsDoubleQuotedEnd => self.lit_capture1(p, br#"""#),
            Pattern::GenericsSingleQuotedEnd => self.lit_capture1(p, b"'"),

            Pattern::AttributesCommentsAt0 => self.lit(p, b"//").map(|_| self.lim()),
            Pattern::AttributesCommentsAt1 => self.lit(p, b"/*"),
            Pattern::AttributesCommentsAt1End => self.lit(p, b"*/"),
            Pattern::AttributesDirectivesKeywordsAt0 => self.lit_in(p, &[b"on", b"use", b"bind"]),
            Pattern::AttributesDirectivesKeywordsAt1 => {
                self.lit_in(p, &[b"transition", b"in", b"out", b"animate"])
            }
            Pattern::AttributesDirectivesKeywordsAt2 => self.lit(p, b"let"),
            Pattern::AttributesDirectivesKeywordsAt3 => self.lit_in(p, &[b"class", b"style"]),
            Pattern::AttributesDirectivesTypesAssignedAt0 => self.directive_bind_this(p),
            Pattern::AttributesDirectivesTypesAssignedAt1
            | Pattern::AttributesDirectivesTypesAt1 => {
                self.after_word(p, &[b"bind"]).then(|| self.lim())
            }
            Pattern::AttributesDirectivesTypesAssignedAt2 => {
                self.after_word(p, &[b"class"]).then(|| self.lim())
            }
            Pattern::AttributesDirectivesTypesAssignedAt3 => {
                self.after_word(p, &[b"style"]).then(|| self.lim())
            }
            Pattern::AttributesDirectivesTypesAt0 => {
                self.after_word(p, &[b"on"]).then(|| self.lim())
            }
            Pattern::AttributesDirectivesTypesAt2 => self
                .after_word(p, &[b"use", b"transition", b"in", b"out", b"animate"])
                .then(|| self.lim()),
            Pattern::AttributesDirectivesTypesAt3 => self
                .after_word(p, &[b"let", b"class", b"style"])
                .then(|| self.lim()),
            Pattern::NestedTagsNameAt2Group1At0 | Pattern::NestedAttributesDirectivesGroup5At0 => {
                let end = self.word_end(p);
                (end > p).then_some(end)
            }
            Pattern::NestedAttributesDirectivesGroup5At1 => self.lit(p, b"|"),
            Pattern::AttributesDirectives => self.directive(p),
            Pattern::AttributesDirectivesEnd | Pattern::AttributesKeyvalueEnd => {
                let next = self.space_end(p);
                (next < self.lim() && self.at(next) != b'=').then_some(p)
            }
            Pattern::AttributesDirectivesAt0 | Pattern::AttributesKeyvalueAt0 => self.lit(p, b"="),
            Pattern::AttributesDirectivesAt0End | Pattern::AttributesKeyvalueAt0End => {
                self.attribute_assign_end(p)
            }
            Pattern::InterpolationAt0 => self.lit(p, b"{"),
            Pattern::SpecialTagsVoidEnd | Pattern::InterpolationAt0End => self.lit(p, b"}"),
            Pattern::InterpolationAt0At0 => {
                (self.at_g(p) && self.at(self.space_end(p)) == b'{').then(|| self.space_end(p))
            }
            Pattern::AttributesValueAt1 => self.number_value(p),
            Pattern::AttributesValueAt2 => self.attribute_unquoted(p),
            Pattern::AttributesValueAt3 => self.attribute_quote_open(p),
            Pattern::AttributesValueAt3End => self.begin_text_at(p).map(|width| p + width),
            Pattern::NestedAttributesKeyvalueGroup0At0 => self.lit(p, b"--").map(|_| self.lim()),
            Pattern::NestedAttributesKeyvalueGroup0At1 => Some(self.lim()).filter(|&end| end > p),
            Pattern::AttributesKeyvalue => self.attribute_key(p),
            Pattern::AttributesAttach => self.attribute_attach(p),
            Pattern::AttributesInterpolated => self.attribute_interpolated(p),
            Pattern::TagsVoid => self.void_tag_open(p),
            Pattern::TagsVoidEnd => self.void_tag_end(p),
            Pattern::TagsGeneralEndEnd | Pattern::TagsGeneralStartEnd => self.tag_general_end(
                p,
                if pattern == Pattern::TagsGeneralStartEnd {
                    Slash::Optional
                } else {
                    Slash::Refused
                },
            ),
            Pattern::TagsStartAttributesEnd => {
                (self.at(p) == b'>' || self.starts(p, b"/>")).then_some(p)
            }
            Pattern::ScopeAt4 => self
                .prev(p)
                .is_some_and(|b| b == b'>' || b == b'}')
                .then_some(p),
            Pattern::ScopeAt4End => matches!(self.at(p), b'<' | b'{').then_some(p),
        }
    }

    /// The end of the first of `words` at `p`, with no word boundary.
    fn lit_in(&self, p: usize, words: &[&[u8]]) -> Option<usize> {
        words.iter().find_map(|word| self.lit(p, word))
    }

    /// `(text)`, the whole match as group 1.
    fn lit_capture1(&mut self, p: usize, text: &[u8]) -> Option<usize> {
        let end = self.lit(p, text)?;
        self.capture(1, p, end);
        Some(end)
    }
}
