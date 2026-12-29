//! ERB, with the scopes of the `erb` grammar that Shiki bundles.
//! The grammar comes from `TextMate`'s Ruby bundle: HTML whose `<% %>` tags
//! hold Ruby.
//!
//! The HTML lexer runs it, with ERB's injection instead of the HTML grammar's.
//! Wherever no HTML rule matches, outside comments, a `<%` opens a comment or
//! Ruby code.
//! The Ruby lexer reads that code up to the `%>` that ends it.

pub(crate) use crate::html::{lex_erb as lex, start_embedded, start_erb as start};

#[cfg(test)]
mod tests;
