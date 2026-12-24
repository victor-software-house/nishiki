//! The engine against Shiki.
//!
//! Each grammar of the four hand-written languages runs over the fixtures
//! `oracle/generate.ts` wrote. It must give every non-whitespace byte the
//! scope stack Shiki gives it.

mod comparison;
mod compile;
mod fences;
#[cfg(feature = "json")]
mod fidelity;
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
mod table;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use nishiki_core::__internal::arena::{Arena, ROOT};
use nishiki_langs::__internal::{HAND_OFF_TARGETS, TABLES};
use nishiki_textmate::__internal::compile::link::link;
use nishiki_textmate::__internal::compile::{UnlinkedGrammar, compile};
use nishiki_textmate::__internal::regex::{
    Context, Programs, Regex, Scratch as RegexScratch, Sketch,
};
use nishiki_textmate::__internal::table::Grammar;
use nishiki_textmate::__internal::tokenizer::{self, Scratch, Text};
use serde_json::Value;

use self::comparison::compare;
use self::fences::{Embedding, unknown_fences};
use self::table::Table;
use crate::{HandOff, Highlighter, Language, Limits, LineReport};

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
        if let Some(text) = record
            .strip_prefix("L ")
            .or_else(|| (record == "L").then_some(""))
        {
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

/// Lines with text beyond ASCII:
///
/// - text that starts with every UTF-8 lead byte from `0xC2` to `0xF4`, alone,
///   between ASCII and all together;
/// - such text across and after the 64-byte blocks of the ASCII check;
/// - samples of CJK, Cyrillic, Greek, Arabic, emoji and a combining mark alone.
fn lines_beyond_ascii() -> Vec<String> {
    let mut buffer = [0; 4];
    let firsts: Vec<char> = (0xc2..=0xf4_u8)
        .filter_map(|lead| {
            (0x80..=0x10_ffff)
                .filter_map(char::from_u32)
                .find(|c| c.encode_utf8(&mut buffer).as_bytes().first() == Some(&lead))
        })
        .collect();
    let mut lines: Vec<String> = firsts
        .iter()
        .flat_map(|c| [c.to_string(), format!("a{c}b ss {c}")])
        .collect();
    lines.push(firsts.iter().collect());
    let ascii = "x".repeat(63);
    lines.extend([
        format!("{ascii}ß"),
        format!("{ascii}xß{ascii}"),
        format!("{ascii}{ascii}xx漢字 ﬁ"),
        format!("{ascii}{ascii}xx漢字"),
    ]);
    lines.extend(
        [
            r#"let 漢字 = "中文字符""#,
            "Привет, мир",
            "λόγος και ἀρχή",
            "مرحبا بالعالم",
            "party 🎉🎉 time",
            "\u{301}",
            "straße ﬁle",
            "x ∈ A → y ≤ z",
            "R = 5 Ω",
        ]
        .map(String::from),
    );
    lines
}

/// Every shipped engine grammar lexes the lines of [`lines_beyond_ascii`]
/// within the default work limit.
/// The line kind's check, and each step after it, makes progress on any text.
#[test]
fn lines_beyond_ascii_lex_within_the_work_limit() {
    let limits = Limits::default();
    let lines = lines_beyond_ascii();
    for &(grammar, language) in SHIPPED {
        let mut arena = Arena::new(None, &TABLES);
        let mut scratch = Scratch::default();
        let mut state = tokenizer::start(&mut arena, grammar, ROOT);
        for line in &lines {
            let mut out = Vec::new();
            let mut report = LineReport::default();
            state = tokenizer::line(
                &mut scratch,
                &mut arena,
                &limits,
                Text {
                    grammar,
                    bytes: line.as_bytes(),
                    start: 0,
                    anchored: false,
                    anchored_at_root: false,
                },
                state,
                &mut out,
                &mut report,
            );
            assert!(report.is_complete(), "{language} on {line:?}: {report:?}");
        }
    }
}

/// The most fixture lines of one grammar the lean check reads.
const LEAN_LINES: usize = 3_000;

/// The letters the folds of more than one character are made of in ASCII, in
/// both cases, and the pairs they form.
const FOLD_LETTERS: &[u8] = b"sSfFtTiIlL";
const FOLD_PAIRS: &[&str] = &["ss", "SS", "st", "ST", "ff", "fi", "FI", "fl", "ffi", "ffl"];

/// A step of a xorshift generator, so the mutations are the same on every
/// run.
fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

/// Two copies of `line` mutated in ASCII, as `oracle/fuzz.ts` mutates a
/// corpus.
///
/// - One has a third of its letters turned into the letters of the folds.
/// - One has a pair of them inserted at a random place.
fn fold_mutations(line: &str, seed: &mut u64) -> [String; 2] {
    let letters: String = line
        .chars()
        .map(|c| {
            let roll = next(seed);
            if c.is_ascii_alphabetic() && roll.is_multiple_of(3) {
                let pick = usize::try_from(roll / 3).unwrap_or(0) % FOLD_LETTERS.len();
                char::from(FOLD_LETTERS[pick])
            } else {
                c
            }
        })
        .collect();
    let boundaries: Vec<usize> = (0..=line.len())
        .filter(|&at| line.is_char_boundary(at))
        .collect();
    let roll = usize::try_from(next(seed)).unwrap_or(0);
    let at = boundaries[roll % boundaries.len()];
    let pair = FOLD_PAIRS[(roll / boundaries.len()) % FOLD_PAIRS.len()];
    [letters, format!("{}{pair}{}", &line[..at], &line[at..])]
}

/// Every match of `regex` in `text`, each with its groups, searching again
/// from the end of the last as the tokenizer does, with `\G` where each
/// search starts.
fn every_match(regex: &Regex, text: &[u8]) -> Vec<Vec<Option<(usize, usize)>>> {
    let mut scratch = RegexScratch::default();
    let mut found = Vec::new();
    let mut from = 0;
    while from <= text.len() {
        let mut steps = 10_000_000;
        let context = Context {
            search: Some(from),
            text_start: true,
        };
        if !regex.find(&mut scratch, text, from, context, &mut steps) {
            break;
        }
        let groups: Vec<Option<(usize, usize)>> =
            (0..=regex.groups()).map(|g| scratch.group(g)).collect();
        let Some(Some((start, end))) = groups.first().copied() else {
            break;
        };
        found.push(groups);
        from = if end > start { end } else { start + 1 };
        while text.get(from).is_some_and(|&b| b & 0xc0 == 0x80) {
            from += 1;
        }
    }
    found
}

/// Lean and full programs find the same matches and groups on a line that
/// contains no wide fold character.
///
/// The test covers every pattern of every shipped engine grammar whose lean
/// program differs.
///
/// The lines are the grammar's fixtures that are lean, up to [`LEAN_LINES`].
/// Two copies of each are mutated in ASCII toward the folds' letters and
/// pairs. The lean program must still match them as the full one does.
#[test]
fn lean_programs_match_as_full_ones_on_lean_lines() {
    let mut failures = Vec::new();
    let mut seed = 0x9e37_79b9_7f4a_7c15;
    for &(grammar, language) in SHIPPED {
        let patterns: Vec<&str> = grammar
            .patterns
            .iter()
            .map(|pattern| pattern.source)
            .filter(|source| Regex::lean_differs(source))
            .collect();
        if patterns.is_empty() {
            continue;
        }
        let read: Vec<String> = fixtures(language)
            .iter()
            .flat_map(|path| {
                parse(path)
                    .into_iter()
                    .map(|line| line.text)
                    .collect::<Vec<_>>()
            })
            .filter(|text| Programs::of(text.as_bytes()) == Programs::Lean)
            .collect();
        let stride = read.len().div_ceil(LEAN_LINES).max(1);
        let mut lines = Vec::new();
        for text in read.iter().step_by(stride) {
            lines.extend(fold_mutations(text, &mut seed));
            lines.push(text.clone());
        }
        for source in patterns {
            let lean = Regex::for_grammar(source, Programs::Lean);
            let full = Regex::for_grammar(source, Programs::Full);
            let (Ok(lean), Ok(full)) = (lean, full) else {
                failures.push(format!("{language}: {source:?} compiles for one kind only"));
                continue;
            };
            for line in &lines {
                let text = format!("{line}\n");
                if every_match(&lean, text.as_bytes()) != every_match(&full, text.as_bytes()) {
                    failures.push(format!("{language}: {source:?} on {line:?}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Times the engine on the fixtures of one language, in MiB/s.
/// It reports three figures:
///
/// - the best of five passes, each with a fresh scratch: a document of its own,
///   whose lazy automata start empty;
/// - the best of five passes that reuse one scratch;
/// - the slowest line's best time in the fresh passes.
///
/// The first pass is not timed.
/// It builds the scanners, which a program builds once.
/// Run with `cargo test --release --lib engine_speed -- --ignored --nocapture`.
#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "a measurement that prints its table"
)]
fn speed(grammar: &'static Grammar, language: &str, limits: &Limits, scanners: Scanners) {
    use std::time::Instant;
    for path in fixtures(language) {
        let lines = parse(&path);
        let bytes: usize = lines.iter().map(|l| l.text.len() + 1).sum();
        let mut worst = vec![f64::MAX; lines.len()];
        let pass = |scratch: &mut Scratch, worst: Option<&mut Vec<f64>>| {
            let mut arena = Arena::new(limits.nodes, &TABLES);
            scratch.no_scanner = scanners == Scanners::Off;
            let mut state = tokenizer::start(&mut arena, grammar, ROOT);
            let mut out = Vec::new();
            let mut worst = worst;
            let begin = Instant::now();
            for (number, line) in lines.iter().enumerate() {
                out.clear();
                let mut report = LineReport::default();
                let t = Instant::now();
                state = tokenizer::line(
                    scratch,
                    &mut arena,
                    limits,
                    Text {
                        grammar,
                        bytes: line.text.as_bytes(),
                        start: 0,
                        anchored: false,
                        anchored_at_root: false,
                    },
                    state,
                    &mut out,
                    &mut report,
                );
                if let Some(worst) = worst.as_deref_mut() {
                    worst[number] = worst[number].min(t.elapsed().as_secs_f64());
                }
            }
            begin.elapsed().as_secs_f64()
        };
        let first = pass(&mut Scratch::default(), None);
        eprintln!("  first pass (builds the scanners) {:.1} ms", first * 1e3);
        let cold = (0..5)
            .map(|_| pass(&mut Scratch::default(), Some(&mut worst)))
            .fold(f64::MAX, f64::min);
        let mut scratch = Scratch::default();
        let warm = (0..5)
            .map(|_| pass(&mut scratch, None))
            .fold(f64::MAX, f64::min);
        let mut sorted = worst;
        sorted.sort_by(f64::total_cmp);
        let p99 = sorted[sorted.len() * 99 / 100];
        let max = sorted[sorted.len() - 1];
        let mib = |seconds: f64| bytes as f64 / seconds / 1_048_576.0;
        eprintln!(
            "{language:12} {:32} cold {:7.2}  warm {:7.2} MiB/s  p99 {:7.1} us  max {:7.1} us",
            path.file_stem().and_then(|s| s.to_str()).unwrap_or(""),
            mib(cold),
            mib(warm),
            p99 * 1e6,
            max * 1e6,
        );
    }
}

#[test]
#[ignore = "a measurement, run in release mode"]
fn engine_speed() {
    let limits = Limits::default();
    for scanners in [Scanners::Off, Scanners::On] {
        eprintln!(
            "scanners {}",
            if scanners == Scanners::Off { "off" } else { "on" }
        );
        speed(table("rust"), "rust", &limits, scanners);
        speed(table("shellscript"), "shellscript", &limits, scanners);
        speed(table("typescript"), "typescript", &limits, scanners);
        speed(table("markdown"), "markdown", &limits, scanners);
        speed(table("python"), "python", &limits, scanners);
        speed(table("yaml"), "yaml", &limits, scanners);
    }
}

/// The most work any oracle line costs the machine, as a share of the
/// default budget.
/// That budget is 64 steps a byte plus 4,096, at 32 machine steps each.
#[test]
#[ignore = "a measurement"]
#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "a measurement that prints its table"
)]
fn work_per_line() {
    let grammars: [(&str, &'static Grammar); 6] = [
        ("rust", table("rust")),
        ("shellscript", table("shellscript")),
        ("typescript", table("typescript")),
        ("markdown", table("markdown")),
        ("python", table("python")),
        ("yaml", table("yaml")),
    ];
    for (language, grammar) in grammars {
        let mut worst = 0.0_f64;
        let mut worst_line = String::new();
        for path in fixtures(language) {
            let lines = parse(&path);
            let mut arena = Arena::new(None, &TABLES);
            let mut scratch = Scratch::default();
            let mut state = tokenizer::start(&mut arena, grammar, ROOT);
            for line in &lines {
                let mut out = Vec::new();
                let mut report = LineReport::default();
                state = tokenizer::line(
                    &mut scratch,
                    &mut arena,
                    &Limits::unlimited(),
                    Text {
                        grammar,
                        bytes: line.text.as_bytes(),
                        start: 0,
                        anchored: false,
                        anchored_at_root: false,
                    },
                    state,
                    &mut out,
                    &mut report,
                );
                let budget = (64 * line.text.len() + 4096) * 32;
                let ratio = scratch.spent as f64 / budget as f64;
                if ratio > worst {
                    worst = ratio;
                    worst_line = format!("{} steps: {:?}", scratch.spent, line.text);
                }
            }
        }
        eprintln!(
            "{language:12} worst line {worst:5.2} of the default budget  {}",
            worst_line.chars().take(90).collect::<String>()
        );
    }
}
