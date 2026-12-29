//! Why codegen could not generate a file.

use std::{
    error::Error as StdError,
    fmt, io,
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
#[derive(Debug)]
pub(crate) enum Error {
    /// A file could not be read or written.
    Io {
        /// The file.
        path: PathBuf,
        /// What the system reported.
        source: io::Error,
    },
    /// A grammar file contains no grammar nishiki reads.
    Grammar {
        /// The grammar file.
        path: PathBuf,
        /// What nishiki reported.
        source: GrammarError,
    },
    /// A facts file contains no JSON.
    Json {
        /// The facts file.
        path: PathBuf,
        /// What the parser reported.
        source: serde_json::Error,
    },
    /// A word list does not parse as a pattern.
    Pattern {
        /// The word list's text.
        pattern: String,
        /// What the parser reported.
        source: regex::Error,
    },
    /// An Askama template failed to render.
    Render {
        /// The template name or output path.
        context: String,
        /// Optional engine or language detail.
        detail: Option<String>,
        /// What Askama reported.
        source: askama::Error,
    },
    /// A Rust source file or token stream failed to parse with `syn`.
    Syn {
        /// The file path or description.
        context: String,
        /// What `syn` reported.
        source: syn::Error,
    },
    /// A byte sequence was not valid UTF-8.
    Utf8 {
        /// The input file or source.
        context: String,
        /// The field or section name.
        field: String,
        /// What UTF-8 decoding reported.
        source: FromUtf8Error,
    },
    /// An integer conversion overflowed its target type.
    IntOverflow {
        /// The input file or source.
        context: String,
        /// What value overflowed.
        what: &'static str,
        /// What conversion reported.
        source: TryFromIntError,
    },
    /// A string failed to parse as an integer.
    ParseInt {
        /// The input file or source.
        context: String,
        /// The raw text that failed to parse.
        value: String,
        /// What integer parsing reported.
        source: ParseIntError,
    },
    /// A Shiki theme failed to parse.
    ThemeParse {
        /// The theme facts file.
        input: &'static str,
        /// The theme identifier.
        id: String,
        /// What the theme parser reported.
        source: ThemeError,
    },
    /// A Shiki theme failed to bake into static tables.
    ThemeBake {
        /// The theme facts file.
        input: &'static str,
        /// The theme identifier.
        id: String,
        /// What the baker reported.
        source: BakeError,
    },
    /// A bundled grammar failed to compile from JSON.
    CompileGrammar {
        /// The grammar facts file.
        input: &'static str,
        /// The grammar name.
        name: String,
        /// What the grammar compiler reported.
        source: GrammarError,
    },
    /// A facts file or source path has an unexpected structure.
    FactShape {
        /// The facts file or source path.
        path: String,
        /// What structural invariant failed.
        detail: &'static str,
    },
    /// One entry in a facts file has an unexpected structure.
    FactEntry {
        /// The facts file path.
        path: String,
        /// The entry key or item name.
        key: String,
        /// What structural invariant failed.
        detail: &'static str,
    },
    /// A grammar rule, pattern, or word list has an unexpected shape.
    GrammarShape {
        /// The language, grammar, or source name.
        language: String,
        /// The rule, pattern, selector, or word identifier.
        subject: String,
        /// What structural invariant failed.
        detail: &'static str,
    },
    /// Two distinct scope names collapsed to the same Rust identifier.
    ScopeClash {
        /// The language name.
        language: String,
        /// The colliding Rust identifier.
        ident: String,
        /// The two colliding scope names.
        names: Box<(String, String)>,
    },
    /// A generated table or count exceeded its numeric bound.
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
    CodePoint {
        /// The offending code point or lead byte.
        code_point: u32,
        /// What invariant failed.
        detail: &'static str,
    },
    /// A matcher or dispatch helper could not be generated for a pattern.
    MatcherRefusal {
        /// The language or source name.
        language: String,
        /// The pattern name.
        pattern: String,
        /// Why generation was refused.
        reason: String,
    },
    /// A grammar listed in `testData` cannot be used for a shipped table.
    TestDataGrammar {
        /// The grammar name.
        grammar: String,
        /// The licences manifest path.
        licences: &'static str,
    },
    /// Running `cargo metadata` failed.
    CargoMetadata {
        /// The manifest passed to `cargo metadata`.
        manifest: PathBuf,
        /// Standard error captured from `cargo metadata`.
        stderr: String,
    },
    /// A nested error with additional context.
    WithContext {
        /// The language, pattern, or stage name.
        context: String,
        /// The underlying error.
        source: Box<Self>,
    },
    /// A grammar lacks a rule, a text or a shape that a writer reads.
    Shape(String),
    /// A check found the repository out of step with its grammars.
    Check(String),
    /// A language's tables could not be built from its grammar.
    Generate {
        /// The language, such as `go`.
        language: &'static str,
        /// What `nishiki::unstable::codegen` reported.
        source: GenerateError,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Grammar { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Json { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Pattern { pattern, source } => write!(f, "{pattern}: {source}"),
            Self::Render {
                context,
                detail: Some(detail),
                source,
            } => write!(f, "{context} ({detail}): {source}"),
            Self::Render {
                context,
                detail: None,
                source,
            } => write!(f, "{context}: {source}"),
            Self::Syn { context, source } => write!(f, "{context}: {source}"),
            Self::Utf8 {
                context,
                field,
                source,
            } => write!(f, "{context}: non-UTF-8 `{field}`: {source}"),
            Self::IntOverflow {
                context,
                what,
                source,
            } => write!(f, "{context}: {what}: {source}"),
            Self::ParseInt {
                context,
                value,
                source,
            } => write!(f, "{context}: invalid integer `{value}`: {source}"),
            Self::ThemeParse { input, id, source } => {
                write!(f, "{input}: parse theme `{id}`: {source}")
            }
            Self::ThemeBake { input, id, source } => {
                write!(f, "{input}: bake theme `{id}`: {source}")
            }
            Self::CompileGrammar {
                input,
                name,
                source,
            } => write!(f, "{input}: compile grammar `{name}`: {source}"),
            Self::FactShape { path, detail } => write!(f, "{path}: {detail}"),
            Self::FactEntry { path, key, detail } => write!(f, "{path}: `{key}`: {detail}"),
            Self::GrammarShape {
                language,
                subject,
                detail,
            } if subject.is_empty() => write!(f, "{language}: {detail}"),
            Self::GrammarShape {
                language,
                subject,
                detail,
            } => write!(f, "{language}: {subject}: {detail}"),
            Self::ScopeClash {
                language,
                ident,
                names,
            } => write!(
                f,
                "{language}: scope clash {ident}: {} and {}",
                names.0, names.1
            ),
            Self::BoundsExceeded {
                context,
                what,
                actual,
                limit,
            } => write!(f, "{context}: {what} ({actual}, limit {limit})"),
            Self::CodePoint { code_point, detail } => write!(f, "U+{code_point:04X}: {detail}"),
            Self::MatcherRefusal {
                language,
                pattern,
                reason,
            } => write!(f, "{language}: {pattern}: {reason}"),
            Self::TestDataGrammar { grammar, licences } => write!(
                f,
                "grammar `{grammar}` is in `testData` ({licences}); cannot generate shipped table"
            ),
            Self::CargoMetadata { manifest, stderr } => {
                write!(
                    f,
                    "cargo metadata failed on {}: {stderr}",
                    manifest.display()
                )
            }
            Self::WithContext { context, source } => write!(f, "{context}: {source}"),
            Self::Shape(message) | Self::Check(message) => f.write_str(message),
            Self::Generate { language, source } => write!(f, "{language}: {source}"),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Grammar { source, .. } | Self::CompileGrammar { source, .. } => Some(source),
            Self::Json { source, .. } => Some(source),
            Self::Pattern { source, .. } => Some(source),
            Self::Render { source, .. } => Some(source),
            Self::Syn { source, .. } => Some(source),
            Self::Utf8 { source, .. } => Some(source),
            Self::IntOverflow { source, .. } => Some(source),
            Self::ParseInt { source, .. } => Some(source),
            Self::ThemeParse { source, .. } => Some(source),
            Self::ThemeBake { source, .. } => Some(source),
            Self::WithContext { source, .. } => Some(source.as_ref()),
            Self::Generate { source, .. } => Some(source),
            Self::FactShape { .. }
            | Self::FactEntry { .. }
            | Self::GrammarShape { .. }
            | Self::ScopeClash { .. }
            | Self::BoundsExceeded { .. }
            | Self::CodePoint { .. }
            | Self::MatcherRefusal { .. }
            | Self::TestDataGrammar { .. }
            | Self::CargoMetadata { .. }
            | Self::Shape(_)
            | Self::Check(_) => None,
        }
    }
}
