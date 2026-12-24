//! What the tests of the generated matchers share.
//!
//! - [`Expression`]: each pattern's expression, as `codegen/` writes it into
//!   the language's `EXPRESSIONS` table.
//! - [`group_readers`]: the groups the lexer reads after a pattern matches.
//! - [`differential`]: the test that compares each generated matcher with the
//!   regex engine.

#[cfg(feature = "_textmate")]
use std::fmt;

#[cfg(feature = "_textmate")]
use indoc::indoc;
#[cfg(feature = "_textmate")]
use nishiki_core::Limits;
#[cfg(feature = "_textmate")]
use nishiki_textmate::__internal::regex::{Context, Programs, Regex, Scratch, fill_begin_backref};

#[cfg(feature = "_textmate")]
use crate::arena::Arena;
#[cfg(feature = "_textmate")]
use crate::rules::TextFrame;
use crate::rules::{Act, CarriedState, Grammar, ScopeName};

/// How an end pattern's back-reference reads the text a begin pattern captured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(any(feature = "_textmate", feature = "lang-lua")),
    expect(
        dead_code,
        reason = "only the differential and lua backref tests read it"
    )
)]
pub(crate) enum BeginBackref {
    /// Group `usize` of this rule's own begin match (`Lexer::begin_text`).
    Own(usize),
    /// Group `usize` of the enclosing rule's begin match
    /// (`Lexer::parent_begin_text`).
    Parent(usize),
}

/// One pattern's expression and the groups its generated matcher records.
#[derive(Debug)]
pub(crate) struct Expression<P: 'static> {
    /// The pattern.
    pub(crate) pattern: P,
    /// The expression, cut into pieces that fit the line width.
    #[cfg_attr(
        not(feature = "_textmate"),
        expect(
            dead_code,
            reason = "only the differential test reads it, with the regex engine"
        )
    )]
    pub(crate) pieces: &'static [&'static str],
    /// The groups past the whole match that the matcher records, sorted.
    pub(crate) records: &'static [usize],
    /// The begin-rule capture group this end pattern repeats, when it does.
    #[cfg_attr(
        not(any(feature = "_textmate", feature = "lang-lua")),
        expect(
            dead_code,
            reason = "only the differential and lua backref tests read it"
        )
    )]
    pub(crate) backref: Option<BeginBackref>,
}

#[cfg(feature = "_textmate")]
impl<P> Expression<P> {
    /// The expression, as the grammar writes it.
    pub(crate) fn regex(&self) -> String {
        self.pieces.concat()
    }
}

/// Where the lexer reads a group of a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum GroupReader {
    /// `emit_captures` names the group with the capture table's scopes.
    Table,
    /// `emit_captures` lexes the group's text with patterns of its own.
    Tokenized,
    /// `dynamic_path` puts the group's text in a scope: in the table, in the
    /// act's names, or in the names of the rule a begin opens.
    ScopeText,
    /// `begin_rule` keeps the group's text as the begin text of the rule it
    /// opens.
    /// The rule's end or while pattern matches that text.
    /// So does the end of a language the rule embeds, as its parent's begin
    /// text.
    /// Each reads the kept text, never the group again.
    BeginText,
}

/// Each group past the whole match that the lexer reads after `pattern`
/// matches, with where it reads it, sorted.
///
/// The lexer reads a group of a match in these places, and nowhere else.
/// A generated matcher must record each of these groups.
pub(crate) fn group_readers<G: Grammar>(pattern: G::Pattern) -> Vec<(usize, GroupReader)> {
    let (act, (table, tokenized)) = G::pattern_definition(pattern);
    let mut readers = table
        .iter()
        .map(|&(group, _)| (group, GroupReader::Table))
        .chain(
            tokenized
                .iter()
                .map(|&(group, _)| (group, GroupReader::Tokenized)),
        )
        .collect::<Vec<_>>();
    let mut lists = table.iter().map(|&(_, scopes)| scopes).collect::<Vec<_>>();
    match act {
        Act::Match(scopes) => lists.push(scopes),
        Act::Begin(rule) => {
            lists.extend([
                G::rule_name(rule),
                G::rule_name_after(rule),
                G::rule_content(rule),
            ]);
            if let CarriedState::Backref(group) = G::rule_carried_state(rule) {
                readers.push((group, GroupReader::BeginText));
            }
        }
        Act::End => {}
    }
    for scopes in lists {
        for &scope in &scopes.list {
            if let ScopeName::Capture {
                group,
                prefix: _,
                suffix: _,
            } = G::scope(scope)
            {
                readers.push((group, GroupReader::ScopeText));
            }
        }
    }
    let mut readers = readers
        .into_iter()
        .filter(|&(group, _)| group != 0)
        .map(|(group, reader)| (usize::from(group), reader))
        .collect::<Vec<_>>();
    readers.sort_unstable();
    readers.dedup();
    readers
}

/// The groups past the whole match that the lexer reads after `pattern`
/// matches ([`group_readers`]), sorted.
pub(crate) fn read_groups<G: Grammar>(pattern: G::Pattern) -> Vec<usize> {
    let mut groups = group_readers::<G>(pattern)
        .into_iter()
        .map(|(group, _)| group)
        .collect::<Vec<_>>();
    groups.dedup();
    groups
}

/// Extracts only the source lines (`L ` / `L` records) from one oracle fixture,
/// skipping Shiki token (`T `) records.
/// Every line before the last is paired with a trailing line feed.
#[cfg(feature = "_textmate")]
fn push_fixture_lines(text: &str, out: &mut Vec<(String, bool)>) {
    let source_lines: Vec<&str> = text
        .lines()
        .filter_map(|record| {
            record
                .strip_prefix("L ")
                .or_else(|| (record == "L").then_some(""))
        })
        .collect();
    if let Some((last, init)) = source_lines.split_last() {
        out.extend(init.iter().map(|line| ((*line).to_owned(), true)));
        out.push(((*last).to_owned(), false));
    }
}

/// The lines of the language's oracle fixtures, each with whether a line feed
/// follows it, then fuzzed lines:
///
/// - lines whose characters are drawn from the fixtures' characters;
/// - fixture lines with ranges deleted, repeated or reversed.
#[cfg(feature = "_textmate")]
fn lines(language: &str) -> Vec<(String, bool)> {
    use std::fs;

    let root = crate::workspace_root();
    let mut files = fs::read_dir(root.join("tests/oracle").join(language))
        .expect("the language's oracle fixtures")
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "txt"))
        .collect::<Vec<_>>();
    files.sort();
    let mut lines = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).expect("a fixture");
        push_fixture_lines(&text, &mut lines);
    }
    let fixture_lines = lines.len();
    assert!(fixture_lines > 0, "{language} has no oracle fixture lines");
    let mut alphabet = lines
        .iter()
        .flat_map(|(line, _)| line.chars())
        .collect::<Vec<_>>();
    alphabet.sort_unstable();
    alphabet.dedup();
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut random = move |bound: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % u64::try_from(bound.max(1)).unwrap_or(1)).unwrap_or(0)
    };
    for round in 0..2_000 {
        let line = if round % 2 == 0 {
            (0..random(80))
                .map(|_| alphabet[random(alphabet.len())])
                .collect::<String>()
        } else {
            let mut chars = lines[random(fixture_lines)].0.chars().collect::<Vec<_>>();
            for _ in 0..=random(3) {
                let len = chars.len();
                let (a, b) = (random(len + 1), random(len + 1));
                let (start, end) = (a.min(b), a.max(b));
                match random(3) {
                    0 => {
                        chars.drain(start..end);
                    }
                    1 => {
                        let copy = chars[start..end].to_vec();
                        chars.splice(end..end, copy);
                    }
                    _ => chars[start..end].reverse(),
                }
            }
            chars.into_iter().collect()
        };
        lines.push((line, random(4) != 0));
    }
    lines
}

/// One expression compiled by the regex engine for both kinds of line.
#[cfg(feature = "_textmate")]
struct Engine {
    lean: Regex,
    full: Regex,
}

#[cfg(feature = "_textmate")]
impl Engine {
    /// `regex` of the pattern `pattern`, compiled for both kinds of line.
    fn new(pattern: &dyn fmt::Debug, regex: &str) -> Self {
        let compile = |programs| {
            Regex::for_grammar(regex, programs).unwrap_or_else(|error| {
                panic!("the regex engine refuses {pattern:?}, {regex:?}: {error:?}")
            })
        };
        Self {
            lean: compile(Programs::Lean),
            full: compile(Programs::Full),
        }
    }
}

/// What a matcher answers at one position: the end, and its groups.
#[cfg(feature = "_textmate")]
type Answer = Option<(usize, Vec<Option<(usize, usize)>>)>;

/// Sample begin texts substituted for end patterns with begin back-references:
/// empty, one to three `=` signs (matching Lua's long brackets), and a literal
/// containing regex metacharacters (`a.b`) to exercise escaping.
#[cfg(feature = "_textmate")]
const BEGIN_TEXTS: [&str; 5] = ["", "=", "==", "===", "a.b"];

/// One compiled pattern variant in the differential test.
#[cfg(feature = "_textmate")]
struct Tried<P> {
    pattern: P,
    engine: Engine,
    holds_g: bool,
    holds_a: bool,
    begin_text: Option<(&'static str, TextFrame)>,
    reads: Vec<usize>,
}

/// Compiles each expression (and each [`BEGIN_TEXTS`] variant for a
/// back-referenced end) for [`differential`].
#[cfg(feature = "_textmate")]
fn build_tried<G: Grammar>(expressions: &[Expression<G::Pattern>]) -> Vec<Tried<G::Pattern>> {
    let mut tried = Vec::new();
    for expression in expressions {
        let regex = expression.regex();
        let holds_g = regex.contains("\\G");
        let holds_a = regex.contains("\\A");
        let reads = read_groups::<G>(expression.pattern);
        match expression.backref {
            None => tried.push(Tried {
                pattern: expression.pattern,
                engine: Engine::new(&expression.pattern, &regex),
                holds_g,
                holds_a,
                begin_text: None,
                reads,
            }),
            Some(backref) => {
                let (group, frame) = match backref {
                    BeginBackref::Own(group) => (group, TextFrame::Innermost),
                    BeginBackref::Parent(group) => (group, TextFrame::Parent),
                };
                for text in BEGIN_TEXTS {
                    let expanded = fill_begin_backref(&regex, group, text);
                    tried.push(Tried {
                        pattern: expression.pattern,
                        engine: Engine::new(&expression.pattern, &expanded),
                        holds_g,
                        holds_a,
                        begin_text: Some((text, frame)),
                        reads: reads.clone(),
                    });
                }
            }
        }
    }
    tried
}

/// Compares every entry in `tried` on one `(text, nl)` line, returning how many
/// positions were checked.
#[cfg(feature = "_textmate")]
fn compare_line<G: Grammar>(
    language: &str,
    tried: &[Tried<G::Pattern>],
    arena: &mut Arena,
    scratch: &mut Scratch,
    unlimited: &Limits,
    line: &(String, bool),
) -> u64 {
    use super::probe::{After, Anchor, Case, lexer_under};

    let (text, nl) = line;
    let mut bytes = text.as_bytes().to_vec();
    if *nl {
        bytes.push(b'\n');
    }
    let programs = Programs::of(&bytes);
    let mut compared = 0_u64;
    for anchor in [Anchor::Free, Anchor::G] {
        let g = matches!(anchor, Anchor::G);
        let case = Case {
            text,
            p: 0,
            anchor,
            after: if *nl { After::LineFeed } else { After::Nothing },
        };
        lexer_under::<G, _>(arena, &case, unlimited, |lexer| {
            for p in (0..=text.len()).filter(|&p| text.is_char_boundary(p)) {
                for entry in tried {
                    if g && !entry.holds_g {
                        continue;
                    }
                    if let Some((begin_text, frame)) = entry.begin_text {
                        lexer.probe_begin_text(begin_text, frame);
                    }
                    let text_starts: &[bool] =
                        if entry.holds_a { &[false, true] } else { &[false] };
                    for &text_start in text_starts {
                        lexer.first_line = text_start;
                        let keep = |found: Answer| -> Answer {
                            found.map(|(end, groups)| {
                                let kept = entry
                                    .reads
                                    .iter()
                                    .map(|&group| groups.get(group).copied().flatten())
                                    .collect();
                                (end, kept)
                            })
                        };
                        let mine = keep(
                            lexer.probe_matcher(p, |lexer, p| G::matcher(lexer, entry.pattern, p)),
                        );
                        let regex = match programs {
                            Programs::Lean => &entry.engine.lean,
                            Programs::Full => &entry.engine.full,
                        };
                        let context = Context {
                            search: g.then_some(p),
                            text_start,
                        };
                        let mut steps = u64::MAX;
                        let matched = regex.match_at(scratch, &bytes, p, context, &mut steps);
                        let theirs = keep(matched.then(|| {
                            let end = scratch.group(0).map_or(p, |(_, end)| end);
                            let groups = (0..scratch.group_count())
                                .map(|group| scratch.group(group))
                                .collect();
                            (end, groups)
                        }));
                        compared += 1;
                        let (pat, bg) = (entry.pattern, entry.begin_text);
                        assert_eq!(
                            mine, theirs,
                            "{language} {pat:?} @{p} g={g} a={text_start} {bg:?}: {text:?}"
                        );
                    }
                }
            }
        });
    }
    compared
}

/// Compares each generated matcher of `G` with the regex engine on the
/// pattern's expression, and panics at the first difference.
///
/// Every pattern is tried at each character of the lines [`lines`] gives, in
/// parallel across available CPU threads.
/// A pattern with `\G` is tried with `\G` active and inactive.
/// A pattern with `\A` is tried on both the first line and a later line.
///
/// End patterns with a begin back-reference run across [`BEGIN_TEXTS`].
/// The regex engine expands that text while the lexer carries it on its frame
/// stack.
/// Every match end and every group the lexer reads ([`read_groups`]) must
/// agree.
/// No work limit applies, because the two sides count steps in different units.
///
/// It returns how many tries it compared.
#[cfg(feature = "_textmate")]
pub(crate) fn differential<G: Grammar>(
    language: &str,
    expressions: &[Expression<G::Pattern>],
) -> u64
where
    G::Pattern: Sync,
{
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::for_each_parallel;
    use crate::scope::TABLES;

    let lines = lines(language);
    let tried = build_tried::<G>(expressions);
    let unlimited = Limits::builder().work(None).build();
    let compared = AtomicU64::new(0);
    for_each_parallel(
        &lines,
        || (Arena::new(None, &TABLES), Scratch::default()),
        |(arena, scratch), line| {
            let count = compare_line::<G>(language, &tried, arena, scratch, &unlimited, line);
            compared.fetch_add(count, Ordering::Relaxed);
        },
    );
    compared.load(Ordering::Relaxed)
}

#[cfg(feature = "_textmate")]
#[test]
fn push_fixture_lines_skips_token_records() {
    let fixture = indoc! {"
        L local x = 1
        T 5 source.lua keyword.local.lua
        T 13 source.lua
        L
        L return x
        T 6 source.lua keyword.control.lua
    "};
    let mut out = Vec::new();
    push_fixture_lines(fixture, &mut out);
    assert_eq!(
        out,
        vec![
            ("local x = 1".to_owned(), true),
            (String::new(), true),
            ("return x".to_owned(), false),
        ]
    );
}
