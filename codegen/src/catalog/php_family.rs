//! Shared rule-table and `words.rs` generator for the PHP family
//! (`php`, `blade`, and `hack`).

use std::{collections::HashMap, fs, path::Path};

use indoc::indoc;
use nishiki::unstable::codegen::{
    flatten::flatten,
    starts::BackrefStart,
    tables::{Rule, RuleTables, Tables},
};
use serde_json::{Map, Value, json};

use super::{
    php_words::{self, WordTableSpec, plan_word_tables},
    php_words_emit::{extra_after_patterns, words_file},
    specs::{BASE_EMIT, JSON_PROBE_CFG},
};
use crate::{
    File,
    emit::{
        EmbedSpec, Embeds, EmitSpec, GrammarExtras, NestedCaptures, RuleOrder, ScopeFormat,
        ScopeNaming, grammar_file_with, scope_file,
    },
    error::Error,
    languages::{blade::BLADE, hack::HACK, php::PHP},
    licences::{ensure_shippable, test_data_grammars},
    source::Source,
};

/// Header import injected into PHP-family `grammar.rs` files.
const END_HEADER: &str = indoc!(
    r"
        use super::engine::End;

    "
);

const fn embed(scope: &'static str, engine: &'static str, feature: &'static str) -> EmbedSpec {
    EmbedSpec {
        scope,
        engine,
        feature,
        require_sibling: None,
    }
}

const PHP_EMBEDS: &[EmbedSpec] = &[
    embed("text.html.basic", "Html", "lang-html"),
    embed("text.xml", "Xml", "lang-xml"),
    embed("source.sql", "Sql", "lang-sql"),
    embed("source.js", "JavaScript", "lang-javascript"),
    embed("source.json", "Json", "lang-json"),
    embed("source.css", "Css", "lang-css"),
];

const BLADE_EMBEDS: &[EmbedSpec] = &[
    embed("text.html.basic", "Html", "lang-html"),
    embed("text.html.php.blade", "Blade", "lang-blade"),
    embed("text.xml", "Xml", "lang-xml"),
    embed("source.sql", "Sql", "lang-sql"),
    embed("source.js", "JavaScript", "lang-javascript"),
    embed("source.json", "Json", "lang-json"),
    embed("source.css", "Css", "lang-css"),
];

const HACK_EMBEDS: &[EmbedSpec] = &[
    embed("text.html.basic", "Html", "lang-html"),
    embed("source.sql", "Sql", "lang-sql"),
];

const PHP_TABLES: &[WordTableSpec] = &[
    WordTableSpec {
        name: "Support",
        key: "support",
        fold: true,
        slash: false,
        deep: false,
    },
    WordTableSpec {
        name: "Constants",
        key: "constants",
        fold: false,
        slash: true,
        deep: false,
    },
    WordTableSpec {
        name: "Classes",
        key: "class-builtin",
        fold: true,
        slash: true,
        deep: false,
    },
];

const BLADE_TABLES: &[WordTableSpec] = &[
    WordTableSpec {
        name: "SupportHead",
        key: "support_head",
        fold: true,
        slash: false,
        deep: false,
    },
    WordTableSpec {
        name: "SupportOutput",
        key: "support_output",
        fold: true,
        slash: false,
        deep: false,
    },
    WordTableSpec {
        name: "SupportTail",
        key: "support_tail",
        fold: true,
        slash: false,
        deep: false,
    },
    WordTableSpec {
        name: "Constants",
        key: "constants",
        fold: false,
        slash: true,
        deep: false,
    },
    WordTableSpec {
        name: "Classes",
        key: "class-builtin",
        fold: true,
        slash: true,
        deep: false,
    },
];

const HACK_TABLES: &[WordTableSpec] = &[
    WordTableSpec {
        name: "Support",
        key: "support",
        fold: true,
        slash: false,
        deep: false,
    },
    WordTableSpec {
        name: "Constants",
        key: "constants",
        fold: false,
        slash: true,
        deep: true,
    },
    WordTableSpec {
        name: "Classes",
        key: "class-builtin",
        fold: true,
        slash: true,
        deep: false,
    },
];

/// Pre-flatten grammar preprocessing kind for a PHP-family language.
#[derive(Clone, Copy)]
enum Preprocess {
    None,
    Blade,
    Hack,
}

/// Configuration for one PHP-family language (`php`, `blade`, or `hack`).
struct PhpFamilySpec {
    tables: RuleTables,
    emit: EmitSpec,
    preprocess: Preprocess,
    word_tables: &'static [WordTableSpec],
    support_all_lists: bool,
    html_first: Option<&'static str>,
}

const SPECS: &[PhpFamilySpec] = &[
    PhpFamilySpec {
        tables: PHP,
        emit: EmitSpec {
            language: "php",
            grammar: "php",
            engine: "Php",
            table: "PHP",
            suffix: "php",
            scope_format: ScopeFormat::Dynamic,
            scope_naming: ScopeNaming::BareSuffix,
            backref_start: BackrefStart::Any,
            rule_order: RuleOrder::RootFirst,
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::Rule,
            embeds: Embeds::Direct {
                entries: PHP_EMBEDS,
                after_own: true,
            },
            ..BASE_EMIT
        },
        preprocess: Preprocess::None,
        word_tables: PHP_TABLES,
        support_all_lists: true,
        html_first: Some("Fence"),
    },
    PhpFamilySpec {
        tables: BLADE,
        emit: EmitSpec {
            language: "blade",
            grammar: "blade",
            engine: "Blade",
            table: "BLADE",
            suffix: "php",
            scope_format: ScopeFormat::Dynamic,
            scope_naming: ScopeNaming::BareSuffix,
            backref_start: BackrefStart::Any,
            rule_order: RuleOrder::RootFirst,
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::Rule,
            embeds: Embeds::Direct {
                entries: BLADE_EMBEDS,
                after_own: false,
            },
            ..BASE_EMIT
        },
        preprocess: Preprocess::Blade,
        word_tables: BLADE_TABLES,
        support_all_lists: false,
        html_first: None,
    },
    PhpFamilySpec {
        tables: HACK,
        emit: EmitSpec {
            language: "hack",
            grammar: "hack",
            engine: "Hack",
            table: "HACK",
            suffix: "php",
            scope_format: ScopeFormat::Dynamic,
            scope_naming: ScopeNaming::BareSuffix,
            backref_start: BackrefStart::Any,
            rule_order: RuleOrder::RootFirst,
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::Rule,
            embeds: Embeds::Direct {
                entries: HACK_EMBEDS,
                after_own: true,
            },
            ..BASE_EMIT
        },
        preprocess: Preprocess::Hack,
        word_tables: HACK_TABLES,
        support_all_lists: true,
        html_first: Some("Document"),
    },
];

/// Flattened [`Tables`] for a PHP-family language, with word tables collapsed.
pub(super) fn tables_of(root: &Path, language: &str) -> Result<Option<Tables>, Error> {
    let Some(spec) = SPECS.iter().find(|spec| spec.tables.language == language) else {
        return Ok(None);
    };
    let (_, tables, _) = prepare(root, spec)?;
    Ok(Some(tables))
}

/// Generates `scope.rs`, `grammar.rs`, and `words.rs` for `php`, `blade`, and
/// `hack`.
pub(super) fn files(root: &Path) -> Result<Vec<File>, Error> {
    let mut out = Vec::with_capacity(SPECS.len() * 3);
    for spec in SPECS {
        let (grammar_scope, tables, plan) = prepare(root, spec)?;
        let scope_text = scope_file(&tables, &grammar_scope, &spec.emit)?;
        let end_halts = build_end_halts(&tables, spec)?;
        let after_patterns = extra_after_patterns(&tables, &plan)?;
        let extras = GrammarExtras {
            extra_scopes: &[],
            extra_header: END_HEADER,
            extra_after_patterns: &after_patterns,
            start_regex_overrides: Some(&plan.start_regex_overrides),
            end_halt_overrides: Some(("End", &end_halts)),
        };
        let grammar_text = grammar_file_with(&tables, &grammar_scope, &spec.emit, &extras)?;
        let words_text = words_file(spec.tables.language, &plan)?;
        out.push(File {
            path: format!("crates/nishiki-langs/src/{}/scope.rs", spec.emit.language),
            text: scope_text,
        });
        out.push(File {
            path: format!("crates/nishiki-langs/src/{}/grammar.rs", spec.emit.language),
            text: grammar_text,
        });
        out.push(File {
            path: format!("crates/nishiki-langs/src/{}/words.rs", spec.emit.language),
            text: words_text,
        });
    }
    Ok(out)
}

/// Loads, preprocesses, flattens, adds `Fence`/`Document` when configured, and
/// plans word tables for `spec`.
fn prepare(
    root: &Path,
    spec: &PhpFamilySpec,
) -> Result<(String, Tables, php_words::PhpWordPlan), Error> {
    let test_only = test_data_grammars(root)?;
    ensure_shippable(&test_only, spec.tables.grammar)?;
    let path = root.join(format!(
        "tests/engine/grammars/{}.json",
        spec.tables.grammar
    ));
    let raw = fs::read_to_string(&path).map_err(|source| Error::Io {
        path: path.clone(),
        source,
    })?;
    let mut json: Value = serde_json::from_str(&raw).map_err(|source| Error::Json {
        path: path.clone(),
        source,
    })?;
    match spec.preprocess {
        Preprocess::None => {}
        Preprocess::Blade => preprocess_blade(&mut json)?,
        Preprocess::Hack => preprocess_hack(&mut json)?,
    }
    let expected_support = if spec.support_all_lists {
        json.get("repository")
            .and_then(|r| r.get("support"))
            .and_then(|s| s.get("patterns"))
            .and_then(Value::as_array)
            .map(Vec::len)
    } else {
        None
    };
    let text = serde_json::to_string(&json).map_err(|source| Error::Json {
        path: path.clone(),
        source,
    })?;
    let source = Source::parse(spec.tables.grammar, &text)
        .map_err(|source| Error::Grammar { path, source })?;
    let grammar_scope = source.scope().to_owned();
    let mut tables =
        flatten(source.grammar(), &[], &spec.tables).map_err(|source| Error::Generate {
            language: spec.tables.language,
            source,
        })?;
    if let Some(html_rule) = spec.html_first {
        let root_patterns = tables
            .rules
            .iter()
            .find(|r| r.id == "Root")
            .map(|r| r.patterns.clone())
            .ok_or_else(|| Error::GrammarShape {
                language: spec.tables.language.to_owned(),
                subject: "Root".to_owned(),
                detail: "missing Root rule",
            })?;
        tables.rules.push(Rule {
            id: html_rule.to_owned(),
            name: Vec::new(),
            content: Vec::new(),
            end: None,
            apply_end_last: false,
            embed: Some("text.html.basic".to_owned()),
            transitive_embed: None,
            sibling_includes: Vec::new(),
            embeds_after_own: true,
            patterns: root_patterns,
            base_patterns: None,
        });
    }
    let plan = plan_word_tables(
        spec.tables.language,
        &mut tables,
        spec.word_tables,
        expected_support,
    )?;
    Ok((grammar_scope, tables, plan))
}

/// Applies Blade's pre-flatten grammar edits (matching `blade-grammar.ts`):
/// scopes `#language` as `source.php`, rewrites `<<<BLADE` heredocs/nowdocs to
/// embed `text.html.php.blade`, and splits `support` around its end-less
/// construct.
fn preprocess_blade(grammar: &mut Value) -> Result<(), Error> {
    let obj = grammar
        .as_object_mut()
        .ok_or_else(|| Error::Shape("blade: grammar root is not an object".to_owned()))?;
    obj.insert(
        "scopeName".to_owned(),
        Value::String("source.php".to_owned()),
    );
    obj.insert("patterns".to_owned(), json!([{ "include": "#language" }]));
    let repo = obj
        .get_mut("repository")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| Error::Shape("blade: missing repository".to_owned()))?;
    rewrite_blade_heredocs(repo, "heredoc_interior")?;
    rewrite_blade_heredocs(repo, "nowdoc_interior")?;
    let support_list = repo
        .get("support")
        .and_then(|v| v.get("patterns"))
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Shape("blade: missing repository.support.patterns".to_owned()))?
        .clone();
    let construct = support_list
        .iter()
        .position(|node| node.get("begin").is_some() && node.get("end").is_none())
        .ok_or_else(|| Error::Shape("blade: missing end-less begin in support".to_owned()))?;
    let (head_slice, after_head) =
        support_list
            .split_at_checked(construct)
            .ok_or_else(|| Error::BoundsExceeded {
                context: "blade".to_owned(),
                what: "support construct index out of bounds",
                actual: construct,
                limit: support_list.len(),
            })?;
    let (construct_ref, after_construct) = after_head
        .split_first()
        .ok_or_else(|| Error::Shape("blade: missing end-less begin in support".to_owned()))?;
    let (output_ref, tail_slice) = after_construct
        .split_first()
        .ok_or_else(|| Error::Shape("blade: missing support output after construct".to_owned()))?;
    let mut construct_node = construct_ref.clone();
    construct_node
        .as_object_mut()
        .ok_or_else(|| Error::Shape("blade: support construct is not an object".to_owned()))?
        .insert("end".to_owned(), Value::String("\u{FFFF}".to_owned()));
    let head = head_slice.to_vec();
    let output = vec![output_ref.clone()];
    let tail = tail_slice.to_vec();
    repo.insert(
        "support".to_owned(),
        json!({
            "patterns": [
                { "include": "#support_head" },
                construct_node,
                { "include": "#support_output" },
                { "include": "#support_tail" },
            ]
        }),
    );
    repo.insert("support_head".to_owned(), json!({ "patterns": head }));
    repo.insert("support_output".to_owned(), json!({ "patterns": output }));
    repo.insert("support_tail".to_owned(), json!({ "patterns": tail }));
    Ok(())
}

/// Rewrites `<<<BLADE` heredoc/nowdoc rules in `repo[key]` to embed
/// `text.html.php.blade` instead of `text.html.basic`.
fn rewrite_blade_heredocs(repo: &mut Map<String, Value>, key: &str) -> Result<(), Error> {
    let patterns = repo
        .get_mut(key)
        .and_then(|v| v.get_mut("patterns"))
        .and_then(Value::as_array_mut)
        .ok_or_else(|| Error::GrammarShape {
            language: "blade".to_owned(),
            subject: key.to_owned(),
            detail: "missing repository patterns",
        })?;
    for node in patterns {
        let is_blade = node
            .get("begin")
            .and_then(Value::as_str)
            .is_some_and(|b| b.contains("(BLADE)"));
        if !is_blade {
            continue;
        }
        let inner = node
            .get_mut("patterns")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| Error::GrammarShape {
                language: "blade".to_owned(),
                subject: key.to_owned(),
                detail: "BLADE rule has no patterns",
            })?;
        let html_idx = inner
            .iter()
            .position(|p| p.get("include").and_then(Value::as_str) == Some("text.html.basic"))
            .ok_or_else(|| Error::GrammarShape {
                language: "blade".to_owned(),
                subject: key.to_owned(),
                detail: "BLADE rule has no text.html.basic",
            })?;
        inner.truncate(html_idx);
        inner.push(json!({ "include": "text.html.php.blade" }));
    }
    Ok(())
}

/// Strips the leading `{ "include": "text.html.basic" }` from Hack's top-level
/// patterns so `Root` contains Hack's own rules and `Document` embeds HTML
/// first.
fn preprocess_hack(grammar: &mut Value) -> Result<(), Error> {
    let patterns = grammar
        .get_mut("patterns")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| Error::Shape("hack: missing top-level patterns".to_owned()))?;
    if patterns
        .first()
        .and_then(|p| p.get("include"))
        .and_then(Value::as_str)
        == Some("text.html.basic")
    {
        patterns.remove(0);
    }
    Ok(())
}

/// Builds the `Rule -> End` arm expressions for a PHP-family grammar.
fn build_end_halts(
    tables: &Tables,
    spec: &PhpFamilySpec,
) -> Result<HashMap<String, String>, Error> {
    let mut map = HashMap::with_capacity(tables.rules.len());
    for rule in &tables.rules {
        let expr = if rule.embed.is_none()
            || rule.id == "Root"
            || spec.html_first == Some(rule.id.as_str())
        {
            "End::Never".to_owned()
        } else if rule.id == "SqlStringDoubleQuoted" {
            "End::DoubleSql".to_owned()
        } else if rule.id == "SqlStringSingleQuoted" {
            "End::SingleSql".to_owned()
        } else {
            let end_regex = rule
                .end
                .and_then(|idx| tables.patterns.get(idx))
                .map_or("", |p| p.regex.as_str());
            let label = heredoc_end_label(end_regex).ok_or_else(|| Error::GrammarShape {
                language: spec.tables.language.to_owned(),
                subject: rule.id.clone(),
                detail: "embedding rule end is not a label",
            })?;
            if rule.id.starts_with("HeredocInterior") {
                format!(r#"End::Heredoc(b"{label}")"#)
            } else if rule.id.starts_with("NowdocInterior") {
                format!(r#"End::Nowdoc(b"{label}")"#)
            } else {
                return Err(Error::GrammarShape {
                    language: spec.tables.language.to_owned(),
                    subject: rule.id.clone(),
                    detail: "embedding rule of unknown kind",
                });
            }
        };
        map.insert(rule.id.clone(), expr);
    }
    Ok(map)
}

/// Extracts `LABEL` from `^\s*\(([A-Z]+)\)(?:\(\?!|\\b)`.
fn heredoc_end_label(regex: &str) -> Option<&str> {
    let rest = regex.strip_prefix(r"^\s*(")?;
    let len = rest.bytes().take_while(u8::is_ascii_uppercase).count();
    if len == 0 {
        return None;
    }
    let (label, after) = rest.split_at(len);
    (after.starts_with(r")(?!") || after.starts_with(r")\b")).then_some(label)
}
