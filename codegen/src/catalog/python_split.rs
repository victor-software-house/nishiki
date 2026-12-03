//! Python-specific matcher dispatch enums (`Flavour`, `Split`, `CodePattern`,
//! `StringPattern`, `FstringPattern`, `RegexpPattern`, `Re`, and
//! `Pattern::split`).

use askama::Template;
use indoc::indoc;
use nishiki::unstable::codegen::tables::Tables;

use crate::emit::template::render_template;
use crate::error::Error;

/// `Flavour` enum emitted near the top of `python/grammar.rs`.
pub(super) const HEADER: &str = indoc!(
    r"
        /// The quote style of a grammar regex rule.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Flavour {
            SingleOne,
            DoubleOne,
            SingleThree,
            DoubleThree,
        }

    "
);

struct SplitArm<'a> {
    id: &'a str,
    rhs: String,
    multiline: bool,
}

struct FamilyEnum<'a> {
    doc: &'a str,
    name: &'a str,
    variants: &'a [&'a str],
}

#[derive(Template)]
#[template(path = "python_split.rs.j2", escape = "none")]
struct PythonSplitTemplate<'a> {
    split_arms: &'a [SplitArm<'a>],
    families: &'a [FamilyEnum<'a>],
    re_patterns: &'a [&'a str],
}

/// Splits a flavoured regexp pattern id
/// (`(Single|Double)(One|Three)Regexp<Re>`).
fn flavoured(id: &str) -> Option<(&'static str, &str)> {
    for (prefix, flavour) in [
        ("SingleOneRegexp", "SingleOne"),
        ("DoubleOneRegexp", "DoubleOne"),
        ("SingleThreeRegexp", "SingleThree"),
        ("DoubleThreeRegexp", "DoubleThree"),
    ] {
        if let Some(rest) = id.strip_prefix(prefix)
            && !rest.is_empty()
        {
            return Some((flavour, rest));
        }
    }
    None
}

/// Emits `impl Pattern { fn split }`, `Split`, the four family enums, and `Re`.
pub(super) fn section(tables: &Tables) -> Result<String, Error> {
    let mut re_patterns: Vec<&str> = Vec::new();
    let mut code: Vec<&str> = Vec::new();
    let mut string: Vec<&str> = Vec::new();
    let mut fstring: Vec<&str> = Vec::new();
    let mut regexp: Vec<&str> = Vec::new();
    let mut split_arms: Vec<SplitArm<'_>> = Vec::with_capacity(tables.patterns.len());
    for pattern in &tables.patterns {
        let id = pattern.id.as_str();
        let rhs = if let Some((flavour, re_name)) = flavoured(id) {
            if !re_patterns.contains(&re_name) {
                re_patterns.push(re_name);
            }
            format!("Split::Flavoured(Flavour::{flavour}, Re::{re_name})")
        } else if id.contains("Regexp") || id.starts_with("CommentsString") {
            regexp.push(id);
            format!("Split::Regexp(RegexpPattern::{id})")
        } else if id.starts_with("Fstring") || id == "Impossible" {
            fstring.push(id);
            format!("Split::Fstring(FstringPattern::{id})")
        } else if id.starts_with("String")
            || id.starts_with("Docstring")
            || id.starts_with("EscapeSequence")
        {
            string.push(id);
            format!("Split::String(StringPattern::{id})")
        } else {
            code.push(id);
            format!("Split::Code(CodePattern::{id})")
        };
        let multiline = 12 + "Self::".len() + id.len() + " => ".len() + rhs.len() >= 100;
        split_arms.push(SplitArm { id, rhs, multiline });
    }
    let families = [
        FamilyEnum {
            doc: "The patterns of code outside strings.",
            name: "Code",
            variants: &code,
        },
        FamilyEnum {
            doc: "The patterns of strings and docstrings that are not f-strings.",
            name: "String",
            variants: &string,
        },
        FamilyEnum {
            doc: "The patterns of f-strings.",
            name: "Fstring",
            variants: &fstring,
        },
        FamilyEnum {
            doc: "The patterns of regular-expression strings that the grammar writes once.",
            name: "Regexp",
            variants: &regexp,
        },
    ];
    let mut out = String::with_capacity(tables.patterns.len() * 80 + 1024);
    render_template(
        &mut out,
        &PythonSplitTemplate {
            split_arms: &split_arms,
            families: &families,
            re_patterns: &re_patterns,
        },
        "python_split",
    )?;
    out.push('\n');
    Ok(out)
}
