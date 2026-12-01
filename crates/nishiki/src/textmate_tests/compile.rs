//! Linker tests that exercise `Language::ALL` and `oracle/engine-tables.ts`.

use indoc::formatdoc;
use nishiki_langs::__internal::HAND_OFF_TARGETS;
use nishiki_textmate::__internal::compile::compile;
use nishiki_textmate::__internal::compile::link::link;

use crate::{HandOff, Language};

/// Every language nishiki lexes takes a hand-off.
/// A grammar that includes the language's grammar scope, without that grammar
/// in the set, hands the region to the language's lexer.
/// The region is a `while` rule's, so it needs no halt.
#[test]
fn every_language_takes_the_hand_off_of_its_grammar_scope() {
    for &language in Language::ALL {
        let target = language.hand_off_target();
        let scope = target.identity.grammar_scope;
        let root = compile(&formatdoc! {r#"
            {{
              "scopeName": "source.a",
              "patterns": [
                {{ "begin": "<", "while": "^>", "patterns": [{{ "include": "{scope}" }}] }}
              ]
            }}
        "#})
        .unwrap();
        let tables = link(&root, &[], None, HAND_OFF_TARGETS).unwrap();
        let handed: Vec<_> = tables
            .hand_offs
            .iter()
            .map(|hand_off| hand_off.target)
            .collect();
        assert_eq!(handed, [target], "{}", language.id());
    }
}

/// The linker against `oracle/engine-tables.ts`, table for table.
mod survey {
    use std::collections::BTreeSet;
    use std::fmt::Write as _;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};
    use std::{env, fs};

    use nishiki_langs::__internal::HAND_OFF_TARGETS;
    use nishiki_textmate::__internal::compile::link::link;
    use nishiki_textmate::__internal::compile::{UnlinkedGrammar, compile};
    use nishiki_textmate::__internal::table::{Capture, Grammar, Matching, NONE};
    use serde_json::{Value, json};

    use crate::{HandOff, Language};

    /// An index as the JSON tables write it: `-1` for none.
    fn index(n: usize) -> Value {
        if n == NONE { json!(-1) } else { json!(n) }
    }

    fn caps(caps: &[Capture]) -> Value {
        caps.iter()
            .map(|c| {
                json!({
                    "index": c.index,
                    "name": c.name,
                    "contentName": c.content_name,
                    "retokenize": index(c.retokenize),
                })
            })
            .collect()
    }

    fn matching(matching: Matching) -> &'static str {
        match matching {
            Matching::Match => "Match",
            Matching::BeginEnd => "BeginEnd",
            Matching::BeginWhile => "BeginWhile",
            Matching::Container => "Container",
        }
    }

    /// The tables in the shape `engine-tables.ts` writes.
    fn tables(grammar: &Grammar) -> Value {
        json!({
            "scope": grammar.scope,
            "root": grammar.root,
            "names": grammar.names,
            "patterns": grammar
                .patterns
                .iter()
                .map(|p| json!({"source": p.source, "backrefs": p.backrefs}))
                .collect::<Vec<_>>(),
            "lists": grammar.lists.iter().map(|l| l.rules).collect::<Vec<_>>(),
            "injections": grammar
                .injections
                .iter()
                .map(|i| json!({"selector": i.selector, "rule": i.rule}))
                .collect::<Vec<_>>(),
            "rules": grammar.rules.iter().map(|r| json!({
                "matching": matching(r.matching),
                "name": r.name,
                "contentName": r.content_name,
                "begin": index(r.begin),
                "end": index(r.end),
                "until": index(r.until),
                "captures": caps(r.captures),
                "endCaptures": caps(r.end_captures),
                "list": r.list,
                "applyEndLast": r.apply_end_last,
            })).collect::<Vec<_>>(),
            "handOffs": grammar
                .hand_offs
                .iter()
                .map(|h| {
                    json!({
                        "language": format!(
                            "{:?}",
                            Language::from_name(h.target.identity.id).unwrap()
                        ),
                        "before": h.before,
                        "after": h.after,
                    })
                })
                .collect::<Vec<_>>(),
            "listHandOffs": grammar.list_hand_offs,
            "handingCaptures": grammar.handing_captures,
            "dfaCache": grammar.dfa_cache,
        })
    }

    /// The path of the first place where `a` and `b` differ.
    fn first_difference(a: &Value, b: &Value, path: &str) -> Option<String> {
        match (a, b) {
            (Value::Object(x), Value::Object(y)) => {
                let keys: BTreeSet<&String> = x.keys().chain(y.keys()).collect();
                keys.into_iter().find_map(|key| {
                    first_difference(
                        x.get(key).unwrap_or(&Value::Null),
                        y.get(key).unwrap_or(&Value::Null),
                        &format!("{path}.{key}"),
                    )
                })
            }
            (Value::Array(x), Value::Array(y)) => {
                if x.len() != y.len() {
                    return Some(format!("{path}: {} entries, not {}", x.len(), y.len()));
                }
                x.iter()
                    .zip(y)
                    .enumerate()
                    .find_map(|(i, (x, y))| first_difference(x, y, &format!("{path}[{i}]")))
            }
            _ if a == b => None,
            _ => Some(format!("{path}: {a} against {b}")),
        }
    }

    /// Links the grammars of `sources` and compares the tables with the JSON
    /// beside it. Returns the time compiling and linking took, and the
    /// difference if any.
    fn check(dir: &Path, base: &str) -> (Duration, Option<String>) {
        let sources = fs::read_to_string(dir.join(format!("{base}.sources.jsonl"))).unwrap();
        let mut lines = sources.lines();
        let header: Value = serde_json::from_str(lines.next().unwrap()).unwrap();
        let started = Instant::now();
        let grammars: Vec<UnlinkedGrammar> = lines.map(|line| compile(line).unwrap()).collect();
        let root_scope = header["root"].as_str().unwrap();
        let root = grammars.iter().find(|g| g.scope == root_scope).unwrap();
        let set: Vec<&UnlinkedGrammar> = grammars.iter().collect();
        let handed: Vec<_> = header["handed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|id| {
                Language::from_name(id.as_str().unwrap())
                    .unwrap()
                    .hand_off_target()
            })
            .collect();
        let linked = link(root, &set, Some(&handed), HAND_OFF_TARGETS);
        let took = started.elapsed();
        let expected = fs::read_to_string(dir.join(format!("{base}.json")));
        let refused = fs::read_to_string(dir.join(format!("{base}.error")));
        let difference = match (linked, expected, refused) {
            (Ok(linked), Ok(expected), _) => {
                let expected: Value = serde_json::from_str(&expected).unwrap();
                first_difference(&tables(linked), &expected, "")
            }
            (Err(_), Err(_), Ok(_)) => None,
            (Ok(_), Err(_), Ok(refused)) => Some(format!("engine-tables.ts refused it: {refused}")),
            (Err(error), Ok(_), _) => Some(format!("the linker refused it: {error}")),
            (Ok(_) | Err(_), Err(_), Err(_)) => Some("no tables and no error".to_owned()),
        };
        (took, difference)
    }

    #[test]
    #[ignore = "a survey over scratch directories"]
    fn link_survey() {
        let Some(dirs) = env::var_os("NISHIKI_LINK_SURVEY") else {
            return;
        };
        let mut specs: Vec<(PathBuf, String)> = Vec::new();
        for dir in env::split_paths(&dirs) {
            for entry in fs::read_dir(&dir).unwrap() {
                let name = entry.unwrap().file_name().into_string().unwrap();
                if let Some(base) = name.strip_suffix(".sources.jsonl") {
                    specs.push((dir.clone(), base.to_owned()));
                }
            }
        }
        specs.sort();
        let mut report = String::new();
        let mut total = Duration::ZERO;
        let mut slowest = (Duration::ZERO, String::new());
        for (dir, base) in &specs {
            let (took, difference) = check(dir, base);
            total += took;
            if took > slowest.0 {
                slowest = (took, base.clone());
            }
            if let Some(difference) = difference {
                writeln!(report, "  {}/{base}: {difference}", dir.display()).unwrap();
            }
        }
        eprintln!(
            "{} specs, compiled and linked in {total:?}; slowest {} in {:?}",
            specs.len(),
            slowest.1,
            slowest.0
        );
        assert!(report.is_empty(), "tables differ:\n{report}");
    }

    #[test]
    #[ignore = "a survey over scratch directories"]
    fn every_grammar_links_with_every_hand_lexer() {
        let Some(dirs) = env::var_os("NISHIKI_LINK_SURVEY") else {
            return;
        };
        let mut failures = Vec::new();
        let mut linked = [0usize; 2];
        let mut handing = [0usize; 2];
        for dir in env::split_paths(&dirs) {
            let mut bases: Vec<String> = fs::read_dir(&dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .filter_map(|name| name.strip_suffix(".sources.jsonl").map(str::to_owned))
                .collect();
            bases.sort();
            for base in bases {
                let sources =
                    fs::read_to_string(dir.join(format!("{base}.sources.jsonl"))).unwrap();
                let mut lines = sources.lines();
                let header: Value = serde_json::from_str(lines.next().unwrap()).unwrap();
                let grammars: Vec<UnlinkedGrammar> =
                    lines.map(|line| compile(line).unwrap()).collect();
                let root_scope = header["root"].as_str().unwrap();
                let root = grammars.iter().find(|g| g.scope == root_scope).unwrap();
                let set: Vec<&UnlinkedGrammar> = grammars.iter().collect();
                for (way, (name, set)) in [("full", &set[..]), ("alone", &[][..])]
                    .into_iter()
                    .enumerate()
                {
                    match link(root, set, None, HAND_OFF_TARGETS) {
                        Ok(tables) => {
                            linked[way] += 1;
                            handing[way] += usize::from(!tables.hand_offs.is_empty());
                        }
                        Err(error) => failures.push(format!("{base} {name}: {error}")),
                    }
                }
            }
        }
        eprintln!(
            "with their grammars: {} linked, {} hand off; alone: {} linked, {} hand off",
            linked[0], handing[0], linked[1], handing[1]
        );
        assert!(
            failures.is_empty(),
            "grammars that did not link: {failures:#?}"
        );
    }
}
