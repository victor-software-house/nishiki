//! Blade rule stacks, candidate search, pattern matching, and captures on
//! `Lexer`.

use memchr::{memchr, memchr2};

use super::super::engine::{Hit, Lexer, Part, Pattern};
use super::super::scope::S;
use super::super::state::Rule;
use super::scan::{args_text_end, comment_php, empty_tag, php_open_end};
use super::{Blade, BladeRule};

impl Pattern {
    /// The pattern of a match of `blade`: [`Pattern::Blade`] where it opens
    /// a rule, [`Pattern::BladeMatch`] where it opens none.
    /// The two join the arms of the other patterns that open a rule or not,
    /// so the HTML engine calls each step from one place.
    pub(in crate::html) fn blade(blade: Blade) -> Self {
        if Lexer::blade_opens(blade).is_some() {
            Self::Blade(blade)
        } else {
            Self::BladeMatch(blade)
        }
    }
}

impl Lexer<'_> {
    /// The scopes of a Blade rule's name on `base`, as [`Lexer::name_stack`]
    /// gives them.
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn blade_name_stack(&mut self, base: u32, rule: Rule) -> u32 {
        let Some(rule) = rule.blade() else {
            return base;
        };
        let scope = match rule {
            BladeRule::PhpWrap
            | BladeRule::PhpLineCode
            | BladeRule::Balance
            | BladeRule::Attribute => return base,
            BladeRule::Comment => S::BladeComment,
            BladeRule::CommentPhpWrap => S::BladePhpInComment,
            BladeRule::CommentPhpBlock => S::BladePhpBlockInComment,
            BladeRule::CommentPhpLine => S::BladePhpLineInComment,
            BladeRule::PhpBlock => S::PhpBlock,
            BladeRule::PhpLine => S::PhpLine,
            BladeRule::EchoTriple
            | BladeRule::Echo
            | BladeRule::EchoRaw
            | BladeRule::EchoEscaped => S::BladeEcho,
            BladeRule::Directive | BladeRule::ArgumentsComment => S::BladeDirective,
            BladeRule::DirectiveCustom => S::BladeDirectiveCustom,
            BladeRule::PhpSection => S::BladeEmbeddedBlock,
        };
        self.path(base, &[scope])
    }

    /// The scopes of a Blade rule's content on its name's stack `name`.
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn blade_content_stack(&mut self, name: u32, rule: Rule) -> u32 {
        let Some(rule) = rule.blade() else {
            return name;
        };
        if rule.holds_php() {
            return self.path(name, &[S::SourcePhp]);
        }
        if rule == BladeRule::ArgumentsComment {
            return self.path(name, &[S::BladeCommentArgs]);
        }
        name
    }

    /// The first position at or after `p` where a pattern or the end of a
    /// Blade rule whose text is not PHP can match.
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn blade_candidate(
        &self,
        rule: Rule,
        p: usize,
        cut: usize,
    ) -> Option<usize> {
        let rule = rule.blade()?;
        let rest = self.s.get(p..cut.min(self.lim)).unwrap_or(&[]);
        let find = |found: Option<usize>| {
            self.spend(found.unwrap_or(rest.len()) / 16);
            found.map(|at| at + p)
        };
        match rule {
            BladeRule::Comment => {
                if p == 0 {
                    return Some(0);
                }
                find(memchr2(b'-', b'<', rest))
            }
            BladeRule::CommentPhpWrap
            | BladeRule::PhpWrap
            | BladeRule::ArgumentsComment
            | BladeRule::Balance => (p <= self.end_pos()).then_some(p),
            BladeRule::CommentPhpLine | BladeRule::PhpLine => {
                let found = find(memchr(b'>', rest));
                match (found, self.anchor.filter(|&at| at >= p)) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                }
            }
            BladeRule::CommentPhpBlock
            | BladeRule::PhpBlock
            | BladeRule::PhpLineCode
            | BladeRule::EchoTriple
            | BladeRule::Echo
            | BladeRule::EchoRaw
            | BladeRule::EchoEscaped
            | BladeRule::Directive
            | BladeRule::DirectiveCustom
            | BladeRule::PhpSection
            | BladeRule::Attribute => None,
        }
    }

    /// The end pattern at `p` of a Blade rule whose text is not PHP.
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn blade_end_at(&self, rule: Rule, p: usize) -> Option<Hit> {
        let rule = rule.blade()?;
        let one = |len: usize| Hit::new(Pattern::End, p, p + len);
        match rule {
            BladeRule::Comment => self.starts(p, b"--}}").then(|| one(4)),
            BladeRule::CommentPhpWrap | BladeRule::PhpWrap => self.erb_wrap_end(p),
            BladeRule::CommentPhpLine | BladeRule::PhpLine => (self.at(p) == b'>').then(|| one(1)),
            BladeRule::ArgumentsComment | BladeRule::Balance => {
                (self.at(p) == b')').then(|| one(1))
            }
            BladeRule::CommentPhpBlock
            | BladeRule::PhpBlock
            | BladeRule::PhpLineCode
            | BladeRule::EchoTriple
            | BladeRule::Echo
            | BladeRule::EchoRaw
            | BladeRule::EchoEscaped
            | BladeRule::Directive
            | BladeRule::DirectiveCustom
            | BladeRule::PhpSection
            | BladeRule::Attribute => None,
        }
    }

    /// The patterns at `p` of a Blade rule whose text is not PHP, in the
    /// grammar's order.
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn blade_patterns_at(&self, rule: Rule, p: usize) -> Option<Hit> {
        let rule = rule.blade()?;
        let text = self.s.get(..self.lim).unwrap_or(self.s);
        let hit = |(blade, end): (Blade, usize)| Hit::new(Pattern::blade(blade), p, end);
        match rule {
            BladeRule::Comment => comment_php(text, p).map(hit),
            BladeRule::CommentPhpWrap | BladeRule::PhpWrap => {
                php_open_end(text, p).map(|end| hit((Blade::PhpBlock, end)))
            }
            BladeRule::CommentPhpLine | BladeRule::PhpLine => {
                if !self.g(p) {
                    return None;
                }
                if let Some(question) = empty_tag(text, p) {
                    return Some(hit((Blade::EmptyTag(question), question + 1)));
                }
                Some(hit((Blade::LineCode, p)))
            }
            BladeRule::ArgumentsComment | BladeRule::Balance => {
                if self.at(p) == b'(' {
                    return Some(hit((Blade::Paren, p + 1)));
                }
                args_text_end(text, p, self.end_pos()).map(|end| hit((Blade::ArgsText, end)))
            }
            BladeRule::CommentPhpBlock
            | BladeRule::PhpBlock
            | BladeRule::PhpLineCode
            | BladeRule::EchoTriple
            | BladeRule::Echo
            | BladeRule::EchoRaw
            | BladeRule::EchoEscaped
            | BladeRule::Directive
            | BladeRule::DirectiveCustom
            | BladeRule::PhpSection
            | BladeRule::Attribute => None,
        }
    }

    /// The rule that a pattern of Blade's opens, or `None` for a match rule.
    pub(in crate::html) fn blade_opens(blade: Blade) -> Option<Rule> {
        Some(match blade {
            Blade::Comment => Rule::BladeComment,
            Blade::EchoTriple => Rule::BladeEchoTriple,
            Blade::Echo => Rule::BladeEcho,
            Blade::EchoRaw => Rule::BladeEchoRaw,
            Blade::EchoEscaped => Rule::BladeEchoEscaped,
            Blade::Directive(_) => Rule::BladeDirective,
            Blade::ArgumentsComment {
                paren: _,
                ends_php: _,
            } => Rule::BladeArgumentsComment,
            Blade::PhpSection => Rule::BladePhpSection,
            Blade::Custom(_) => Rule::BladeDirectiveCustom,
            Blade::Attribute(_) => Rule::BladeAttribute,
            Blade::PhpWrap => Rule::BladePhpWrap,
            Blade::PhpBlock => Rule::BladePhpBlock,
            Blade::PhpLine => Rule::BladePhpLine,
            Blade::CommentPhpWrap => Rule::BladeCommentPhpWrap,
            Blade::CommentPhpBlock => Rule::BladeCommentPhpBlock,
            Blade::CommentPhpLine => Rule::BladeCommentPhpLine,
            Blade::LineCode => Rule::BladePhpLineCode,
            Blade::Paren => Rule::BladeBalance,
            Blade::Keyword
            | Blade::EndPhp
            | Blade::Function
            | Blade::EmptyTag(_)
            | Blade::ArgsText => return None,
        })
    }

    /// Emits the capture groups of a Blade begin match, on the rule's name
    /// stack `base`.
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn blade_begin_captures(
        &mut self,
        base: u32,
        blade: Blade,
        start: usize,
        end: usize,
    ) {
        match blade {
            Blade::Comment => self.capture(base, start, end, &[S::BladeCommentBegin]),
            Blade::EchoTriple | Blade::Echo | Blade::EchoRaw => {
                self.capture(base, start, end, &[S::BladeConstructBegin]);
            }
            Blade::EchoEscaped => {
                self.capture(base, start, start + 1, &[S::BladeRoundBegin, S::BladeIndex]);
                self.capture(base, start + 1, end, &[S::BladeRoundBegin]);
            }
            Blade::Directive(paren)
            | Blade::ArgumentsComment {
                paren,
                ends_php: false,
            } => {
                self.capture(base, start, paren, &[S::BladeKeyword]);
                self.capture(base, paren, end, &[S::BladeArgsBegin]);
            }
            Blade::ArgumentsComment {
                paren,
                ends_php: true,
            } => {
                self.capture(base, start, paren, &[S::PhpEnd]);
                self.capture(base, paren, end, &[S::BladeArgsBegin]);
            }
            Blade::Custom(paren) => {
                self.capture(base, start, paren, &[S::BladeFunction]);
                self.capture(base, paren, end, &[S::BladeArgsBegin]);
            }
            Blade::Attribute(equals) => {
                let word = self.intern(start, equals);
                let attribute = self.dynamic(
                    base,
                    &[
                        Part::Lit("meta.attribute.unrecognized."),
                        Part::Name(word),
                        Part::Lit(".html"),
                    ],
                );
                let name = self.path(attribute, &[S::AttributeName]);
                self.capture_stack(base, start, equals, name);
                let separator = self.path(attribute, &[S::KeyValue]);
                self.capture_stack(base, equals, equals + 1, separator);
                let quote = self.path(attribute, &[S::StringDouble]);
                self.capture_stack(base, equals + 1, end, quote);
            }
            Blade::PhpWrap | Blade::CommentPhpWrap => {
                self.capture(base, start, end, &[S::PhpLeading]);
            }
            Blade::PhpSection
            | Blade::PhpBlock
            | Blade::PhpLine
            | Blade::CommentPhpBlock
            | Blade::CommentPhpLine => self.capture(base, start, end, &[S::PhpBegin]),
            Blade::Paren
            | Blade::LineCode
            | Blade::Keyword
            | Blade::EndPhp
            | Blade::Function
            | Blade::EmptyTag(_)
            | Blade::ArgsText => {}
        }
    }

    /// Emits the scopes of a Blade match rule, on the content `base` of the
    /// rule it sits in.
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn blade_match_captures(
        &mut self,
        base: u32,
        blade: Blade,
        start: usize,
        end: usize,
    ) {
        match blade {
            Blade::Keyword => self.capture(base, start, end, &[S::BladeKeyword]),
            Blade::EndPhp => self.capture(base, start, end, &[S::PhpEnd]),
            Blade::Function => self.capture(base, start, end, &[S::BladeFunction]),
            Blade::EmptyTag(question) => {
                let tag = self.path(base, &[S::PhpEmptyTag]);
                let code = self.path(tag, &[S::SourcePhp]);
                self.capture_stack(base, start, question, code);
                let punctuation = self.path(tag, &[S::PhpEnd, S::SourcePhp]);
                self.capture_stack(base, question, end, punctuation);
            }
            Blade::ArgsText => self.tok(base, end),
            Blade::Comment
            | Blade::EchoTriple
            | Blade::Echo
            | Blade::EchoRaw
            | Blade::EchoEscaped
            | Blade::Directive(_)
            | Blade::ArgumentsComment {
                paren: _,
                ends_php: _,
            }
            | Blade::PhpSection
            | Blade::Custom(_)
            | Blade::Attribute(_)
            | Blade::PhpWrap
            | Blade::PhpBlock
            | Blade::PhpLine
            | Blade::CommentPhpWrap
            | Blade::CommentPhpBlock
            | Blade::CommentPhpLine
            | Blade::LineCode
            | Blade::Paren => {}
        }
    }

    /// Emits the capture groups of a Blade rule's end match, on its name stack
    /// `base`.
    #[cold]
    #[inline(never)]
    pub(in crate::html) fn blade_end_captures(
        &mut self,
        base: u32,
        rule: Rule,
        start: usize,
        end: usize,
    ) {
        let Some(rule) = rule.blade() else {
            return;
        };
        match rule {
            BladeRule::Comment => self.capture(base, start, end, &[S::BladeCommentEnd]),
            BladeRule::CommentPhpWrap | BladeRule::PhpWrap if end > start => {
                self.capture(base, start, end, &[S::PhpTrailing]);
            }
            BladeRule::CommentPhpBlock | BladeRule::PhpBlock => {
                self.capture(base, start, start + 1, &[S::PhpEnd, S::SourcePhp]);
                self.capture(base, start + 1, end, &[S::PhpEnd]);
            }
            BladeRule::PhpLineCode => self.capture(base, start, end, &[S::PhpEnd, S::SourcePhp]),
            BladeRule::CommentPhpLine | BladeRule::PhpLine => {
                self.capture(base, start, end, &[S::PhpEnd]);
            }
            BladeRule::EchoTriple | BladeRule::Echo | BladeRule::EchoRaw => {
                self.capture(base, start, end, &[S::BladeConstructEnd]);
            }
            BladeRule::EchoEscaped => self.capture(base, start, end, &[S::BladeRoundEnd]),
            BladeRule::Directive | BladeRule::DirectiveCustom | BladeRule::ArgumentsComment => {
                self.capture(base, start, end, &[S::BladeArgsEnd]);
            }
            BladeRule::Attribute => {
                self.capture(base, start, end, &[S::StringDouble, S::StringEnd]);
            }
            BladeRule::CommentPhpWrap
            | BladeRule::PhpWrap
            | BladeRule::Balance
            | BladeRule::PhpSection => {}
        }
    }
}
