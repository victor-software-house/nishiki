//! How each rule-engine grammar's scan passes a blank run:
//! `src/rules/blank_runs.rs`.
//!
//! `nishiki::unstable::codegen::blank_runs` decides two facts for each
//! pattern.
//!
//! - A grammar passes a mixed run in one step when every one of its patterns
//!   treats a wide space as a space.
//! - A grammar tries each wide space of a run when one of its patterns has a
//!   lookbehind that can pass after a wide space and a start that can be one.
//!   This file writes that fact as an impl of `rules::WideSpaceLookbehind` for
//!   the grammar's type.

#[cfg(test)]
mod tests;

use std::{collections::BTreeSet, fs, path::Path};

use askama::Template;
use nishiki::unstable::codegen::{
    blank_runs::{BeginBackref, looks_behind_at_a_wide_space, treats_wide_spaces_as_spaces},
    tables::Act,
};
use syn::{Item, Type};

use crate::{File, catalog, error::Error};

/// The file this module writes, from the repository root.
const PATH: &str = "crates/nishiki-langs/src/rules/blank_runs.rs";

#[derive(Debug)]
struct BlankRunEntry {
    feature: String,
    name: String,
    mixed: bool,
    import_line: String,
    generics: String,
    impl_ty: String,
    looks_behind: bool,
}

#[derive(Debug, Template)]
#[template(path = "blank_runs.rs.j2", escape = "none")]
struct BlankRunsTemplate {
    entries: Vec<BlankRunEntry>,
}

/// The blank-run file, generated from the flattened rule-engine tables under
/// `root`.
pub(crate) fn file(root: &Path) -> Result<File, Error> {
    let grammars = grammars(root)?;
    let mut entries = Vec::with_capacity(grammars.len());
    for language in &grammars {
        let tables = catalog::tables_of(root, language)?;
        let mut mixed = true;
        let mut looks_behind = false;
        for pattern in &tables.patterns {
            let begin_backref = if matches!(pattern.act, Act::End | Act::While) {
                BeginBackref::RepeatsBegin
            } else {
                BeginBackref::Own
            };
            mixed &= treats_wide_spaces_as_spaces(&pattern.regex, begin_backref);
            looks_behind |= looks_behind_at_a_wide_space(&pattern.regex);
        }
        let (generics, import_path, ty) = grammar_ident(root, language)?;
        let feature = language.replace('_', "-");
        let name = language.to_uppercase();
        let (import_line, impl_ty) = match ty.strip_prefix(name.as_str()) {
            Some(rest) if rest.is_empty() || rest.starts_with('<') => (
                format!("use {import_path} as {name}Engine;"),
                format!("{name}Engine{rest}"),
            ),
            _ => (format!("use {import_path};"), ty),
        };
        entries.push(BlankRunEntry {
            feature,
            name,
            mixed,
            import_line,
            generics,
            impl_ty,
            looks_behind,
        });
    }
    let text = BlankRunsTemplate { entries }
        .render()
        .map_err(|source| Error::Render {
            context: PATH.to_owned(),
            detail: None,
            source,
        })?;
    Ok(File {
        path: PATH.to_owned(),
        text,
    })
}

/// The names in `dir` that end in `suffix`, without it.
pub(crate) fn names(dir: &Path, suffix: &str) -> Result<BTreeSet<String>, Error> {
    let io = |source| Error::Io {
        path: dir.to_path_buf(),
        source,
    };
    let mut names = BTreeSet::new();
    for entry in fs::read_dir(dir).map_err(io)? {
        let file = entry.map_err(io)?.file_name();
        if let Some(name) = file.to_str().and_then(|file| file.strip_suffix(suffix)) {
            names.insert(name.to_owned());
        }
    }
    Ok(names)
}

/// The languages whose `src/<language>/grammar.rs` implements `rules::Tabled`.
pub(crate) fn grammars(root: &Path) -> Result<BTreeSet<String>, Error> {
    let src = root.join("crates/nishiki-langs/src");
    let mut found = BTreeSet::new();
    for language in names(&src, "")? {
        let path = src.join(&language).join("grammar.rs");
        if let Ok(text) = fs::read_to_string(&path)
            && text.contains("impl rules::Tabled for")
        {
            found.insert(language);
        }
    }
    Ok(found)
}

/// The generic parameters and the path of the type that
/// `src/<language>/grammar.rs` implements `rules::Tabled` for.
///
/// The type is defined in `src/<language>/engine.rs`.
/// A type with const parameters, as `Coffee<const D: u8>`, gets them in both
/// parts, so one impl covers each of its dialects.
fn grammar_ident(root: &Path, language: &str) -> Result<(String, String, String), Error> {
    let path = format!("crates/nishiki-langs/src/{language}/grammar.rs");
    let name = parse(root, &path)?
        .items
        .iter()
        .find_map(|item| {
            if let Item::Impl(tabled) = item
                && let Some((name, _)) = &tabled.trait_
                && name
                    .segments
                    .last()
                    .is_some_and(|last| last.ident == "Tabled")
                && let Type::Path(ty) = &*tabled.self_ty
            {
                ty.path.segments.last().map(|last| last.ident.to_string())
            } else {
                None
            }
        })
        .ok_or_else(|| Error::FactShape {
            path,
            detail: "no impl of rules::Tabled",
        })?;
    let path = format!("crates/nishiki-langs/src/{language}/engine.rs");
    let generics = parse(root, &path)?
        .items
        .into_iter()
        .find_map(|item| {
            if let Item::Struct(grammar) = item
                && grammar.ident == name
            {
                Some(grammar.generics)
            } else {
                None
            }
        })
        .ok_or_else(|| Error::FactEntry {
            path: path.clone(),
            key: name.clone(),
            detail: "missing struct",
        })?;
    impl_parts(&path, language, &name, &generics)
}

/// The generic parameters and the path of the impl for `name`.
///
/// `generics` are those of its struct, read from the file at `path`.
///
/// Only const parameters are written.
/// A type or lifetime parameter is an error: the impl would name the type
/// without it.
fn impl_parts(
    path: &str,
    language: &str,
    name: &str,
    generics: &syn::Generics,
) -> Result<(String, String, String), Error> {
    if generics.type_params().next().is_some() || generics.lifetimes().next().is_some() {
        return Err(Error::FactEntry {
            path: path.to_owned(),
            key: name.to_owned(),
            detail: "takes a type or a lifetime parameter",
        });
    }
    let mut params = Vec::new();
    for param in generics.const_params() {
        let Type::Path(ty) = &param.ty else {
            return Err(Error::FactEntry {
                path: path.to_owned(),
                key: name.to_owned(),
                detail: "takes a const of no path type",
            });
        };
        let ty = ty.path.segments.last().map(|last| last.ident.to_string());
        let ty = ty.ok_or_else(|| Error::FactEntry {
            path: path.to_owned(),
            key: name.to_owned(),
            detail: "takes a const of no type",
        })?;
        params.push((param.ident.to_string(), ty));
    }
    let import_path = format!("crate::{language}::engine::{name}");
    if params.is_empty() {
        return Ok((String::new(), import_path, name.to_owned()));
    }
    let declared = params
        .iter()
        .map(|(ident, ty)| format!("const {ident}: {ty}"))
        .collect::<Vec<_>>();
    let used = params
        .iter()
        .map(|(ident, _)| ident.as_str())
        .collect::<Vec<_>>();
    Ok((
        format!("<{}>", declared.join(", ")),
        import_path,
        format!("{name}<{}>", used.join(", ")),
    ))
}

/// The Rust file at `path`, from the repository root.
fn parse(root: &Path, path: &str) -> Result<syn::File, Error> {
    let text = fs::read_to_string(root.join(path)).map_err(|source| Error::Io {
        path: root.join(path),
        source,
    })?;
    syn::parse_file(&text).map_err(|source| Error::Syn {
        context: path.to_owned(),
        source,
    })
}
