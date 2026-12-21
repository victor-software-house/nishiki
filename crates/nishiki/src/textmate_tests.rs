//! The engine against Shiki.
//!
//! Each grammar of the four hand-written languages runs over the fixtures
//! `oracle/generate.ts` wrote. It must give every non-whitespace byte the
//! scope stack Shiki gives it.

mod compile;
#[cfg(feature = "json")]
mod fidelity;
mod folds;
#[cfg(feature = "json")]
mod fuzz;
mod halts;
mod hand_off_lists;
#[cfg(all(feature = "lang-haml", feature = "lang-objective-c"))]
mod hand_offs;
mod inline_grammars;
#[cfg(all(feature = "json", feature = "lang-javascript", feature = "lang-css"))]
mod loaded;
mod parallel;
mod shiki;
mod speed;
mod table;

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::{fs, mem};

use nishiki_core::__internal::arena::{Arena, ROOT};
use nishiki_langs::__internal::{HAND_OFF_TARGETS, TABLES};
use nishiki_textmate::__internal::compile::link::link;
use nishiki_textmate::__internal::compile::{UnlinkedGrammar, compile};
use nishiki_textmate::__internal::regex;
use nishiki_textmate::__internal::regex::{Context, Programs, Regex, Sketch};
use nishiki_textmate::__internal::table::{Grammar, NONE};
use nishiki_textmate::__internal::tokenizer::{self, Scratch, Text};
use serde_json::Value;
use table::Table;

use crate::{HandOff, Highlighter, Language, Limit, Limits, LineReport, Stack, State, Syntax};

/// The tables the engine's tests run, one cell per table name.
///
/// The lock guards only the list of cells.
/// Each cell links its table once a process, so a test blocks only on the
/// table it runs.
static LINKED_TABLES: Mutex<Vec<(&str, &OnceLock<&Grammar>)>> = Mutex::new(Vec::new());

/// The test table named `name`, as `tests/engine/grammars/tables.json` lists
/// it, linked on first use.
fn table(name: &'static str) -> &'static Grammar {
    let cell = {
        let mut cells = LINKED_TABLES.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(&(_, cell)) = cells.iter().find(|&&(held, _)| held == name) {
            cell
        } else {
            let cell: &OnceLock<&Grammar> = Box::leak(Box::new(OnceLock::new()));
            cells.push((name, cell));
            cell
        }
    };
    cell.get_or_init(|| link_table(name))
}

/// Links the test table named `name`.
///
/// The Rust compiler links it from the Shiki grammars in
/// `tests/engine/grammars/`, which `oracle/engine-grammars.ts` writes.
/// The table lists the languages it hands regions to.
/// So an include of any other language's whole grammar matches nothing.
fn link_table(name: &str) -> &'static Grammar {
    let dir = crate::workspace_root().join("tests/engine/grammars");
    let read = |file: &str| fs::read_to_string(dir.join(file)).unwrap();
    let tables: Value = serde_json::from_str(&read("tables.json")).unwrap();
    let entry = tables
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["name"] == name)
        .unwrap();
    let grammars: Vec<UnlinkedGrammar> = entry["grammars"]
        .as_array()
        .unwrap()
        .iter()
        .map(|grammar| compile(&read(&format!("{}.json", grammar.as_str().unwrap()))).unwrap())
        .collect();
    let root = grammars
        .iter()
        .find(|grammar| entry["root"] == *grammar.scope)
        .unwrap();
    let set: Vec<&UnlinkedGrammar> = grammars.iter().collect();
    let hand_offs: Vec<_> = entry["handOffs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| {
            Language::from_name(id.as_str().unwrap())
                .unwrap()
                .hand_off_target()
        })
        .collect();
    link(root, &set, Some(&hand_offs), HAND_OFF_TARGETS).unwrap()
}

/// Whether the engine finds where rules start with its scanners, or searches
/// every rule alone, to check that both give one output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scanners {
    On,
    Off,
}

/// One source line of a fixture and Shiki's scope stack for each byte.
struct Line {
    text: String,
    stacks: Vec<String>,
}

fn fixtures(language: &str) -> Vec<PathBuf> {
    let dir = crate::workspace_root().join("tests/oracle").join(language);
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("the fixture directory exists")
        .map(|entry| entry.expect("a readable directory entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "txt"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no fixtures in {}", dir.display());
    paths
}

fn parse(path: &Path) -> Vec<Line> {
    let content = fs::read_to_string(path).expect("a readable fixture");
    parse_text(&content, &path.display().to_string())
}

/// The lines of a fixture's text, each with the scope stack of every byte.
/// `source` names the fixture in a panic.
/// A line record with no text, `L` alone, is an empty line.
fn parse_text(content: &str, source: &str) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut start = 0;
    for record in content.lines() {
        if let Some(text) = record.strip_prefix("L ").or((record == "L").then_some("")) {
            lines.push(Line {
                text: text.to_owned(),
                stacks: Vec::new(),
            });
            start = 0;
        } else if let Some(token) = record.strip_prefix("T ") {
            let (end, scopes) = token.split_once(' ').expect("a byte end and scopes");
            let end: usize = end.parse().expect("a byte end");
            let line = lines.last_mut().expect("a token after its line");
            line.stacks.extend((start..end).map(|_| scopes.to_owned()));
            start = end;
        } else {
            panic!("{source}: unknown record {record:?}");
        }
    }
    lines
}

/// What gives an embedded block of a fixture its scopes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Embedding {
    /// The tables' own rules, linked from the language's grammar.
    Tables,
    /// The language's hand lexer, which the tables hand the block to.
    #[cfg(all(feature = "json", feature = "lang-javascript", feature = "lang-css"))]
    Lexers,
}

/// Which rules the grammar's root reaches, through lists and captures.
fn reachable_rules(grammar: &Grammar) -> Vec<bool> {
    let mut reachable = vec![false; grammar.rules.len()];
    let mut todo = vec![grammar.root];
    while let Some(id) = todo.pop() {
        if mem::replace(&mut reachable[id], true) {
            continue;
        }
        let rule = &grammar.rules[id];
        if let Some(list) = grammar.lists.get(rule.list) {
            todo.extend(list.rules);
        }
        todo.extend(
            rule.captures
                .iter()
                .chain(rule.end_captures)
                .map(|cap| cap.retokenize)
                .filter(|&retokenize| retokenize != NONE),
        );
    }
    reachable
}

/// Where the block of `lines` that starts at line `at` ends: the first line
/// past it.
/// `inside` shows whether a line sits in a fence or front matter.
///
/// A block runs over blank lines, which Shiki gives no scopes.
/// It ends after the line that closes its fence, so the next fence starts a
/// block of its own.
fn block_end(lines: &[Line], at: usize, inside: impl Fn(&Line) -> bool) -> usize {
    let blank = |line: &Line| line.text.trim().is_empty();
    let closes_fence = |line: &Line| {
        let marks = line.text.trim();
        marks.len() >= 3 && (marks.bytes().all(|b| b == b'`') || marks.bytes().all(|b| b == b'~'))
    };
    let mut end = at + 1;
    while end < lines.len()
        && (inside(&lines[end]) || blank(&lines[end]))
        && (end - 1 == at || !closes_fence(&lines[end - 1]))
    {
        end += 1;
    }
    end
}

/// Which lines sit in an embedded block, a fence or front matter, of a
/// language the grammar's tables do not hold.
/// The tables hold the languages the oracle had when they were written.
/// A block of a language added since cannot match.
/// It is left out rather than failing every new language's pull request.
///
/// A block is of such a language in either of two cases:
/// - Shiki gives it a scope the tables never name;
/// - no list contains the rule that embeds the language, because the tables
///   left the rule out with the language.
///
/// Either of two signs shows the missing rule:
/// - a `meta.embedded.block.*` scope in the block that no rule reachable from
///   the root gives its contents;
/// - a fence line that Shiki names `fenced_code.block.language.markdown`, a
///   language's own fence rule. No reachable rule that names its language so
///   has a begin that matches the line. A body that ends at once contains no
///   embedded scope, as a Less body popped by its first character does. Only
///   this sign shows it.
///
/// With [`Embedding::Lexers`], the first case does not apply.
/// Hand lexers give the blocks their scopes, which the tables never name.
/// Then the rule that gives a block its `meta.embedded.block.*` scope must
/// also hand the block off or hold rules.
/// An include of a language that neither the set nor a lexer serves leaves it
/// with neither.
fn unknown_fences(grammar: &Grammar, lines: &[Line], embedding: Embedding) -> Vec<bool> {
    let inside = |line: &Line| {
        line.stacks.iter().any(|stack| {
            stack.contains("markup.fenced_code.block.markdown") || stack.contains(".frontmatter")
        })
    };
    let reachable = reachable_rules(grammar);
    let fills = |list: usize| {
        embedding == Embedding::Tables
            || grammar.hand_off(list).is_some()
            || grammar
                .lists
                .get(list)
                .is_some_and(|list| !list.rules.is_empty())
    };
    let embeds = |scope: &str| {
        grammar
            .rules
            .iter()
            .zip(&reachable)
            .any(|(rule, &reached)| {
                reached
                    && fills(rule.list)
                    && rule
                        .content_name
                        .iter()
                        .any(|&name| grammar.names.get(usize::from(name)) == Some(&scope))
            })
    };
    let fence_language = grammar
        .names
        .iter()
        .position(|&name| name == "fenced_code.block.language.markdown")
        .and_then(|index| u16::try_from(index).ok());
    let fence_rules: Vec<Regex> = grammar
        .rules
        .iter()
        .zip(&reachable)
        .filter(|&(rule, &reached)| {
            reached
                && rule
                    .captures
                    .iter()
                    .any(|cap| fence_language.is_some_and(|name| cap.name.contains(&name)))
        })
        .filter_map(|(rule, _)| {
            Regex::for_grammar(grammar.patterns[rule.begin].source, Programs::Full).ok()
        })
        .collect();
    let opens_known_fence = |line: &Line| {
        let text = format!("{}\n", line.text);
        let mut scratch = regex::Scratch::default();
        fence_rules.iter().any(|regex| {
            let mut steps = 10_000_000;
            let context = Context {
                search: Some(0),
                text_start: false,
            };
            regex.find(&mut scratch, text.as_bytes(), 0, context, &mut steps)
        })
    };
    let dropped_fence = |line: &Line| {
        line.stacks
            .iter()
            .any(|stack| stack.ends_with("fenced_code.block.language.markdown"))
            && !opens_known_fence(line)
    };
    let mut skip = vec![false; lines.len()];
    let mut at = 0;
    while at < lines.len() {
        if !inside(&lines[at]) {
            at += 1;
            continue;
        }
        let end = block_end(lines, at, inside);
        let unknown = dropped_fence(&lines[at])
            || lines[at..end]
                .iter()
                .flat_map(|line| &line.stacks)
                .flat_map(|stack| stack.split(' '))
                .any(|scope| {
                    scope != grammar.scope
                        && ((embedding == Embedding::Tables && !grammar.names.contains(&scope))
                            || (scope.starts_with("meta.embedded.block.") && !embeds(scope)))
                });
        if unknown {
            skip[at..end].fill(true);
        }
        at = end;
    }
    skip
}

/// The bytes of `lines` whose stack differs from Shiki's, and a message for
/// each of the first few.
/// Blocks of languages the tables do not hold are left out, as
/// [`unknown_fences`] finds them.
fn run(grammar: &'static Grammar, lines: &[Line], scanners: Scanners) -> (usize, usize, String) {
    let mut highlighter = Highlighter::<Table>::with_lexer(Table(grammar), Limits::unlimited());
    highlighter.scratch_mut().engine.no_scanner = scanners == Scanners::Off;
    let found = compare(
        &mut highlighter,
        lines,
        &unknown_fences(grammar, lines, Embedding::Tables),
    );
    (found.checked, found.missed, found.message)
}

/// The first byte whose scope stack differs from Shiki's.
struct Difference {
    /// The line, from 1.
    line: usize,
    /// The byte in the line, from 1.
    column: usize,
    expected: String,
    actual: String,
}

/// What lexing a fixture's lines found against Shiki's stacks.
struct Comparison {
    /// The non-whitespace bytes compared.
    checked: usize,
    /// How many of them differ.
    missed: usize,
    /// A message for each of the first few lines that differ.
    message: String,
    first: Option<Difference>,
    /// Every limit a line reached.
    reached: Vec<Limit>,
}

/// Lexes `lines` with `highlighter` and compares each non-whitespace byte
/// with Shiki's stack.
/// A line that `skip` marks is lexed but not compared.
fn compare<S: Syntax>(
    highlighter: &mut Highlighter<S>,
    lines: &[Line],
    skip: &[bool],
) -> Comparison {
    let mut state = State::default();
    let mut names: HashMap<u32, String> = HashMap::new();
    let (mut checked, mut missed) = (0, 0);
    let mut message = String::new();
    let mut shown = 0;
    let mut first = None;
    let mut reached: Vec<Limit> = Vec::new();
    for (number, line) in lines.iter().enumerate() {
        let mut out = Vec::new();
        let report = highlighter.line(&line.text, &mut state, &mut out);
        for limit in report.limits() {
            if !reached.contains(&limit) {
                reached.push(limit);
            }
        }
        let mut actual: Vec<u32> = Vec::new();
        let mut start = 0;
        for token in &out {
            actual.extend((start..token.end()).map(|_| token.stack().raw()));
            start = token.end();
        }
        if skip.get(number).copied().unwrap_or(false) {
            continue;
        }
        let mut line_missed = 0;
        for (column, byte) in line.text.bytes().enumerate() {
            if byte.is_ascii_whitespace() {
                continue;
            }
            checked += 1;
            let expected = line.stacks.get(column).map_or("", String::as_str);
            let got = match actual.get(column) {
                Some(&stack) => names.entry(stack).or_insert_with(|| {
                    let mut scopes: Vec<&str> =
                        highlighter.scopes(Stack::from_raw(stack)).collect();
                    scopes.reverse();
                    scopes.join(" ")
                }),
                None => "",
            };
            if expected != got {
                missed += 1;
                line_missed += 1;
                if first.is_none() {
                    first = Some(Difference {
                        line: number + 1,
                        column: column + 1,
                        expected: expected.to_owned(),
                        actual: String::from(got),
                    });
                }
                if line_missed == 1 && shown < 8 {
                    shown += 1;
                    message.push('\n');
                    let _ = write!(
                        message,
                        "  line {} col {}: {:?}",
                        number + 1,
                        column + 1,
                        line.text
                    );
                    message.push('\n');
                    let _ = write!(message, "    expected {expected}");
                    message.push('\n');
                    let _ = write!(message, "    actual   {got}");
                }
            }
        }
    }
    Comparison {
        checked,
        missed,
        message,
        first,
        reached,
    }
}

fn check(grammar: &'static Grammar, language: &str, scanners: Scanners) {
    let mut failures = Vec::new();
    for path in fixtures(language) {
        let (checked, missed, message) = run(grammar, &parse(&path), scanners);
        if missed > 0 {
            failures.push(format!(
                "{}: {missed} of {checked} bytes differ{message}",
                path.display()
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join(&"\n".repeat(2)));
}

#[test]
fn every_grammar_matches_shiki_without_the_scanners() {
    let grammars = [
        "rust",
        "shellscript",
        "typescript",
        "markdown",
        "python",
        "yaml",
        "make",
        "toml",
        "javascript",
    ];
    parallel::for_each_parallel(&grammars, |&name| check(table(name), name, Scanners::Off));
}

/// Where a line's frames come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frames {
    /// The frames the last line left on the scratch.
    Kept,
    /// The arena. A line of another grammar runs before each line on the
    /// same scratch, so no line finds its frames kept.
    Rebuilt,
}

/// The tokens of each of `lines` in `grammar`, as ends and scope names.
fn scoped_tokens(
    grammar: &'static Grammar,
    lines: &[Line],
    frames: Frames,
) -> Vec<Vec<(usize, String)>> {
    let other: &'static Grammar =
        if grammar.scope == table("toml").scope { table("yaml") } else { table("toml") };
    let mut arena = Arena::new(None, &TABLES);
    let limits = Limits::unlimited();
    let mut scratch = Scratch::default();
    let mut state = tokenizer::start(&mut arena, grammar, ROOT);
    let other_state = tokenizer::start(&mut arena, other, ROOT);
    let mut report = LineReport::default();
    let mut lexed = Vec::new();
    for line in lines {
        let mut out = Vec::new();
        if frames == Frames::Rebuilt {
            let text = Text {
                grammar: other,
                bytes: b"a = 1",
                start: 0,
                anchored: false,
                anchored_at_root: false,
            };
            tokenizer::line(
                &mut scratch,
                &mut arena,
                &limits,
                text,
                other_state,
                &mut out,
                &mut report,
            );
            out.clear();
        }
        let text = Text {
            grammar,
            bytes: line.text.as_bytes(),
            start: 0,
            anchored: false,
            anchored_at_root: false,
        };
        state = tokenizer::line(
            &mut scratch,
            &mut arena,
            &limits,
            text,
            state,
            &mut out,
            &mut report,
        );
        lexed.push(
            out.iter()
                .map(|token| {
                    let mut scopes: Vec<&str> = arena.scopes(token.stack().raw()).collect();
                    scopes.reverse();
                    (token.end(), scopes.join(" "))
                })
                .collect(),
        );
    }
    lexed
}

/// A line that reuses the frames the last line left lexes as one that loads
/// them from the arena.
/// The test covers every fixture of every grammar with fixtures.
#[test]
fn kept_frames_lex_as_rebuilt_ones() {
    let tables: [(&'static Grammar, &str); 12] = [
        (table("rust"), "rust"),
        (table("matlab"), "matlab"),
        (table("objective-c"), "objective-c"),
        (table("objective-cpp"), "objective-cpp"),
        (table("shellscript"), "shellscript"),
        (table("typescript"), "typescript"),
        (table("markdown"), "markdown"),
        (table("python"), "python"),
        (table("yaml"), "yaml"),
        (table("make"), "make"),
        (table("toml"), "toml"),
        (table("javascript"), "javascript"),
    ];
    let all: Vec<(&'static Grammar, &str)> =
        tables.into_iter().chain(SHIPPED.iter().copied()).collect();
    parallel::for_each_parallel(&all, |&(grammar, language)| {
        for path in fixtures(language) {
            let lines = parse(&path);
            assert_eq!(
                scoped_tokens(grammar, &lines, Frames::Kept),
                scoped_tokens(grammar, &lines, Frames::Rebuilt),
                "{}",
                path.display()
            );
        }
    });
}

/// The engine grammars the crate ships, with the oracle fixtures of each,
/// for the features that are on.
static SHIPPED: &[(&Grammar, &str)] = &[];

#[test]
fn an_embedded_line_is_lexed_from_its_start_with_absolute_ends() {
    let grammar: &'static Grammar = table("rust");
    let mut arena = Arena::new(None, &TABLES);
    let mut scratch = Scratch::default();
    let state = tokenizer::start_embedded(&mut arena, grammar, ROOT);
    let mut out = Vec::new();
    let mut report = LineReport::default();
    let line = b"> let x = 1;";
    tokenizer::line(
        &mut scratch,
        &mut arena,
        &Limits::unlimited(),
        Text {
            grammar,
            bytes: line,
            start: 2,
            anchored: true,
            anchored_at_root: false,
        },
        state,
        &mut out,
        &mut report,
    );
    let ends: Vec<usize> = out.iter().map(|t| t.end()).collect();
    assert!(ends.iter().all(|&end| end > 2), "{ends:?}");
    assert_eq!(ends.last(), Some(&line.len()));
    let first = arena.scopes(out[0].stack().raw()).collect::<Vec<_>>();
    assert_eq!(first.first(), Some(&"storage.type.rust"), "{first:?}");
    assert!(!first.contains(&"source.rust"), "{first:?}");
}

/// A tab that a capture brings into a filled scope name stays inside that
/// scope, as vscode-textmate splits a name at spaces only.
/// The shell grammar's quoted `<<-` heredoc end names its tab-indented
/// delimiter.
#[test]
fn a_tab_in_a_filled_name_stays_in_its_scope() {
    let lines: Vec<Line> = [r#"cat <<-"EOF""#, "\ttext", "\tEOF"]
        .into_iter()
        .map(|text| Line {
            text: text.to_owned(),
            stacks: Vec::new(),
        })
        .collect();
    let lexed = scoped_tokens(table("shellscript"), &lines, Frames::Kept);
    let end = lexed.last().expect("the delimiter's line");
    assert!(
        end.iter()
            .any(|(_, scopes)| scopes
                .ends_with(" punctuation.definition.string.heredoc.\tEOF.shell")),
        "{end:?}"
    );
}

/// Every begin pattern a shipped grammar's lists hold compiles if it parses,
/// for both kinds of line.
/// A scanner sketches a list's begin patterns from their parse alone.
/// A pattern that parsed but failed to compile would sit in the automaton.
/// Its candidates would then change the work a line spends.
///
/// An `end` or `while` pattern can refer to its begin's groups.
/// It compiles only once the tokenizer fills those in, and no list contains it.
#[test]
fn every_listed_pattern_that_parses_compiles() {
    let mut failures = Vec::new();
    for &(grammar, language) in SHIPPED {
        let begins: BTreeSet<usize> = grammar
            .lists
            .iter()
            .flat_map(|list| list.rules)
            .filter_map(|&rule| grammar.rules.get(rule).map(|rule| rule.begin))
            .collect();
        for pattern in begins
            .iter()
            .filter_map(|&begin| grammar.patterns.get(begin))
        {
            if Sketch::for_grammar(pattern.source).is_err() {
                continue;
            }
            for programs in [Programs::Lean, Programs::Full] {
                if let Err(error) = Regex::for_grammar(pattern.source, programs) {
                    failures.push(format!(
                        "{language} {programs:?} {:?}: {error:?}",
                        pattern.source
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
