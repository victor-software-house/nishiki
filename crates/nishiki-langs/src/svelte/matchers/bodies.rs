//! Embedded script, style and template bodies, and HTML comments.

use crate::{
    rules::Chars,
    svelte::{
        engine::{Lexer, closing_tag},
        grammar::{Pattern, Rule},
    },
};

/// The language a tag's body is in, from the tag and its `lang` or `type`
/// value: the selectors of the grammar's injections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Body {
    JavaScript,
    TypeScript,
    CoffeeScript,
    Css,
    PostCss,
    Scss,
    Less,
    Sass,
    /// A body no injection Shiki loads applies to, which stays plain.
    Plain,
}

impl Lexer<'_> {
    /// The language of the body of the language tag the innermost rule
    /// sits in.
    /// It comes from the injections' selectors: the tag (`meta.$1`) and its
    /// `lang` value (`meta.lang.$3`), when it has one.
    /// The walk reads both from the open rules' begin texts.
    /// A rule between them that hides the bodies ([`Rule::hides_template`])
    /// keeps the selectors from containing.
    fn body(&self) -> Body {
        let mut lang = None;
        let tag = self.open_rules().find_map(|(index, rule)| {
            #[expect(
                clippy::wildcard_enum_match_arm,
                reason = "only TagsLang and TagsLangAt0 supply the enclosing tag and lang"
            )]
            match rule {
                Rule::TagsLang => Some(Some(self.begin_text_of(index))),
                Rule::TagsLangAt0 => {
                    lang = Some(self.begin_text_of(index));
                    None
                }
                _ => rule.hides_template().then_some(None),
            }
        });
        let Some(tag) = tag.flatten() else {
            return Body::Plain;
        };
        let script_or_style = tag == "script" || tag == "style";
        match (tag, lang) {
            ("script", None) => Body::JavaScript,
            (_, Some("js" | "javascript")) if script_or_style => Body::JavaScript,
            (_, Some("ts" | "typescript")) if script_or_style => Body::TypeScript,
            (_, Some("coffee")) if script_or_style => Body::CoffeeScript,
            ("style", None | Some("css")) => Body::Css,
            ("style", Some("postcss")) => Body::PostCss,
            ("style", Some("scss")) => Body::Scss,
            ("style", Some("less")) => Body::Less,
            ("style", Some("sass")) => Body::Sass,
            _ => Body::Plain,
        }
    }

    /// Whether the open rules lie inside a template without `lang`, where the
    /// template body's selector holds.
    /// A rule between them that hides the template from it
    /// ([`Rule::hides_template`]) keeps it out, as `meta.lang.<lang>.svelte`
    /// does for a template with `lang`.
    fn in_template(&self) -> bool {
        self.open_rules()
            .find_map(|(index, rule)| {
                if rule == Rule::TagsLang {
                    Some(self.begin_text_of(index) == "template")
                } else {
                    rule.hides_template().then_some(false)
                }
            })
            .unwrap_or(false)
    }

    /// The body that opens at `p`, and where its begin ends.
    /// It tries the bodies in the grammar's order.
    /// The tag and its `lang` pick one language, so at most one other than
    /// TypeScript's two can match.
    #[inline]
    pub(in crate::svelte) fn body_at(&self, p: usize) -> Option<(Pattern, usize)> {
        if self.prev(p) != Some(b'>') {
            return None;
        }
        let pattern = match self.body() {
            Body::Plain => {
                return self
                    .template_opens(p)
                    .map(|end| (Pattern::BodyTemplate, end));
            }
            Body::TypeScript if self.closes_later(p) => {
                return Some((Pattern::BodyTypeScriptLine, p));
            }
            Body::TypeScript => Pattern::BodyTypeScriptBlock,
            Body::JavaScript => Pattern::BodyJavaScript,
            Body::CoffeeScript => Pattern::BodyCoffeeScript,
            Body::Css => Pattern::BodyCss,
            Body::Less => Pattern::BodyLess,
            Body::PostCss => Pattern::BodyPostCss,
            Body::Sass => Pattern::BodySass,
            Body::Scss => Pattern::BodyScss,
        };
        (!self.starts(p, b"</")).then_some((pattern, p))
    }

    /// Whether a closing tag starts later on the line, past `p`.
    fn closes_later(&self, p: usize) -> bool {
        (p + 1..self.lim()).any(|q| closing_tag(self.text(q, self.lim())))
    }

    /// `(?<=>)\s`, inside a template without `lang`.
    pub(super) fn template_opens(&self, p: usize) -> Option<usize> {
        (self.prev(p) == Some(b'>') && self.space_at(p) > 0 && self.in_template())
            .then(|| p + self.space_at(p))
    }

    /// `(?<=>)(?!</)`, where the tag's body is in `body`.
    pub(super) fn body_opens(&self, p: usize, body: Body) -> Option<usize> {
        (self.prev(p) == Some(b'>') && !self.starts(p, b"</") && self.body() == body).then_some(p)
    }

    /// A single-line TypeScript body that closes on the same line.
    pub(super) fn body_ts_line(&self, p: usize) -> Option<usize> {
        (self.prev(p) == Some(b'>') && self.body() == Body::TypeScript && self.closes_later(p))
            .then_some(p)
    }

    /// The end of a single-line TypeScript body at `</script` or `</style`.
    pub(super) fn body_ts_line_end(&self, p: usize) -> Option<usize> {
        closing_tag(self.text(p, self.lim())).then_some(p)
    }

    /// The `while` check for a multi-line TypeScript body.
    pub(super) fn body_ts_block_while(&self, p: usize) -> Option<usize> {
        let blanks = self.space_end(p);
        (p == 0 && !closing_tag(self.text(blanks, self.lim()))).then_some(p)
    }

    /// `(@)(component)` inside an HTML comment.
    pub(super) fn comment_component(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"@component")?;
        self.capture(1, p, p + 1);
        self.capture(2, p + 1, end);
        Some(end)
    }

    /// Text up to `-->` inside an `@component` comment.
    pub(super) fn comment_component_body(&self, p: usize) -> Option<usize> {
        (p..self.lim())
            .find(|&q| self.starts(q, b"-->"))
            .filter(|&q| q > p)
    }

    /// `\G-?>|<!--(?!>)|<!-(?=-->)|--!>`.
    pub(super) fn comment_invalid(&self, p: usize) -> Option<usize> {
        if self.at_g(p) {
            let start = if self.at(p) == b'-' { p + 1 } else { p };
            if let Some(end) = self.lit(start, b">") {
                return Some(end);
            }
        }
        if let Some(end) = self.lit(p, b"<!--") {
            return (self.at(end) != b'>').then_some(end);
        }
        if let Some(end) = self.lit(p, b"<!-")
            && self.starts(end, b"-->")
        {
            return Some(end);
        }
        self.lit(p, b"--!>")
    }
}
