//! Every list that a new language adds a row to is sorted by language.
//! Two pull requests that add different languages then edit different lines
//! of it.
//! Each test reads one file and names the first pair out of order.

use std::fmt::Debug;
use std::fs;
use std::path::Path;

/// The text of `path`, relative to the repository root.
fn read(path: &str) -> String {
    let root = option_env!("NISHIKI_WORKSPACE_ROOT").unwrap_or(env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(Path::new(root).join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// The lines of `text` between the line `open` and the next line `close`.
fn block<'a>(text: &'a str, open: &str, close: &str) -> Vec<&'a str> {
    let mut lines = text.lines().skip_while(|line| *line != open);
    assert!(lines.next().is_some(), "no line {open:?}");
    lines.take_while(|line| *line != close).collect()
}

/// The text between the first `open` and the next `close` in `line`.
fn between<'a>(line: &'a str, open: &str, close: &str) -> &'a str {
    let (_, rest) = line
        .split_once(open)
        .unwrap_or_else(|| panic!("no {open:?} in {line:?}"));
    rest.split_once(close).map_or(rest, |(inside, _)| inside)
}

/// Fails when a key of `list` is not after the one before it.
fn assert_sorted<K: Ord + Debug>(list: &str, keys: &[K]) {
    assert!(!keys.is_empty(), "{list} has no entries");
    if let Some([before, after, ..]) = keys.windows(2).find(|pair| pair[0] >= pair[1]) {
        panic!("{list} is not sorted: {before:?} comes before {after:?}");
    }
}

/// The quoted names of the TOML array `list`, which taplo writes on one line
/// until it outgrows the line, and one name per line after that.
fn toml_names(text: &str, list: &str) -> Vec<String> {
    let open = format!("{list} = [");
    let line = text
        .lines()
        .find(|line| line.starts_with(&open))
        .unwrap_or_else(|| panic!("no {list} array"));
    let lines = if line == open {
        block(text, &open, "]")
    } else {
        vec![between(line, "[", "]")]
    };
    lines
        .iter()
        .flat_map(|line| line.split(','))
        .map(|name| name.trim().trim_matches('"'))
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

#[test]
fn cargo_features_are_sorted() {
    let facade = read("crates/nishiki/Cargo.toml");
    for list in ["all", "config", "docs", "systems", "textmate", "web"] {
        assert_sorted(
            &format!("crates/nishiki/Cargo.toml's {list}"),
            &toml_names(&facade, list),
        );
    }
    let facade_features: Vec<&str> = facade
        .lines()
        .filter(|line| line.starts_with("lang-"))
        .filter_map(|line| line.split_once(" = ").map(|(feature, _)| feature))
        .collect();
    assert_sorted(
        "crates/nishiki/Cargo.toml's lang-* features",
        &facade_features,
    );

    let langs = read("crates/nishiki-langs/Cargo.toml");
    for list in ["all", "config", "docs", "systems", "web"] {
        assert_sorted(
            &format!("crates/nishiki-langs/Cargo.toml's {list}"),
            &toml_names(&langs, list),
        );
    }
    let langs_features: Vec<&str> = langs
        .lines()
        .filter(|line| line.starts_with("lang-"))
        .filter_map(|line| line.split_once(" = ").map(|(feature, _)| feature))
        .collect();
    assert_sorted(
        "crates/nishiki-langs/Cargo.toml's lang-* features",
        &langs_features,
    );
}

#[test]
fn the_readme_language_table_is_sorted() {
    let text = read("README.md");
    let variants: Vec<String> = text
        .lines()
        .skip_while(|line| !line.starts_with("| Language | Variant |"))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .map(|row| between(row, "`Language::", "`").to_ascii_lowercase())
        .collect();
    assert_sorted("the README's language table", &variants);
}

#[test]
fn the_feature_checks_are_sorted() {
    let text = read("mise-tasks/check/features.sh").replace("\\\n", " ");
    let languages: Vec<&str> = text
        .lines()
        .filter(|line| {
            line.starts_with("run_shard cargo check") && line.contains("--features lang-")
        })
        .filter_map(|line| line.rsplit_once("--features ").map(|(_, set)| set.trim()))
        .collect();
    assert_sorted("check/features.sh's languages", &languages);
    let tiers: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("run_shard cargo clippy"))
        .filter_map(|line| line.rsplit_once("--features ").map(|(_, set)| set.trim()))
        .filter(|set| ["config", "docs", "systems", "textmate", "web"].contains(set))
        .collect();
    assert_sorted("check/features.sh's tiers", &tiers);
}

#[test]
fn the_frame_tags_are_sorted() {
    let text = read("crates/nishiki-langs/src/tag.rs");
    let tags: Vec<&str> = block(&text, "tags! {", "}")
        .into_iter()
        .filter_map(|line| line.strip_prefix("    "))
        .filter_map(|line| line.split_once(" = 0x").map(|(tag, _)| tag))
        .collect();
    assert_sorted("crates/nishiki-langs/src/tag.rs's tags", &tags);
}

#[test]
fn the_scope_tables_are_sorted() {
    let text = read("crates/nishiki-langs/src/scope.rs");
    let tables: Vec<&str> = block(&text, "tables! {", "}")
        .into_iter()
        .filter(|line| line.ends_with(';'))
        .filter_map(|line| line.trim().split_once(" = ").map(|(table, _)| table))
        .collect();
    assert_sorted("crates/nishiki-langs/src/scope.rs's tables", &tables);
}

/// Markdown's fence languages, in `EMBEDDED`, are sorted by variant.
#[test]
fn the_markdown_embedded_languages_are_sorted() {
    let text = read("crates/nishiki-langs/src/markdown/rules.rs");
    let languages: Vec<String> = block(&text, "const EMBEDDED: &[(Language, &[S])] = &[", "];")
        .into_iter()
        .filter(|line| line.trim_start().starts_with("(Language::"))
        .map(|line| between(line, "Language::", ",").to_ascii_lowercase())
        .collect();
    assert_sorted(
        "crates/nishiki-langs/src/markdown/rules.rs's EMBEDDED",
        &languages,
    );
}

/// Markdown's fence scopes are sorted by name.
/// Front matter's scope is not a fence's, and C++'s `SourceCpp` follows its
/// fence scope.
#[test]
fn the_markdown_embedded_scopes_are_sorted() {
    let text = read("crates/nishiki-langs/src/markdown/scope.rs");
    let scopes: Vec<String> = text
        .lines()
        .filter(|line| {
            line.starts_with("    Embedded") && !line.starts_with("    EmbeddedFrontMatter")
        })
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_ascii_lowercase)
        .collect();
    assert_sorted(
        "crates/nishiki-langs/src/markdown/scope.rs's fence scopes",
        &scopes,
    );
}

/// THIRD-PARTY-NOTICES.md has one section per language, sorted by heading.
/// `C\#` escapes its `#`, so the escape is not part of the key.
#[test]
fn the_third_party_notices_are_sorted() {
    let text = read("THIRD-PARTY-NOTICES.md");
    let headings: Vec<String> = text
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .map(|heading| heading.replace('\\', "").to_lowercase())
        .collect();
    assert_sorted("THIRD-PARTY-NOTICES.md's sections", &headings);
}

#[test]
fn the_scratch_fields_are_sorted() {
    let text = read("crates/nishiki-langs/src/scratch.rs");
    let fields: Vec<&str> = block(&text, "pub struct Scratch {", "}")
        .into_iter()
        .filter_map(|line| line.strip_prefix("    pub(crate) "))
        .filter_map(|line| line.split_once(':').map(|(field, _)| field))
        .collect();
    assert_sorted("crates/nishiki-langs/src/scratch.rs's fields", &fields);
}

#[test]
fn the_oracle_inputs_are_sorted() {
    let text = read("oracle/inputs.ts");
    let commits: Vec<String> = text
        .lines()
        .filter_map(|line| line.strip_prefix("const "))
        .filter_map(|line| line.split_once(' ').map(|(name, _)| name))
        .map(str::to_ascii_lowercase)
        .collect();
    assert_sorted("oracle/inputs.ts's commits", &commits);
    let inputs = block(&text, "export const inputs: Input[] = [", "];").join("\n");
    let keys: Vec<(&str, &str)> = inputs
        .split(r#"lang: ""#)
        .skip(1)
        .map(|input| {
            let (lang, rest) = input.split_once('"').expect("a closing quote");
            (lang, between(rest, r#"name: ""#, r#"""#))
        })
        .collect();
    assert_sorted("oracle/inputs.ts's inputs", &keys);
}

/// Every fixture row is in the one fixture table, and a blank line ends it.
/// A row outside the table escapes this sort check, and GitHub renders it as
/// part of a paragraph or of the next table.
#[test]
fn the_oracle_sources_are_sorted() {
    let text = read("tests/oracle/SOURCES.md");
    let after_header = || {
        text.lines()
            .skip_while(|line| !line.starts_with("| Fixture |"))
            .skip(2)
    };
    let table: Vec<&str> = after_header()
        .take_while(|line| line.starts_with('|'))
        .collect();
    assert_eq!(
        after_header().nth(table.len()),
        Some(""),
        "tests/oracle/SOURCES.md's fixture table needs a blank line after it"
    );
    let rows = text
        .lines()
        .filter(|line| line.starts_with("| `") && !line.starts_with("| `themes/"))
        .count();
    assert_eq!(
        rows,
        table.len(),
        "tests/oracle/SOURCES.md has fixture rows outside its fixture table"
    );
    let fixtures: Vec<(&str, &str)> = table
        .iter()
        .map(|&row| {
            let fixture = between(row, "`", "`");
            fixture.split_once('/').expect("a language and a name")
        })
        .collect();
    assert_sorted("tests/oracle/SOURCES.md's fixtures", &fixtures);
    let labels: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with('[') && line.contains("]: "))
        .map(|line| between(line, "[", "]"))
        .collect();
    assert_sorted("tests/oracle/SOURCES.md's links", &labels);
}
