//! The rule-engine tables of one language, as a code generator builds them.
//!
//! [`RuleTables`] contains what a language needs beyond its grammar.
//! [`super::flatten::flatten`] reads the grammar with it and returns
//! [`Tables`]: every pattern once, and every rule with the patterns it tries.

/// What a language needs beyond its grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleTables {
    /// The language's module, such as `go` for `src/go/`.
    pub language: &'static str,
    /// The grammar's file name without `.json`, such as `common-lisp`.
    pub grammar: &'static str,
    /// Each misspelling in the grammar's repository keys, with the spelling
    /// the pattern ids take instead.
    pub key_spellings: &'static [(&'static str, &'static str)],
    /// What a capture's own pattern list becomes.
    pub capture_lists: CaptureLists,
    /// A name for each inline pattern whose derived id the language replaces,
    /// such as `("RootAt0", "Shebang")`.
    /// The patterns inside it take their ids from the name.
    pub pattern_names: &'static [(&'static str, &'static str)],
    /// What a pattern named after a group, such as `$1`, becomes.
    pub split: Split,
    /// The id each pattern of a split takes.
    pub split_ids: SplitIds,
    /// What a match becomes when only a capture's name contains a group's text.
    pub capture_names: CaptureNames,
    /// The id of a list entry's one inline pattern.
    pub lone_pattern: LonePattern,
    /// How the walk finds that it reaches a pattern again.
    pub identity: Identity,
    /// Where a list that reaches itself again adds nothing.
    pub reentry: Reentry,
    /// What each include of another grammar adds, by the include, such as
    /// Lua's `source.c`.
    /// Any other include of another grammar is an error.
    /// An include of a repository key the grammar lacks, such as Assembly's
    /// `#string_escaped_char`, can take an entry too.
    pub externals: &'static [(&'static str, External)],
    /// The matches another grammar injects into this one, when the language
    /// takes them.
    pub injected: Option<Injection>,
    /// The rules whose patterns are a list in another grammar.
    pub added_rules: &'static [AddedRule],
    /// The matches at the start of `Root` that merge into one, when the
    /// language merges them.
    pub merged_words: Option<MergedWords>,
    /// A grammar's own injection copied onto one rule and every rule reachable
    /// from it, as in Batchfile's `for` block.
    pub local_injection: Option<LocalInjection>,
    /// How heredoc begins that carry an optional `~` split, as in Perl.
    pub heredoc_forms: HeredocForms,
    /// Other grammars included by scope name whose pattern and rule ids carry
    /// a prefix, as in SCSS (`source.css`) and C++
    /// (`source.cpp.embedded.macro`).
    pub included_grammars: &'static [IncludedGrammar],
    /// How an empty rule object (`{}`) or a rule whose patterns are all lost
    /// is handled.
    pub empty_rules: EmptyRules,
    /// Explicit id prefixes for nested entry repositories, keyed by the owning
    /// entry's derived id (such as `("CLang", "C")` in Objective-C).
    pub repo_prefixes: &'static [(&'static str, &'static str)],
    /// When `true` and a rule includes `$base`, append the synthetic `Base`
    /// match pattern after the walk, as in Objective-C.
    pub base_slots: bool,
}

/// Another grammar included by scope name whose patterns and rules carry a
/// prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IncludedGrammar {
    /// The included grammar's `scopeName`, such as `source.css` or
    /// `source.cpp.embedded.macro`.
    pub scope: &'static str,
    /// The grammar's file name without `.json`, such as `css` or `cpp-macro`.
    pub grammar: &'static str,
    /// Prefix added to every pattern and rule id from this grammar, such as
    /// `Css` or `Macro`.
    pub prefix: &'static str,
    /// Optional capture-list mode used while walking this grammar.
    pub capture_lists: Option<CaptureLists>,
    /// Optional capture-name split mode used while walking this grammar.
    pub capture_names: Option<CaptureNames>,
}

/// How an empty rule object (`{}` with no expression, include or patterns) and
/// rules whose patterns all resolve to nothing are handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptyRules {
    /// Report [`super::error::GenerateError::NoAct`].
    Error,
    /// Expand `{}` to zero patterns, as in C++'s grammar.
    Ignored,
    /// Expand `{}` to zero patterns and drop any begin or list whose non-empty
    /// patterns all resolve to missing or dropped rules before walking its
    /// captures, as in `oracle/rule-generator.ts`.
    DropsLost,
}

/// A grammar's own injection copied onto one rule and every rule reachable from
/// it, with unreachable rules and unused patterns pruned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalInjection {
    /// The injection's selector in the grammar's `injections`, such as
    /// `L:meta.block.repeat.batchfile`.
    pub selector: &'static str,
    /// The scope name of the rule where the injection starts, such as
    /// `meta.block.repeat.batchfile`.
    pub target_scope: &'static str,
    /// The suffix appended to each copied begin, rule and end id, such as
    /// `InFor`.
    pub suffix: &'static str,
}

/// How heredoc begins expand into multiple begin/end variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeredocForms {
    /// Leave every begin as the grammar writes it.
    Plain,
    /// Split each `(<<(~)?)` begin whose end is `^((?!\5)\s+)?((\6))$` into
    /// an `<id>Indented` form (requiring `~`) and a plain `<id>` form (without
    /// `~`), substituting `\5` and any static uppercase label for `\6`.
    IndentedTilde,
    /// Split each inline embedding begin whose end repeats a begin capture
    /// group `\1`..`\9` into one variant per word expanded from that group,
    /// substituting the label into `begin` and `end`, as in PHP.
    LabelledEmbed,
}

/// The entries at the start of `Root` whose matches merge into one, such as
/// Assembly's registers and mnemonics.
///
/// Each such match is `(?i)\b(…)\b` over plain words, made of ASCII `\w`:
///
/// - it matches where the whole run of `\w` from a `\b` is one of its words;
/// - at a run's start, the first of them that contains the run wins.
///
/// So one match of all their words, in their order, matches the same text,
/// and the language's code names that text by the first match that lists
/// the word.
///
/// The merged match follows every other pattern.
/// `Root` tries it first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MergedWords {
    /// The merged match's id, such as `Word`.
    pub id: &'static str,
    /// How many of `Root`'s first entries merge.
    pub entries: usize,
}

/// A rule whose patterns are a list in another grammar, such as CSS's rule
/// for the string of Vue's `style` attribute.
///
/// The rule follows `Root`, and has no begin and no end.
/// An include of the language's own scope with a key, such as
/// `source.css#escapes`, adds the language's own entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddedRule {
    /// The rule's id, such as `VueStyleAttribute`.
    pub id: &'static str,
    /// The grammar's file name without `.json`, such as `vue`.
    pub grammar: &'static str,
    /// The repository key where the path starts, such as
    /// `vue-directives-style-attr`.
    pub key: &'static str,
    /// The position to follow in each rule's patterns, from the entry to the
    /// rule whose list it is.
    /// `&[0]` takes the entry's first pattern.
    pub path: &'static [usize],
}

/// The matches another grammar injects into a language under one selector,
/// such as Svelte's `$` prefixes in CoffeeScript.
///
/// They follow every other pattern, and no rule lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Injection {
    /// The grammar's file name without `.json`, such as `svelte`.
    pub grammar: &'static str,
    /// The selector of the injection in that grammar's `injections`.
    pub selector: &'static str,
    /// The id of each injected match, in the grammar's order.
    pub ids: &'static [&'static str],
}

/// How the walk finds that it reaches a pattern again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Identity {
    /// By its id.
    Id,
    /// By its contents, before its id.
    /// A pattern reached again with the same contents keeps its first id,
    /// whatever id the new place would give it.
    /// A rule the walk dropped stays dropped.
    Content,
    /// Same as [`Identity::Content`], plus deduplicating closing `end`
    /// patterns that share the same expression and captures (as in Mermaid and
    /// PHP/Blade/Hack).
    ContentWithEnds,
}

/// What an include of another grammar adds to its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum External {
    /// Nothing.
    /// Shiki does not load the grammar, or the language embeds it by hand.
    AddsNothing,
    /// A begin that the script makes up in the include's place.
    /// It takes the include's inline id, and its rule has no patterns.
    Begin {
        /// The begin's expression.
        begin: &'static str,
        /// The end's expression.
        end: &'static str,
    },
    /// A match from the repository of another grammar, such as HAML's
    /// `source.ruby#escaped_char`.
    /// Its id is the grammar's name and the key in Pascal case, such as
    /// `RubyEscapedChar`.
    /// The caller passes that grammar to [`super::flatten::flatten`].
    Pattern {
        /// The grammar's file name without `.json`, such as `ruby`.
        grammar: &'static str,
        /// The repository key, such as `escaped_char`.
        key: &'static str,
    },
    /// Nothing in the list.
    /// The rule whose own list contains the include embeds the grammar.
    ///
    /// When the rule's end repeats one group of its begin, the rule lists
    /// one begin, `<rule>Body`, and nothing else.
    /// That begin is `\G`, its end is `(?=<the rule's end>)`, and its rule
    /// has no patterns.
    Embeds,
    /// Nothing, from a grammar Shiki does not load, or from a repository
    /// key the grammar lacks.
    /// A rule whose own list contains the include is dropped when it lists no
    /// pattern and embeds no grammar, as vscode-textmate drops it.
    Missing,
    /// Nothing, from a grammar Shiki does not load.
    /// A list entry whose own patterns are this include alone is left out of
    /// its list, and takes no place there.
    DropsItsEntry,
    /// Nothing in a list.
    /// A capture list of this include alone becomes the rule `id`, with no
    /// patterns.
    /// The language's code lexes such a capture with the other grammar.
    CaptureRule {
        /// The rule's id, such as `Javascript`.
        id: &'static str,
    },
}

/// Where a list reached again while it is being expanded adds nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reentry {
    /// Within one rule's list.
    /// A rule a begin opens lists its patterns afresh, so a list being
    /// expanded around it still counts in full inside it.
    WithinRule,
    /// Anywhere in the walk, rules included.
    /// A rule cut short that way gets its full list from a second pass,
    /// once every pattern has its id.
    WithinWalk,
}

/// How a match or begin whose scope name contains a group's text, such as
/// `$1`, becomes one pattern for each alternative of that group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Split {
    /// Do not split `$n` scope names; keep the pattern whole.
    None,
    /// The alternative stays in its group: `\b(extends|super)\b` gives
    /// `\b(extends)\b`.
    KeepsGroup,
    /// The alternative takes the group's place: `\b(extends|super)\b` gives
    /// `\bextends\b`.
    DropsGroup,
    /// Expand words in a begin rule's `$n` name into one copy per word,
    /// keeping the original `begin` expression intact and sharing one `<id>End`
    /// pattern across all copies (as in Haskell).
    SharedEnd,
}

/// The id each pattern of a split takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitIds {
    /// Its position.
    ///
    /// - In a list, each pattern takes the next place, such as `RootAt3` and
    ///   `RootAt4`.
    /// - A repository entry's patterns take the entry's id, `At` and their
    ///   position, such as `FontFeaturesAt2`.
    Positions,
    /// The split pattern's id, then the letters that start its alternative,
    /// the first in upper case.
    ///
    /// - In a list, `class` at place 13 of `Keywords` gives
    ///   `KeywordsAt13Class`, and the split takes one place.
    /// - A repository entry `declarations-type-enum` gives
    ///   `DeclarationsTypeEnumEnum`.
    Words,
}

/// What a match becomes when only a capture's name contains a group's text,
/// as `keyword.other.unit.${2:/downcase}.css` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureNames {
    /// It stays one pattern.
    Kept,
    /// The names of `captures` and `beginCaptures` split the group as the
    /// pattern's own name does.
    /// vscode-textmate fills a capture's `$1` from the same match, so each
    /// pattern gets a fixed name.
    SplitsGroup,
    /// The innermost optional group `(?:…)?` around the named group splits.
    /// Each alternative gives one pattern, and a last one leaves the group
    /// out.
    /// The language's code names the group's text.
    SplitsOptionalGroup,
    /// Expand nested `(?:…)?` word alternations in the referenced group,
    /// unwrap optional `(?:\b(...)\b\s[+*])?` with a `(?!)` fallback, and
    /// share one end/while and rule across split begin variants, as in C#.
    SplitsExpandedWords,
}

/// The id of the one pattern of a list entry that has no expression of its
/// own and contains one inline pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LonePattern {
    /// It takes its place in the entry's list, such as `StringAt0`.
    OwnId,
    /// It takes the entry's id, such as `String`.
    ListId,
}

/// What a capture's own pattern list becomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureLists {
    /// Each distinct list becomes a rule, `Nested0`, `Nested1` and so on, in
    /// the order the walk finds them.
    /// Its patterns join the tables.
    Rules,
    /// As [`CaptureLists::Rules`], except that a list of one include of a
    /// repository key takes the key in Pascal case, such as `FunctionNames`.
    NamedRules,
    /// Capture lists expand after their owning pattern is recorded, under
    /// `<owner>Capture<group>`, and equal flattened lists share a rule, as in
    /// C++.
    OwnerNamed,
    /// Each distinct list becomes `Nested<Entry1>And<Entry2>` from its
    /// included keys (`Pattern` or `Begin` for inline entries), with a numeric
    /// suffix on collision, as in C#.
    IncludeNamed,
    /// The language's hand-written code lexes a capture's text.
    /// The lists add no rule and no pattern.
    ByHand,
}

/// Every pattern and rule of one language.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tables {
    /// Each pattern once, in the order the walk first reaches it.
    pub patterns: Vec<Pattern>,
    /// Each rule once, `Root` last.
    pub rules: Vec<Rule>,
}

/// A capture group whose nested patterns are lexed by hand under
/// [`CaptureLists::ByHand`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandCapture {
    /// Capture group index (`0..=255`).
    pub group: u8,
    /// `include` string of the capture's first nested pattern, if any.
    pub first_include: Option<String>,
    /// `match` regex of the capture's first nested pattern, if any.
    pub first_match: Option<String>,
    /// Scope names declared directly on the capture's nested child patterns.
    pub child_scopes: Vec<String>,
}

/// One regular expression of the grammar, and what a match of it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    /// The pattern's name, such as `RootAt3` or `StringEnd`.
    pub id: String,
    /// The expression, as the grammar spells it.
    pub regex: String,
    /// What a match does.
    pub act: Act,
    /// The match's own scope names (non-empty only for [`Act::Match`]).
    pub name: Vec<String>,
    /// Capture group scopes, sorted ascending by group index.
    pub captures: Vec<(u8, Vec<String>)>,
    /// Capture groups tokenized by nested rules, as `(group, rule_index)`
    /// sorted ascending by group index.
    pub nested: Vec<(u8, usize)>,
    /// Capture groups tokenized by hand under [`CaptureLists::ByHand`], sorted
    /// ascending by group index.
    pub hand_nested: Vec<HandCapture>,
    /// Unprefixed pattern identifier when this pattern came from an
    /// [`IncludedGrammar`], or `None` for patterns of the primary grammar.
    pub from_included: Option<String>,
    /// Word substituted when split under [`CaptureNames::SplitsExpandedWords`].
    pub split_word: Option<String>,
    /// Original pre-split regex under [`CaptureNames::SplitsExpandedWords`].
    pub split_source: Option<String>,
    /// Target rule id when a split begin pattern opens a shared rule whose id
    /// differs from [`Pattern::id`].
    pub begin_rule: Option<String>,
}

/// What a match of a pattern does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// It adds its scopes, and the rule stays.
    Match,
    /// It opens the rule whose id is the pattern's id.
    Begin,
    /// It closes the rule that lists it as its end.
    End,
    /// It keeps open, on each later line, the rule that lists it as its
    /// end.
    /// The rule closes on the first line it does not match.
    While,
}

impl Act {
    /// The act's name in a grammar's `match`, `begin`, `end` or `while` key.
    #[must_use]
    pub const fn role(self) -> &'static str {
        match self {
            Self::Match => "match",
            Self::Begin => "begin",
            Self::End => "end",
            Self::While => "while",
        }
    }
}

/// One rule: the patterns it tries, and how it ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    /// The rule's name: its begin pattern's id, `Root`, or `Nested` and a
    /// number.
    pub id: String,
    /// The rule's own scope names (`name`).
    pub name: Vec<String>,
    /// The rule's inner scope names (`contentName`).
    pub content: Vec<String>,
    /// The index of its end or while pattern in [`Tables::patterns`], for a
    /// rule that a begin opens.
    /// That pattern's act is [`Act::End`] or [`Act::While`].
    pub end: Option<usize>,
    /// Whether the grammar sets `applyEndPatternLast` on this rule.
    pub apply_end_last: bool,
    /// Direct external grammar scope included by this rule, when present.
    pub embed: Option<String>,
    /// Transitive external grammar scope reached while walking this rule's
    /// includes (used by `rule_gen` grammars for nested embeds and deferred
    /// capture-list embeds without altering direct-embed rules).
    pub transitive_embed: Option<String>,
    /// Whether this rule lists patterns of its own after its first embedded
    /// external grammar include.
    pub embeds_after_own: bool,
    /// Other `include` targets appearing alongside [`Rule::embed`] in the
    /// rule's own `patterns` list.
    pub sibling_includes: Vec<String>,
    /// The indices of the patterns it tries, in [`Tables::patterns`], in the
    /// grammar's order with its includes flattened.
    pub patterns: Vec<usize>,
    /// For [`RuleTables::base_slots`] grammars, the pattern list with each
    /// top-level `$base` include replaced by the `Base` slot pattern index.
    pub base_patterns: Option<Vec<usize>>,
}
