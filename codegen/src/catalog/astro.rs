//! Rust codegen for Astro
//! (`crates/nishiki-langs/src/astro/{scope,grammar}.rs`).

use std::{
    collections::{BTreeSet, HashSet},
    path::Path,
};

use nishiki::unstable::codegen::tables::Tables;
use serde_json::{Value, json};

use super::{
    component_emit::{CompEmitOpts, emit_grammar_file, emit_scope_file},
    component_ir::{CompConfig, CompWalker, Embed, Member},
    component_patterns::{self, ScopeSource, load_grammar_json},
};
use crate::{
    File,
    error::Error,
    licences::{ensure_shippable, test_data_grammars},
};

const ASTRO_EXTERNALS: &[(&str, Option<Embed>)] = &[
    (
        "source.ts",
        Some(Embed {
            lang: "TypeScript",
            feature: "lang-typescript",
            entry: None,
        }),
    ),
    (
        "source.tsx",
        Some(Embed {
            lang: "Tsx",
            feature: "lang-tsx",
            entry: None,
        }),
    ),
    (
        "source.tsx#object-literal",
        Some(Embed {
            lang: "Tsx",
            feature: "lang-tsx",
            entry: Some("start_object_literal"),
        }),
    ),
    (
        "source.tsx#template-body",
        Some(Embed {
            lang: "Tsx",
            feature: "lang-tsx",
            entry: Some("start_template"),
        }),
    ),
    (
        "source.js",
        Some(Embed {
            lang: "JavaScript",
            feature: "lang-javascript",
            entry: None,
        }),
    ),
    (
        "source.json",
        Some(Embed {
            lang: "Json",
            feature: "lang-json",
            entry: None,
        }),
    ),
    (
        "source.css",
        Some(Embed {
            lang: "Css",
            feature: "lang-css",
            entry: None,
        }),
    ),
    (
        "source.css.postcss",
        Some(Embed {
            lang: "PostCss",
            feature: "lang-postcss",
            entry: None,
        }),
    ),
    (
        "source.css.less",
        Some(Embed {
            lang: "Less",
            feature: "lang-less",
            entry: None,
        }),
    ),
    (
        "source.css.scss",
        Some(Embed {
            lang: "Scss",
            feature: "lang-scss",
            entry: None,
        }),
    ),
    (
        "source.sass",
        Some(Embed {
            lang: "Sass",
            feature: "lang-sass",
            entry: None,
        }),
    ),
    ("source.stylus", None),
];

const ASTRO_RENAMES: &[(&str, &str)] = &[
    ("TagsLangAt0", "TagsLangScript"),
    ("TagsLangAt1", "TagsLangStyle"),
    ("TagsLangModesAt0", "LangJson"),
    ("TagsLangModesAt1", "LangModule"),
    ("TagsLangModesAt2", "LangNamed"),
    ("AttributesEventsAt0", "EventEquals"),
    ("EventEqualsAt2", "EventScript"),
    ("EventScriptAt0", "EventScriptBare"),
    ("EventScriptAt1", "EventScriptDouble"),
    ("EventScriptDoubleAt0", "EventScriptDoubleRun"),
    ("EventScriptDoubleAt1", "EventScriptDoubleLineComment"),
    ("EventScriptDoubleAt2", "EventScriptDoubleBlockComment"),
    ("EventScriptAt2", "EventScriptSingle"),
    ("EventScriptSingleAt0", "EventScriptSingleRun"),
    ("EventScriptSingleAt1", "EventScriptSingleLineComment"),
    ("EventScriptSingleAt2", "EventScriptSingleBlockComment"),
    ("AttributesKeyvalueAt0", "KeyvalueEquals"),
    ("AttributesValueAt1", "ValueUnquoted"),
    ("AttributesValueAt2", "ValueQuoted"),
    ("EntitiesAt0", "EntityNamed"),
    ("EntitiesAt1", "EntityDecimal"),
    ("EntitiesAt2", "EntityHexadecimal"),
    ("EntitiesAt3", "EntityAmbiguous"),
    ("TagsNameAt0", "TagNameComponent"),
    ("TagsNameAt1", "TagNameCustom"),
    ("TagsNameAt2", "TagNamePlain"),
    ("CommentsAt0", "CommentsInvalid"),
    ("TextAt0", "Text"),
    ("NestedScriptStartAt0", "ScriptStartInBody"),
    ("NestedStyleStartAt0", "StyleStartInBody"),
];

const ASTRO_DEFERRED: &[(&str, &str)] = &[("source.js", "NestedJavaScript")];

const ASTRO_NESTED_RENAMES: &[(&str, &str)] = &[
    ("NestedAttributesEventsGroup0", "NestedAttributeName"),
    ("NestedTagsLangScriptGroup0", "NestedScriptStart"),
    ("NestedTagsLangStyleGroup0", "NestedStyleStart"),
];

/// Generates `astro/scope.rs` and `astro/grammar.rs`.
pub(super) fn files(root: &Path) -> Result<Vec<File>, Error> {
    let grammar = prepare_astro_json(root)?;
    let (walker, hides, yields) = build_astro(&grammar)?;
    let opts = CompEmitOpts {
        generator: "codegen/src/catalog/astro.rs",
        grammar: "astro",
        engine: "Astro",
        table: "ASTRO",
        keyed_scope_table: false,
        scope_source: ScopeSource::Dynamic,
        entry_feature: "lang-tsx",
        has_while: false,
        hides_fn_name: "hides_bodies",
        hides_fn_doc: "Whether a rule's own `source` scope hides the bodies' injections.",
        hides_rules: &hides,
        yields_to_bodies: Some(&yields),
    };
    let scope_text = emit_scope_file(&walker, &opts)?;
    let grammar_text = emit_grammar_file(&walker, &opts)?;
    Ok(vec![
        File {
            path: "crates/nishiki-langs/src/astro/scope.rs".to_owned(),
            text: scope_text,
        },
        File {
            path: "crates/nishiki-langs/src/astro/grammar.rs".to_owned(),
            text: grammar_text,
        },
    ])
}

/// Flattened Astro pattern tables for `blank_runs` and `starts` checks.
pub(super) fn tables(root: &Path) -> Result<Tables, Error> {
    let grammar = prepare_astro_json(root)?;
    let (walker, _, _) = build_astro(&grammar)?;
    Ok(walker.to_pattern_tables())
}

fn prepare_astro_json(root: &Path) -> Result<Value, Error> {
    let test_only = test_data_grammars(root)?;
    ensure_shippable(&test_only, "astro")?;
    ensure_shippable(&test_only, "html")?;
    let mut grammar = load_grammar_json(root, "astro")?;
    let html = load_grammar_json(root, "html")?;
    let html_repo = html
        .get("repository")
        .and_then(Value::as_object)
        .ok_or_else(|| Error::Shape("astro: html missing repository".to_owned()))?;
    let repo = grammar
        .get_mut("repository")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| Error::Shape("astro: missing repository".to_owned()))?;

    edit_events_and_entities(repo, html_repo)?;
    edit_tags_lang(repo)?;
    edit_attribute_literal(repo)?;
    Ok(grammar)
}

fn edit_events_and_entities(
    repo: &mut serde_json::Map<String, Value>,
    html_repo: &serde_json::Map<String, Value>,
) -> Result<(), Error> {
    verify_events_rule(repo, html_repo)?;
    rewrite_entities_rule(repo, html_repo)
}

fn verify_events_rule(
    repo: &serde_json::Map<String, Value>,
    html_repo: &serde_json::Map<String, Value>,
) -> Result<(), Error> {
    let events = repo
        .get("attributes-events")
        .and_then(|v| v.get("begin"))
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Shape("astro: missing attributes-events.begin".to_owned()))?;
    let html_events = html_repo
        .get("attribute")
        .and_then(|v| v.get("patterns"))
        .and_then(Value::as_array)
        .and_then(|a| a.get(2))
        .and_then(|v| v.get("begin"))
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Shape("astro: missing html attribute[2].begin".to_owned()))?;
    let html_body = html_events
        .rfind("(?!")
        .and_then(|pos| html_events.get(..pos))
        .ok_or_else(|| Error::Shape("astro: html events missing lookahead".to_owned()))?;
    if events != format!(r"({html_body})(?![-:\\w])") {
        return Err(Error::Shape(
            "astro: attributes-events no longer matches html events".to_owned(),
        ));
    }
    Ok(())
}

fn rewrite_entities_rule(
    repo: &mut serde_json::Map<String, Value>,
    html_repo: &serde_json::Map<String, Value>,
) -> Result<(), Error> {
    let html_entity_match = html_repo
        .get("entities")
        .and_then(|v| v.get("patterns"))
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|v| v.get("match"))
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Shape("astro: missing html entities[0].match".to_owned()))?;
    let entity = repo
        .get_mut("entities")
        .and_then(|v| v.get_mut("patterns"))
        .and_then(Value::as_array_mut)
        .and_then(|a| a.first_mut())
        .and_then(Value::as_object_mut)
        .ok_or_else(|| Error::Shape("astro: missing entities[0]".to_owned()))?;
    let entity_match = entity
        .get("match")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Shape("astro: missing entities[0].match".to_owned()))?;
    if entity_match != html_entity_match {
        return Err(Error::Shape(
            "astro: entities no longer matches html entities".to_owned(),
        ));
    }
    let head = "(&)(?=[A-Za-z])(";
    let tail = ")(;)";
    let body = entity_match
        .strip_prefix(head)
        .and_then(|r| r.strip_suffix(tail))
        .ok_or_else(|| Error::Shape("astro: entity regex changed shape".to_owned()))?;
    let (rewritten_body, inner_groups) = make_non_capturing(body);
    let cap1 = entity
        .get("captures")
        .and_then(|c| c.get("1"))
        .cloned()
        .ok_or_else(|| Error::Shape("astro: entity missing capture 1".to_owned()))?;
    let cap912 = entity
        .get("captures")
        .and_then(|c| c.get("912"))
        .cloned()
        .ok_or_else(|| Error::Shape("astro: entity missing capture 912".to_owned()))?;
    if inner_groups + 3 != 912 {
        return Err(Error::Shape(
            "astro: entity semicolon is no longer group 912".to_owned(),
        ));
    }
    entity.insert(
        "match".to_owned(),
        json!(format!("{head}{rewritten_body}{tail}")),
    );
    entity.insert("captures".to_owned(), json!({ "1": cap1, "3": cap912 }));
    Ok(())
}

fn make_non_capturing(body: &str) -> (String, usize) {
    let bytes = body.as_bytes();
    let mut out = String::with_capacity(body.len() + 2048);
    let mut count = 0_usize;
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if b == b'(' && bytes.get(i + 1) != Some(&b'?') {
            out.push_str("(?:");
            count += 1;
        } else {
            out.push(char::from(b));
        }
        i += 1;
    }
    (out, count)
}

fn edit_tags_lang(repo: &mut serde_json::Map<String, Value>) -> Result<(), Error> {
    let tags_lang = repo
        .get("tags-lang")
        .cloned()
        .ok_or_else(|| Error::Shape("astro: missing tags-lang".to_owned()))?;
    let expected_begin = format!("{}{}", "<(s(?:c", "ript|tyle))");
    if tags_lang.get("begin").and_then(Value::as_str) != Some(expected_begin.as_str())
        || tags_lang.get("end").and_then(Value::as_str) != Some(r"</\1\s*>|/>")
        || tags_lang.get("name").and_then(Value::as_str)
            != Some("meta.scope.tag.$1.astro meta.$1.astro")
    {
        return Err(Error::Shape("astro: tags-lang changed shape".to_owned()));
    }
    let start_pats = tags_lang
        .get("beginCaptures")
        .and_then(|c| c.get("0"))
        .and_then(|c| c.get("patterns"))
        .and_then(Value::as_array);
    let ok_start = start_pats.is_some_and(|a| {
        a.len() == 1
            && a.first()
                .and_then(|v| v.get("include"))
                .and_then(Value::as_str)
                == Some("#tags-start-node")
    });
    if !ok_start {
        return Err(Error::Shape(
            "astro: tags-lang beginCaptures changed shape".to_owned(),
        ));
    }
    let inner_patterns = tags_lang
        .get("patterns")
        .cloned()
        .ok_or_else(|| Error::Shape("astro: tags-lang missing patterns".to_owned()))?;
    repo.insert(
        "tags-lang-modes".to_owned(),
        json!({ "patterns": inner_patterns }),
    );
    let mut script = tags_lang.clone();
    let js_rel = "meta.embedded.block.astro source.js keyword.operator.relational.js";
    let js_var = "meta.embedded.block.astro source.js variable.other.readwrite.js";
    if let Some(obj) = script.as_object_mut() {
        obj.insert("begin".to_owned(), json!("<(script)"));
        obj.insert("end".to_owned(), json!(r"</script\s*>|/>"));
        obj.insert(
            "name".to_owned(),
            json!("meta.scope.tag.script.astro meta.script.astro"),
        );
        obj.insert(
            "patterns".to_owned(),
            json!([{ "include": "#tags-lang-modes" }]),
        );
        obj.insert(
            "beginCaptures".to_owned(),
            json!({
                "0": {
                    "patterns": [
                        {
                            "match": "(?<=>)(<)(script)",
                            "captures": {
                                "1": { "name": js_rel },
                                "2": { "name": js_var },
                            }
                        },
                        { "include": "#tags-start-node" }
                    ]
                }
            }),
        );
    }
    let mut style = tags_lang;
    if let Some(obj) = style.as_object_mut() {
        obj.insert("begin".to_owned(), json!("<(style)"));
        obj.insert("end".to_owned(), json!(r"</style\s*>|/>"));
        obj.insert(
            "name".to_owned(),
            json!("meta.scope.tag.style.astro meta.style.astro"),
        );
        obj.insert(
            "patterns".to_owned(),
            json!([{ "include": "#tags-lang-modes" }]),
        );
        obj.insert(
            "beginCaptures".to_owned(),
            json!({
                "0": {
                    "patterns": [
                        { "match": "(?<=>)<style", "name": "meta.embedded.block.astro source.css" },
                        { "include": "#tags-start-node" }
                    ]
                }
            }),
        );
    }
    repo.insert(
        "tags-lang".to_owned(),
        json!({ "patterns": [script, style] }),
    );
    Ok(())
}

fn edit_attribute_literal(repo: &mut serde_json::Map<String, Value>) -> Result<(), Error> {
    let literal = repo
        .get_mut("attribute-literal")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| Error::Shape("astro: missing attribute-literal".to_owned()))?;
    let includes: Vec<&str> = literal
        .get("patterns")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Shape("astro: attribute-literal missing patterns".to_owned()))?
        .iter()
        .filter_map(|p| p.get("include").and_then(Value::as_str))
        .collect();
    if literal.get("begin").and_then(Value::as_str) != Some("(`)")
        || literal.get("end").and_then(Value::as_str) != Some(r"\1")
        || includes
            != [
                "source.tsx#template-substitution-element",
                "source.tsx#string-character-escape",
            ]
    {
        return Err(Error::Shape(
            "astro: attribute-literal changed shape".to_owned(),
        ));
    }
    literal.insert("end".to_owned(), json!("`"));
    literal.insert(
        "patterns".to_owned(),
        json!([{ "include": "source.tsx#template-body" }]),
    );
    Ok(())
}

fn register_astro_bodies(
    walker: &mut CompWalker<'_>,
    injections: &serde_json::Map<String, Value>,
) -> Result<(Vec<String>, HashSet<String>), Error> {
    let mut body_ids: Vec<String> = Vec::new();
    let mut body_set: HashSet<String> = HashSet::new();
    for (selector, injection) in injections {
        let forms = injection
            .get("patterns")
            .and_then(Value::as_array)
            .ok_or_else(|| Error::GrammarShape {
                language: "astro".to_owned(),
                subject: selector.clone(),
                detail: "missing patterns",
            })?;
        let [node] = forms.as_slice() else {
            return Err(Error::GrammarShape {
                language: "astro".to_owned(),
                subject: selector.clone(),
                detail: "more than one form",
            });
        };
        let inc =
            component_patterns::first_pattern_include(node).ok_or_else(|| Error::GrammarShape {
                language: "astro".to_owned(),
                subject: selector.clone(),
                detail: "missing include",
            })?;
        let &(_, maybe) = ASTRO_EXTERNALS
            .iter()
            .find(|&&(k, _)| k == inc)
            .ok_or_else(|| Error::GrammarShape {
                language: "astro".to_owned(),
                subject: inc.to_owned(),
                detail: "unknown include",
            })?;
        let Some(embed) = maybe else {
            continue;
        };
        let id = format!("Body{}", embed.lang);
        if body_set.insert(id.clone()) {
            body_ids.push(id.clone());
        }
        walker.register(node, &id)?;
    }
    Ok((body_ids, body_set))
}

fn build_astro(
    grammar: &Value,
) -> Result<(CompWalker<'_>, HashSet<String>, HashSet<String>), Error> {
    let scope_name = grammar
        .get("scopeName")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Shape("astro: missing scopeName".to_owned()))?
        .to_owned();
    let repo = grammar
        .get("repository")
        .and_then(Value::as_object)
        .ok_or_else(|| Error::Shape("astro: missing repository".to_owned()))?;
    let injections = grammar
        .get("injections")
        .and_then(Value::as_object)
        .ok_or_else(|| Error::Shape("astro: missing injections".to_owned()))?;
    let root_pats = grammar
        .get("patterns")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Shape("astro: missing patterns".to_owned()))?;
    let mut walker = CompWalker::new(
        CompConfig {
            language: "astro",
            suffix: "astro",
            allow_match_dynamic: true,
            externals: ASTRO_EXTERNALS,
            entry_rules: &[],
            renames: ASTRO_RENAMES,
            deferred_nested: ASTRO_DEFERRED,
            nested_renames: ASTRO_NESTED_RENAMES,
        },
        &scope_name,
        repo,
    );
    let (body_ids, body_set) = register_astro_bodies(&mut walker, injections)?;
    let root_members = walker.flatten_list(root_pats, "Root")?;
    let mut root_ids = Vec::with_capacity(root_members.len());
    for member in root_members {
        match member {
            Member::Pattern(pid) => root_ids.push(pid),
            Member::Embed(_) => {
                return Err(Error::Shape("astro: root embeds a grammar".to_owned()));
            }
        }
    }
    let root_slot = walker.push_bare_rule("Root");
    if let Some(root_rule) = walker.rules.get_mut(root_slot) {
        root_rule.patterns = root_ids;
    }

    let hides: HashSet<String> = walker
        .rules
        .iter()
        .filter(|r| r.raw_names.iter().any(|n| n.starts_with("source.")))
        .map(|r| r.id.clone())
        .collect();
    let mut inside: BTreeSet<String> = BTreeSet::new();
    let mut queue = vec!["TagsLangScript".to_owned(), "TagsLangStyle".to_owned()];
    while let Some(id) = queue.pop() {
        if !inside.insert(id.clone()) {
            continue;
        }
        let &slot = walker
            .rule_index
            .get(&id)
            .ok_or_else(|| Error::GrammarShape {
                language: "astro".to_owned(),
                subject: id.clone(),
                detail: "missing rule",
            })?;
        if hides.contains(&id) {
            continue;
        }
        queue.extend(walker.begin_targets(slot));
    }
    let mut yields: HashSet<String> = HashSet::new();
    for id in &inside {
        if body_set.contains(id) || hides.contains(id) {
            continue;
        }
        let Some(&slot) = walker.rule_index.get(id) else {
            continue;
        };
        let Some(rule) = walker.rules.get_mut(slot) else {
            continue;
        };
        if rule.embed.is_some() && id != "AttributeLiteral" {
            return Err(Error::GrammarShape {
                language: "astro".to_owned(),
                subject: id.clone(),
                detail: "unexpected embedding rule inside language tag",
            });
        }
        let mut combined = body_ids.clone();
        combined.extend(rule.patterns.iter().cloned());
        rule.patterns = combined;
        if let Some(end_id) = &rule.end {
            yields.insert(end_id.clone());
        }
    }
    Ok((walker, hides, yields))
}
