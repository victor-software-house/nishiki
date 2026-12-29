//! Rust codegen for Svelte
//! (`crates/nishiki-langs/src/svelte/{scope,grammar}.rs`).

use std::{
    collections::{BTreeSet, HashSet},
    path::Path,
};

use nishiki::unstable::codegen::tables::Tables;
use serde_json::{Value, json};

use super::{
    component_emit::{CompEmitOpts, emit_grammar_file, emit_scope_file},
    component_ir::{
        CompAct, CompConfig, CompPattern, CompRule, CompScope, CompWalker, Embed, Member,
    },
    component_patterns::{self, ScopeSource, load_grammar_json},
};
use crate::{
    File,
    error::Error,
    licences::{ensure_shippable, test_data_grammars},
};

const SVELTE_EXTERNALS: &[(&str, Option<Embed>)] = &[
    (
        "source.ts",
        Some(Embed {
            lang: "TypeScript",
            feature: "lang-typescript",
            entry: None,
        }),
    ),
    (
        "source.ts#object-literal",
        Some(Embed {
            lang: "TypeScript",
            feature: "lang-typescript",
            entry: Some("start_object_literal"),
        }),
    ),
    (
        "source.ts#object-binding-pattern",
        Some(Embed {
            lang: "TypeScript",
            feature: "lang-typescript",
            entry: Some("start_object_binding"),
        }),
    ),
    (
        "source.ts#object-binding-pattern-const",
        Some(Embed {
            lang: "TypeScript",
            feature: "lang-typescript",
            entry: Some("start_object_binding_const"),
        }),
    ),
    (
        "source.ts#array-binding-pattern",
        Some(Embed {
            lang: "TypeScript",
            feature: "lang-typescript",
            entry: Some("start_array_binding"),
        }),
    ),
    (
        "source.ts#array-binding-pattern-const",
        Some(Embed {
            lang: "TypeScript",
            feature: "lang-typescript",
            entry: Some("start_array_binding_const"),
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
        "source.coffee",
        Some(Embed {
            lang: "CoffeeScript",
            feature: "lang-coffee",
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
    ("text.pug", None),
    (
        "text.html.markdown",
        Some(Embed {
            lang: "Markdown",
            feature: "lang-markdown",
            entry: None,
        }),
    ),
];

const SVELTE_ENTRY_RULES: &[(&str, Embed)] = &[(
    "type-parameters",
    Embed {
        lang: "TypeScript",
        feature: "lang-typescript",
        entry: Some("start_type_parameters"),
    },
)];

const SVELTE_RENAMES: &[(&str, &str)] = &[
    ("AttributesGenericsAt0", "GenericsDoubleQuoted"),
    ("AttributesGenericsAt1", "GenericsSingleQuoted"),
];

const SVELTE_DEFERRED: &[(&str, &str)] = &[
    ("source.ts", "NestedTypeScript"),
    ("text.html.markdown", "NestedMarkdown"),
];

/// Generates `svelte/scope.rs` and `svelte/grammar.rs`.
pub(super) fn files(root: &Path) -> Result<Vec<File>, Error> {
    let grammar = prepare_svelte_json(root)?;
    let (walker, hides) = build_svelte(&grammar)?;
    let opts = CompEmitOpts {
        generator: "codegen/src/catalog/svelte.rs",
        grammar: "svelte",
        engine: "Svelte",
        table: "SVELTE",
        keyed_scope_table: true,
        scope_source: ScopeSource::Fixed,
        entry_feature: "lang-typescript",
        has_while: true,
        hides_fn_name: "hides_template",
        hides_fn_doc: "Whether the rule's own scopes keep the template body injection out.",
        hides_rules: &hides,
        yields_to_bodies: None,
    };
    let scope_text = emit_scope_file(&walker, &opts)?;
    let grammar_text = emit_grammar_file(&walker, &opts)?;
    Ok(vec![
        File {
            path: "crates/nishiki-langs/src/svelte/scope.rs".to_owned(),
            text: scope_text,
        },
        File {
            path: "crates/nishiki-langs/src/svelte/grammar.rs".to_owned(),
            text: grammar_text,
        },
    ])
}

/// Flattened Svelte pattern tables for `blank_runs` and `starts` checks.
pub(super) fn tables(root: &Path) -> Result<Tables, Error> {
    let grammar = prepare_svelte_json(root)?;
    let (walker, _) = build_svelte(&grammar)?;
    Ok(walker.to_pattern_tables())
}

fn prepare_svelte_json(root: &Path) -> Result<Value, Error> {
    let test_only = test_data_grammars(root)?;
    ensure_shippable(&test_only, "svelte")?;
    let mut grammar = load_grammar_json(root, "svelte")?;
    let repo = grammar
        .get_mut("repository")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| Error::Shape("svelte: missing repository".to_owned()))?;
    let generics = repo
        .get("attributes-generics")
        .cloned()
        .ok_or_else(|| Error::Shape("svelte: missing attributes-generics".to_owned()))?;
    if generics.get("begin").and_then(Value::as_str) != Some(r#"(generics)(=)(["'])"#)
        || generics.get("end").and_then(Value::as_str) != Some(r"(\3)")
    {
        return Err(Error::Shape(
            "svelte: attributes-generics changed shape".to_owned(),
        ));
    }
    let mut double = generics.clone();
    if let Some(obj) = double.as_object_mut() {
        obj.insert("begin".to_owned(), json!(r#"(generics)(=)(")"#));
        obj.insert("end".to_owned(), json!(r#"(")"#));
    }
    let mut single = generics;
    if let Some(obj) = single.as_object_mut() {
        obj.insert("begin".to_owned(), json!(r"(generics)(=)(')"));
        obj.insert("end".to_owned(), json!(r"(')"));
    }
    repo.insert(
        "attributes-generics".to_owned(),
        json!({ "patterns": [double, single] }),
    );
    Ok(grammar)
}

fn register_svelte_bodies(
    walker: &mut CompWalker<'_>,
    injections: &serde_json::Map<String, Value>,
) -> Result<HashSet<String>, Error> {
    let mut bodies: HashSet<String> = HashSet::new();
    for (selector, injection) in injections {
        if selector == "L:(source.ts, source.js, source.coffee)" {
            continue;
        }
        let forms = injection
            .get("patterns")
            .and_then(Value::as_array)
            .ok_or_else(|| Error::GrammarShape {
                language: "svelte".to_owned(),
                subject: selector.clone(),
                detail: "missing patterns",
            })?;
        for node in forms {
            let inc = component_patterns::first_pattern_include(node).ok_or_else(|| {
                Error::GrammarShape {
                    language: "svelte".to_owned(),
                    subject: selector.clone(),
                    detail: "missing include",
                }
            })?;
            let lang = if inc.starts_with('#') {
                "Template"
            } else {
                let maybe = SVELTE_EXTERNALS
                    .iter()
                    .find(|&&(k, _)| k == inc)
                    .map(|&(_, e)| e)
                    .ok_or_else(|| Error::GrammarShape {
                        language: "svelte".to_owned(),
                        subject: inc.to_owned(),
                        detail: "unknown body include",
                    })?;
                let Some(embed) = maybe else {
                    continue;
                };
                embed.lang
            };
            let form = if node.get("while").is_some() {
                "Block"
            } else if forms.len() > 1 {
                "Line"
            } else {
                ""
            };
            let id = format!("Body{lang}{form}");
            bodies.insert(id.clone());
            walker.register(node, &id)?;
        }
    }
    Ok(bodies)
}

fn build_svelte(grammar: &Value) -> Result<(CompWalker<'_>, HashSet<String>), Error> {
    let scope_name = grammar
        .get("scopeName")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Shape("svelte: missing scopeName".to_owned()))?
        .to_owned();
    let repo = grammar
        .get("repository")
        .and_then(Value::as_object)
        .ok_or_else(|| Error::Shape("svelte: missing repository".to_owned()))?;
    let injections = grammar
        .get("injections")
        .and_then(Value::as_object)
        .ok_or_else(|| Error::Shape("svelte: missing injections".to_owned()))?;
    let root_pats = grammar
        .get("patterns")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Shape("svelte: missing patterns".to_owned()))?;
    let mut walker = CompWalker::new(
        CompConfig {
            language: "svelte",
            suffix: "svelte",
            allow_match_dynamic: false,
            externals: SVELTE_EXTERNALS,
            entry_rules: SVELTE_ENTRY_RULES,
            renames: SVELTE_RENAMES,
            deferred_nested: SVELTE_DEFERRED,
            nested_renames: &[],
        },
        &scope_name,
        repo,
    );
    let bodies = register_svelte_bodies(&mut walker, injections)?;
    let root_members = walker.flatten_list(root_pats, "Root")?;
    let mut root_ids = Vec::with_capacity(root_members.len());
    for member in root_members {
        match member {
            Member::Pattern(pid) => root_ids.push(pid),
            Member::Embed(_) => {
                return Err(Error::Shape("svelte: root embeds a grammar".to_owned()));
            }
        }
    }
    let root_slot = walker.push_bare_rule("Root");
    if let Some(root_rule) = walker.rules.get_mut(root_slot) {
        root_rule.patterns = root_ids;
    }

    let deferred_ids: HashSet<&str> = SVELTE_DEFERRED.iter().map(|&(_, v)| v).collect();
    let tag_rules = collect_svelte_tag_rules(&walker, &bodies, &deferred_ids)?;
    walker.push_pattern(CompPattern {
        id: "Body".to_owned(),
        regex: "(?<=>)".to_owned(),
        act: CompAct::Begin("BodyJavaScript".to_owned()),
        captures: Vec::new(),
        nested: Vec::new(),
    });
    for id in &tag_rules {
        if let Some(&slot) = walker.rule_index.get(id)
            && let Some(rule) = walker.rules.get_mut(slot)
        {
            rule.patterns.insert(0, "Body".to_owned());
            rule.injected += 1;
        }
    }
    let hides_template_set: HashSet<String> = walker
        .rules
        .iter()
        .filter(|r| hides_template(&walker, r))
        .map(|r| r.id.clone())
        .collect();
    for rule in &mut walker.rules {
        if rule.id == "Root"
            || rule.embed.is_some()
            || deferred_ids.contains(rule.id.as_str())
            || rule.patterns.iter().any(|p| p == "BodyTemplate")
            || tag_rules.contains(&rule.id)
            || hides_template_set.contains(&rule.id)
        {
            continue;
        }
        rule.patterns.insert(0, "BodyTemplate".to_owned());
        rule.injected += 1;
    }
    Ok((walker, hides_template_set))
}

fn collect_svelte_tag_rules(
    walker: &CompWalker<'_>,
    bodies: &HashSet<String>,
    deferred_ids: &HashSet<&str>,
) -> Result<BTreeSet<String>, Error> {
    let mut tag_rules: BTreeSet<String> = BTreeSet::new();
    let mut queue = vec!["TagsLang".to_owned()];
    while let Some(id) = queue.pop() {
        if tag_rules.contains(&id) || bodies.contains(&id) || deferred_ids.contains(id.as_str()) {
            continue;
        }
        let &slot = walker
            .rule_index
            .get(&id)
            .ok_or_else(|| Error::GrammarShape {
                language: "svelte".to_owned(),
                subject: id.clone(),
                detail: "missing rule",
            })?;
        let rule = walker
            .rules
            .get(slot)
            .ok_or_else(|| Error::BoundsExceeded {
                context: "svelte".to_owned(),
                what: "rule slot out of bounds",
                actual: slot,
                limit: walker.rules.len(),
            })?;
        if rule.embed.is_some() || hides_bodies(walker, rule) {
            continue;
        }
        tag_rules.insert(id);
        queue.extend(walker.begin_targets(slot));
    }
    Ok(tag_rules)
}

fn own_scope_names<'a>(walker: &'a CompWalker<'_>, rule: &'a CompRule) -> Vec<&'a str> {
    let mut out = Vec::new();
    for s in rule.name.iter().chain(&rule.content).chain(
        rule.dynamic
            .iter()
            .flat_map(|d| d.before.iter().chain(&d.after)),
    ) {
        if let CompScope::Fixed(ident) = s
            && let Some(raw) = walker.scopes.get(ident)
        {
            out.push(raw.as_str());
        }
    }
    if let Some(d) = &rule.dynamic {
        out.push(d.prefix.as_str());
    }
    out
}

fn hides_bodies(walker: &CompWalker<'_>, rule: &CompRule) -> bool {
    own_scope_names(walker, rule)
        .iter()
        .any(|s| s.starts_with("source."))
}

fn hides_template(walker: &CompWalker<'_>, rule: &CompRule) -> bool {
    own_scope_names(walker, rule)
        .iter()
        .any(|s| s.starts_with("source.") || s.starts_with("meta.lang"))
}
