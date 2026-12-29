//! Why codegen could not generate a file.

use std::{
    io,
    num::{ParseIntError, TryFromIntError},
    path::PathBuf,
    string::FromUtf8Error,
};

use nishiki::{
    GrammarError,
    unstable::{codegen::GenerateError, regex},
};
use nishiki_core::{__internal::theme::BakeError, ThemeError};

/// Why codegen could not generate a file.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    /// A file could not be read or written.
    #[error("{}: {source}", path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// What the system reported.
        #[source]
        source: io::Error,
    },
    /// A grammar file contains no grammar nishiki reads.
    #[error("{}: {source}", path.display())]
    Grammar {
        /// The grammar file.
        path: PathBuf,
        /// What nishiki reported.
        #[source]
        source: GrammarError,
    },
    /// A facts file contains no JSON.
    #[error("{}: {source}", path.display())]
    Json {
        /// The facts file.
        path: PathBuf,
        /// What the parser reported.
        #[source]
        source: serde_json::Error,
    },
    /// A word list does not parse as a pattern.
    #[error("{pattern}: {source}")]
    Pattern {
        /// The word list's text.
        pattern: String,
        /// What the parser reported.
        #[source]
        source: regex::Error,
    },
    /// An Askama template failed to render.
    #[error("{}", format_render(context, detail.as_deref(), source))]
    Render {
        /// The template name or output path.
        context: String,
        /// Optional engine or language detail.
        detail: Option<String>,
        /// What Askama reported.
        #[source]
        source: askama::Error,
    },
    /// A Rust source file or token stream failed to parse with `syn`.
    #[error("{context}: {source}")]
    Syn {
        /// The file path or description.
        context: String,
        /// What `syn` reported.
        #[source]
        source: syn::Error,
    },
    /// A byte sequence was not valid UTF-8.
    #[error("{context}: non-UTF-8 `{field}`: {source}")]
    Utf8 {
        /// The input file or source.
        context: String,
        /// The field or section name.
        field: String,
        /// What UTF-8 decoding reported.
        #[source]
        source: FromUtf8Error,
    },
    /// An integer conversion overflowed its target type.
    #[error("{context}: {what}: {source}")]
    IntOverflow {
        /// The input file or source.
        context: String,
        /// What value overflowed.
        what: &'static str,
        /// What conversion reported.
        #[source]
        source: TryFromIntError,
    },
    /// A string failed to parse as an integer.
    #[error("{context}: invalid integer `{value}`: {source}")]
    ParseInt {
        /// The input file or source.
        context: String,
        /// The raw text that failed to parse.
        value: String,
        /// What integer parsing reported.
        #[source]
        source: ParseIntError,
    },
    /// A Shiki theme failed to parse.
    #[error("{input}: parse theme `{id}`: {source}")]
    ThemeParse {
        /// The theme facts file.
        input: &'static str,
        /// The theme identifier.
        id: String,
        /// What the theme parser reported.
        #[source]
        source: ThemeError,
    },
    /// A Shiki theme failed to bake into static tables.
    #[error("{input}: bake theme `{id}`: {source}")]
    ThemeBake {
        /// The theme facts file.
        input: &'static str,
        /// The theme identifier.
        id: String,
        /// What the baker reported.
        #[source]
        source: BakeError,
    },
    /// A bundled grammar failed to compile from JSON.
    #[error("{input}: compile grammar `{name}`: {source}")]
    CompileGrammar {
        /// The grammar facts file.
        input: &'static str,
        /// The grammar name.
        name: String,
        /// What the grammar compiler reported.
        #[source]
        source: GrammarError,
    },
    /// A facts file or source path has an unexpected structure.
    #[error("{path}: {detail}")]
    FactShape {
        /// The facts file or source path.
        path: String,
        /// What structural invariant failed.
        detail: &'static str,
    },
    /// One entry in a facts file has an unexpected structure.
    #[error("{path}: `{key}`: {detail}")]
    FactEntry {
        /// The facts file path.
        path: String,
        /// The entry key or item name.
        key: String,
        /// What structural invariant failed.
        detail: &'static str,
    },
    /// A grammar rule, pattern, or word list has an unexpected shape.
    #[error("{}", format_grammar_shape(language, subject, detail))]
    GrammarShape {
        /// The language, grammar, or source name.
        language: String,
        /// The rule, pattern, selector, or word identifier.
        subject: String,
        /// What structural invariant failed.
        detail: &'static str,
    },
    /// Two distinct scope names collapsed to the same Rust identifier.
    #[error("{language}: scope clash {ident}: {} and {}", names.0, names.1)]
    ScopeClash {
        /// The language name.
        language: String,
        /// The colliding Rust identifier.
        ident: String,
        /// The two colliding scope names.
        names: Box<(String, String)>,
    },
    /// A generated table or count exceeded its numeric bound.
    #[error("{context}: {what} ({actual}, limit {limit})")]
    BoundsExceeded {
        /// The language, file, or table name.
        context: String,
        /// What bound was exceeded.
        what: &'static str,
        /// The observed count or size.
        actual: usize,
        /// The maximum permitted or expected count.
        limit: usize,
    },
    /// A Unicode code point violated a folding table invariant.
    #[error("U+{code_point:04X}: {detail}")]
    CodePoint {
        /// The offending code point or lead byte.
        code_point: u32,
        /// What invariant failed.
        detail: &'static str,
    },
    /// A matcher or dispatch helper could not be generated for a pattern.
    #[error("{language}: {pattern}: {reason}")]
    MatcherRefusal {
        /// The language or source name.
        language: String,
        /// The pattern name.
        pattern: String,
        /// Why generation was refused.
        reason: String,
    },
    /// A grammar listed in `testData` cannot be used for a shipped table.
    #[error("grammar `{grammar}` is in `testData` ({licences}); cannot generate shipped table")]
    TestDataGrammar {
        /// The grammar name.
        grammar: String,
        /// The licences manifest path.
        licences: &'static str,
    },
    /// Running `cargo metadata` failed.
    #[error("cargo metadata failed on {}: {stderr}", manifest.display())]
    CargoMetadata {
        /// The manifest passed to `cargo metadata`.
        manifest: PathBuf,
        /// Standard error captured from `cargo metadata`.
        stderr: String,
    },
    /// A nested error with additional context.
    #[error("{context}: {source}")]
    WithContext {
        /// The language, pattern, or stage name.
        context: String,
        /// The underlying error.
        #[source]
        source: Box<Self>,
    },
    /// A grammar lacks a rule, a text or a shape that a writer reads.
    #[error("{0}")]
    Shape(String),
    /// A check found the repository out of step with its grammars.
    #[error("{0}")]
    Check(String),
    /// A language's tables could not be built from its grammar.
    #[error("{language}: {source}")]
    Generate {
        /// The language, such as `go`.
        language: &'static str,
        /// What `nishiki::unstable::codegen` reported.
        #[source]
        source: GenerateError,
    },
}

fn format_render(context: &str, detail: Option<&str>, source: &askama::Error) -> String {
    detail.map_or_else(
        || format!("{context}: {source}"),
        |detail| format!("{context} ({detail}): {source}"),
    )
}

fn format_grammar_shape(language: &str, subject: &str, detail: &str) -> String {
    if subject.is_empty() {
        format!("{language}: {detail}")
    } else {
        format!("{language}: {subject}: {detail}")
    }
}
