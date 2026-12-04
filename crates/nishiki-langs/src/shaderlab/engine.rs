//! ShaderLab on the shared rule engine ([`rules`]): the grammar's
//! types, what its matchers remember about a line, and where HLSL hands the
//! line back.

use std::cell::Cell;

use super::grammar::{Nested, Pattern, Rule};
use super::scope::S;
use crate::arena::Arena;
use crate::classes::{word_before, word_width};
pub(super) use crate::rules::embedded;
use crate::rules::{self, Act, Captures, CarriedState, FnHalt, Grammar, ScopeName, table_scan};
use crate::scope::{Scope, Scopes};

/// The ShaderLab lexer for one line.
pub(crate) type Lexer<'a> = rules::Lexer<'a, ShaderLab>;
/// What a highlighter keeps from line to line.
pub(crate) type Scratch = rules::Scratch<ShaderLab>;

/// The word at a place, as the word patterns test it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Word {
    /// Where the word starts.
    pub(super) start: usize,
    /// Where it ends, or `None` when `\b` does not hold before it.
    pub(super) end: Option<usize>,
    /// The [`super::words::bit`]s of the word patterns that list it.
    pub(super) bits: u64,
}

impl Default for Word {
    fn default() -> Self {
        Self {
            start: usize::MAX,
            end: None,
            bits: 0,
        }
    }
}

/// What the ShaderLab matchers remember about a line.
/// Up to 25 word patterns test the same word, so the last word looked up is
/// kept.
#[derive(Debug, Default)]
pub(crate) struct Extra {
    /// The last word looked up.
    pub(super) word: Cell<Word>,
}

/// The `shaderlab` grammar that Shiki bundles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShaderLab;

impl Grammar for ShaderLab {
    type Scope = S;

    const NO_SCOPES: Scopes<S> = S::NO_SCOPES;

    type Rule = Rule;

    type Pattern = Pattern;

    type Nested = Nested;

    type Extra = Extra;

    type Kept = ();

    const NAME: &'static str = "ShaderLab";

    const ROOT: Rule = Rule::Root;

    const GROUPS: usize = 2;

    const SOURCE: Scope = S::Source.scope();

    fn scope(scope: S) -> ScopeName {
        ScopeName::Fixed(scope.scope())
    }

    fn rule_code(rule: Rule) -> u16 {
        rule.code()
    }

    fn rule_from_code(code: u16) -> Rule {
        Rule::from_code(code)
    }

    fn rule_name(rule: Rule) -> Scopes<S> {
        rule.definition().name
    }

    fn rule_content(rule: Rule) -> Scopes<S> {
        rule.definition().content
    }

    /// A Unity word that matches inside a block gives the line back to the
    /// block mid-line, which hands it to HLSL again.
    const EMBEDS: bool = true;

    fn rule_carried_state(rule: Rule) -> CarriedState {
        rule.carried_state()
    }

    fn pattern_act(pattern: Pattern) -> Act<Self> {
        pattern.definition().act
    }

    fn pattern_captures(pattern: Pattern) -> Captures<Self> {
        let definition = pattern.definition();
        (definition.captures, definition.nested)
    }

    fn pattern_definition(pattern: Pattern) -> (Act<Self>, Captures<Self>) {
        let definition = pattern.definition();
        (definition.act, (definition.captures, definition.nested))
    }

    fn scan(lexer: &mut Lexer<'_>) -> Option<(usize, Pattern, usize)> {
        table_scan(lexer)
    }

    #[inline]
    fn matcher(lexer: &mut Lexer<'_>, pattern: Pattern, p: usize) -> Option<usize> {
        lexer.matcher(pattern, p)
    }

    fn tokenize_nested(_: &mut Lexer<'_>, nested: Nested, _: usize, _: usize, _: u32) {
        match nested {}
    }

    const SKIPS_PLACES: bool = true;

    #[inline]
    fn next_place(lexer: &Lexer<'_>, p: usize) -> usize {
        lexer.after_missed_word(p)
    }
}

/// A block hands HLSL's line back at its end, `ENDCG` or `ENDHLSL`, and
/// where one of Unity's patterns starts and none of HLSL's matches.
impl rules::Embeds for ShaderLab {
    type End = FnHalt;

    /// Every embedding rule picks its halt by the rule
    /// ([`rules::Embeds::embed_halts_for`]); this one never holds.
    fn embed_halts(_: &rules::Embedding, _: &Arena) -> (FnHalt, Option<FnHalt>) {
        (never, None)
    }

    fn embed_halts_for(rule: Rule, _: &rules::Embedding, _: &Arena) -> (FnHalt, Option<FnHalt>) {
        let end: FnHalt = match rule {
            Rule::CgBlock => ends_cg,
            Rule::HlslBlock => ends_hlsl,
            Rule::Root | Rule::LineComment | Rule::Attribute | Rule::String => never,
        };
        (end, None)
    }

    /// Both blocks list Unity's patterns after HLSL.
    fn embeds_after_own(rule: Rule) -> bool {
        rule.embeds_after_own()
    }
}

/// `\b(ENDCG)\b` at `p` of `s`.
fn ends_cg(s: &[u8], p: usize) -> bool {
    keyword_at(s, p, b"ENDCG")
}

/// `\b(ENDHLSL)\b` at `p` of `s`.
fn ends_hlsl(s: &[u8], p: usize) -> bool {
    keyword_at(s, p, b"ENDHLSL")
}

/// Whether the word `word`, made of ASCII `\w`, stands at `p` of `s` with
/// `\b` before and after it.
fn keyword_at(s: &[u8], p: usize, word: &[u8]) -> bool {
    s.get(p..).is_some_and(|rest| rest.starts_with(word))
        && !word_before(s, p)
        && word_width(s, p + word.len()) == 0
}

/// A halt that never holds, for the rules that embed nothing.
fn never(_: &[u8], _: usize) -> bool {
    false
}
