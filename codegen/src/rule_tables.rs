//! Writes `scope.rs` and `grammar.rs` for rule-engine languages migrated from
//! `oracle/<language>-grammar.ts` to Rust codegen.

use std::path::Path;

use nishiki::unstable::codegen::emit::{
    EmbedSpec, EmitSpec, NestedKind, RuleLint, RuleOrder, ScopeNaming, grammar_file, scope_file,
};
use nishiki::unstable::codegen::flatten::flatten;
use nishiki::unstable::codegen::starts::BackrefStart;
use nishiki::unstable::codegen::tables::{External, RuleTables, Tables};

use crate::error::Error;
use crate::licences::{ensure_shippable, test_data_grammars};
use crate::source::Source;
use crate::{File, languages};

/// Generator header recorded in every Rust-emitted `scope.rs` and `grammar.rs`.
const GENERATOR: &str = "codegen/src/rule_tables.rs";

/// Attribute guarding `Pattern::ALL` when the matcher probe uses JSON.
const JSON_PROBE_CFG: &str = "#[cfg(all(test, feature = \"json\"))]";

/// Embedded languages handled by Lua (`ffi.cdef`).
const LUA_EMBEDS: &[EmbedSpec] = &[EmbedSpec {
    scope: "source.c",
    engine: "C",
    feature: "lang-c",
    require_sibling: None,
}];

/// Embedded languages handled by Ruby heredocs.
const RUBY_EMBEDS: &[EmbedSpec] = &[
    EmbedSpec {
        scope: "source.sql",
        engine: "Sql",
        feature: "lang-sql",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.graphql",
        engine: "GraphQl",
        feature: "lang-graphql",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.css",
        engine: "Css",
        feature: "lang-css",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.shell",
        engine: "Shell",
        feature: "lang-shell",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.c",
        engine: "C",
        feature: "lang-c",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.js",
        engine: "JavaScript",
        feature: "lang-javascript",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.cpp",
        engine: "Cpp",
        feature: "lang-cpp",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.lua",
        engine: "Lua",
        feature: "lang-lua",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "text.html.basic",
        engine: "Html",
        feature: "lang-html",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "text.xml",
        engine: "Xml",
        feature: "lang-xml",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "text.haml",
        engine: "Haml",
        feature: "lang-haml",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.yaml",
        engine: "Yaml",
        feature: "lang-yaml",
        require_sibling: Some("#interpolated_ruby"),
    },
];

/// One migrated language whose `scope.rs` and `grammar.rs` codegen writes.
#[derive(Clone, Copy)]
struct Shipped {
    /// Table-flattening description.
    tables: RuleTables,
    /// File-emission metadata.
    emit: EmitSpec,
}

/// Languages whose `scope.rs` and `grammar.rs` codegen writes directly.
const SHIPPED: &[Shipped] = &[
    Shipped {
        tables: languages::go::GO,
        emit: EmitSpec {
            language: "go",
            grammar: "go",
            engine: "Go",
            table: "GO",
            suffix: "go",
            root_scope: "Source",
            scope_naming: ScopeNaming::Plain,
            rule_order: RuleOrder::RootLast,
            rule_lint: RuleLint::None,
            carried_state: false,
            while_rules: false,
            pattern_all: None,
            one_blank: false,
            nested: NestedKind::RuleAlias,
            embeds: &[],
            backref_start: BackrefStart::Quote,
            generator: GENERATOR,
        },
    },
    Shipped {
        tables: languages::jinja::JINJA,
        emit: EmitSpec {
            language: "jinja",
            grammar: "jinja",
            engine: "Jinja",
            table: "JINJA",
            suffix: "jinja",
            root_scope: "Source",
            scope_naming: ScopeNaming::Plain,
            rule_order: RuleOrder::RootFirst,
            rule_lint: RuleLint::None,
            carried_state: true,
            while_rules: false,
            pattern_all: Some(JSON_PROBE_CFG),
            one_blank: false,
            nested: NestedKind::None,
            embeds: &[],
            backref_start: BackrefStart::Any,
            generator: GENERATOR,
        },
    },
    Shipped {
        tables: languages::less::LESS,
        emit: EmitSpec {
            language: "less",
            grammar: "less",
            engine: "Less",
            table: "LESS",
            suffix: "less",
            root_scope: "SourceCss",
            scope_naming: ScopeNaming::Plain,
            rule_order: RuleOrder::RootLast,
            rule_lint: RuleLint::ExpectEnumVariantNames,
            carried_state: false,
            while_rules: false,
            pattern_all: None,
            one_blank: false,
            nested: NestedKind::Rule,
            embeds: &[],
            backref_start: BackrefStart::Quote,
            generator: GENERATOR,
        },
    },
    Shipped {
        tables: languages::lua::LUA,
        emit: EmitSpec {
            language: "lua",
            grammar: "lua",
            engine: "Lua",
            table: "LUA",
            suffix: "lua",
            root_scope: "Source",
            scope_naming: ScopeNaming::Plain,
            rule_order: RuleOrder::RootLast,
            rule_lint: RuleLint::None,
            carried_state: true,
            while_rules: false,
            pattern_all: Some("#[cfg(test)]"),
            one_blank: false,
            nested: NestedKind::None,
            embeds: LUA_EMBEDS,
            backref_start: BackrefStart::Any,
            generator: GENERATOR,
        },
    },
    Shipped {
        tables: languages::powershell::POWERSHELL,
        emit: EmitSpec {
            language: "powershell",
            grammar: "powershell",
            engine: "PowerShell",
            table: "POWERSHELL",
            suffix: "powershell",
            root_scope: "Source",
            scope_naming: ScopeNaming::BareSuffix,
            rule_order: RuleOrder::RootFirst,
            rule_lint: RuleLint::None,
            carried_state: false,
            while_rules: false,
            pattern_all: None,
            one_blank: false,
            nested: NestedKind::EmptyEnum,
            embeds: &[],
            backref_start: BackrefStart::Quote,
            generator: GENERATOR,
        },
    },
    Shipped {
        tables: languages::proto::PROTO,
        emit: EmitSpec {
            language: "proto",
            grammar: "proto",
            engine: "Proto",
            table: "PROTO",
            suffix: "proto",
            root_scope: "Source",
            scope_naming: ScopeNaming::Plain,
            rule_order: RuleOrder::RootLast,
            rule_lint: RuleLint::None,
            carried_state: true,
            while_rules: false,
            pattern_all: Some("#[cfg(test)]"),
            one_blank: false,
            nested: NestedKind::None,
            embeds: &[],
            backref_start: BackrefStart::Any,
            generator: GENERATOR,
        },
    },
    Shipped {
        tables: languages::r::R,
        emit: EmitSpec {
            language: "r",
            grammar: "r",
            engine: "R",
            table: "R",
            suffix: "r",
            root_scope: "Source",
            scope_naming: ScopeNaming::BareSuffix,
            rule_order: RuleOrder::RootFirst,
            rule_lint: RuleLint::None,
            carried_state: true,
            while_rules: false,
            pattern_all: Some(JSON_PROBE_CFG),
            one_blank: false,
            nested: NestedKind::Rule,
            embeds: &[],
            backref_start: BackrefStart::Any,
            generator: GENERATOR,
        },
    },
    Shipped {
        tables: languages::ruby::RUBY,
        emit: EmitSpec {
            language: "ruby",
            grammar: "ruby",
            engine: "Ruby",
            table: "RUBY",
            suffix: "ruby",
            root_scope: "Source",
            scope_naming: ScopeNaming::Plain,
            rule_order: RuleOrder::RootLast,
            rule_lint: RuleLint::None,
            carried_state: true,
            while_rules: true,
            pattern_all: None,
            one_blank: false,
            nested: NestedKind::RuleAlias,
            embeds: RUBY_EMBEDS,
            backref_start: BackrefStart::Any,
            generator: GENERATOR,
        },
    },
    Shipped {
        tables: languages::sass::SASS,
        emit: EmitSpec {
            language: "sass",
            grammar: "sass",
            engine: "Sass",
            table: "SASS",
            suffix: "sass",
            root_scope: "Source",
            scope_naming: ScopeNaming::Plain,
            rule_order: RuleOrder::RootLast,
            rule_lint: RuleLint::None,
            carried_state: true,
            while_rules: false,
            pattern_all: Some(JSON_PROBE_CFG),
            one_blank: true,
            nested: NestedKind::None,
            embeds: &[],
            backref_start: BackrefStart::Any,
            generator: GENERATOR,
        },
    },
];

/// Whether `language` has its `scope.rs` and `grammar.rs` generated by Rust.
pub(crate) fn is_shipped(language: &str) -> bool {
    SHIPPED.iter().any(|item| item.tables.language == language)
}

/// Flattened [`Tables`] for a shipped language, after verifying its grammars
/// are permitted for shipped tables.
pub(crate) fn tables_of(root: &Path, language: &str) -> Result<Tables, Error> {
    let item = SHIPPED
        .iter()
        .find(|item| item.tables.language == language)
        .ok_or_else(|| Error::Shape(format!("{language}: not a shipped rule-table language")))?;
    Ok(flatten_shipped(root, &item.tables)?.1)
}

/// Generates `scope.rs` and `grammar.rs` for every language in [`SHIPPED`].
pub(crate) fn files(root: &Path) -> Result<Vec<File>, Error> {
    let mut out = Vec::with_capacity(SHIPPED.len() * 2);
    for item in SHIPPED {
        out.extend(generate_for(root, &item.tables, item.emit)?);
    }
    Ok(out)
}

/// Generates `scope.rs` and `grammar.rs` for one language after verifying its
/// grammar and companion grammars are not test-only.
fn generate_for(root: &Path, language: &RuleTables, emit: EmitSpec) -> Result<Vec<File>, Error> {
    let (grammar_scope, tables) = flatten_shipped(root, language)?;
    let scope_text =
        scope_file(&tables, &grammar_scope, &emit).map_err(|source| Error::Generate {
            language: language.language,
            source,
        })?;
    let grammar_text =
        grammar_file(&tables, &grammar_scope, &emit).map_err(|source| Error::Generate {
            language: language.language,
            source,
        })?;
    Ok(vec![
        File {
            path: format!("crates/nishiki-langs/src/{}/scope.rs", emit.language),
            text: scope_text,
        },
        File {
            path: format!("crates/nishiki-langs/src/{}/grammar.rs", emit.language),
            text: grammar_text,
        },
    ])
}

/// Loads `language`'s grammar and companions, checks `oracle/licences.ts`
/// against `testData`, and returns `(grammar_scope, Tables)`.
fn flatten_shipped(root: &Path, language: &RuleTables) -> Result<(String, Tables), Error> {
    let test_only = test_data_grammars(root)?;
    ensure_shippable(&test_only, language.grammar)?;
    let source = Source::load(root, language.grammar)?;
    let grammar_scope = source.scope().to_owned();
    let companion_names: Vec<&'static str> = language
        .externals
        .iter()
        .filter_map(|&(_, external)| match external {
            External::Pattern { grammar, .. } => Some(grammar),
            External::AddsNothing
            | External::Begin { .. }
            | External::Embeds
            | External::Missing
            | External::DropsItsEntry
            | External::CaptureRule { .. } => None,
        })
        .chain(language.injected.map(|injection| injection.grammar))
        .chain(language.added_rules.iter().map(|added| added.grammar))
        .chain(language.included_grammars.iter().map(|inc| inc.grammar))
        .collect();
    for &name in &companion_names {
        ensure_shippable(&test_only, name)?;
    }
    let others = companion_names
        .into_iter()
        .map(|name| Ok((name, Source::load(root, name)?.grammar())))
        .collect::<Result<Vec<_>, Error>>()?;
    let tables =
        flatten(source.grammar(), &others, language).map_err(|source| Error::Generate {
            language: language.language,
            source,
        })?;
    Ok((grammar_scope, tables))
}

#[cfg(test)]
mod tests {
    use nishiki::unstable::codegen::emit::{
        EmitSpec, NestedKind, RuleLint, RuleOrder, ScopeNaming,
    };
    use nishiki::unstable::codegen::starts::BackrefStart;
    use nishiki::unstable::codegen::tables::RuleTables;

    use super::{GENERATOR, generate_for};
    use crate::{languages, root};

    #[test]
    fn refuses_to_write_shipped_table_from_test_data_grammar() {
        let root = root().expect("repo root");
        let bad_tables = RuleTables {
            language: "abap",
            grammar: "abap",
            ..languages::proto::PROTO
        };
        let bad_emit = EmitSpec {
            language: "abap",
            grammar: "abap",
            engine: "Abap",
            table: "ABAP",
            suffix: "abap",
            root_scope: "Source",
            scope_naming: ScopeNaming::Plain,
            rule_order: RuleOrder::RootLast,
            rule_lint: RuleLint::None,
            carried_state: true,
            while_rules: false,
            pattern_all: Some("#[cfg(test)]"),
            one_blank: false,
            nested: NestedKind::None,
            embeds: &[],
            backref_start: BackrefStart::Quote,
            generator: GENERATOR,
        };
        let error = generate_for(&root, &bad_tables, bad_emit)
            .expect_err("testData grammar must be refused");
        assert!(
            error.to_string().contains("testData"),
            "expected testData refusal, got: {error}"
        );
    }
}
