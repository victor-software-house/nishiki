//! Shared `syn` + `quote!` + `prettyplease` helpers for pure-Rust code
//! emission.

use proc_macro2::{Ident, TokenStream};
use quote::quote;

use crate::error::Error;

/// Parses `tokens` as a [`syn::File`] and formats it with `prettyplease`.
///
/// The returned string ends with a single trailing newline.
pub(crate) fn render_file(tokens: TokenStream, context: &str) -> Result<String, Error> {
    let file = syn::parse2::<syn::File>(tokens).map_err(|source| Error::Syn {
        context: context.to_owned(),
        source,
    })?;
    Ok(prettyplease::unparse(&file))
}

/// Parses `tokens` as a [`syn::File`], formats it with `prettyplease`, and
/// appends the result to `out`.
pub(crate) fn append_file(
    out: &mut String,
    tokens: TokenStream,
    context: &str,
) -> Result<(), Error> {
    out.push_str(&render_file(tokens, context)?);
    Ok(())
}

/// Renders each token group through `prettyplease` and appends them to `out`,
/// separated by a single blank line.
pub(crate) fn append_blocks(
    out: &mut String,
    groups: &[TokenStream],
    context: &str,
) -> Result<(), Error> {
    let mut emitted = false;
    for tokens in groups {
        if tokens.is_empty() {
            continue;
        }
        if emitted {
            out.push('\n');
        }
        out.push_str(&render_file(tokens.clone(), context)?);
        emitted = true;
    }
    Ok(())
}

/// Parses `name` as a Rust identifier.
pub(crate) fn parse_ident(name: &str, context: &str) -> Result<Ident, Error> {
    syn::parse_str::<Ident>(name).map_err(|source| Error::Syn {
        context: format!("{context}: ident `{name}`"),
        source,
    })
}

/// Validates `path` as a Rust path and returns it as a [`TokenStream`].
pub(crate) fn parse_path(path: &str, context: &str) -> Result<TokenStream, Error> {
    let _validated = syn::parse_str::<syn::Path>(path).map_err(|source| Error::Syn {
        context: format!("{context}: path `{path}`"),
        source,
    })?;
    syn::parse_str::<TokenStream>(path).map_err(|source| Error::Syn {
        context: format!("{context}: path tokens `{path}`"),
        source,
    })
}

/// Builds an outer doc attribute `#[doc = "..."]` that `prettyplease` formats
/// as `/// <line>` (or `///` when `line` is empty).
pub(crate) fn doc_attr(line: &str) -> TokenStream {
    if line.is_empty() {
        quote!(#[doc = ""])
    } else {
        let text = format!(" {line}");
        quote!(#[doc = #text])
    }
}

/// Builds an inner doc attribute `#![doc = "..."]` that `prettyplease` formats
/// as `//! <line>` (or `//!` when `line` is empty).
pub(crate) fn inner_doc_attr(line: &str) -> TokenStream {
    if line.is_empty() {
        quote!(#![doc = ""])
    } else {
        let text = format!(" {line}");
        quote!(#![doc = #text])
    }
}
