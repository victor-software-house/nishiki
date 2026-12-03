//! Python-specific matcher dispatch enums (`Flavour`, `Split`, `CodePattern`,
//! `StringPattern`, `FstringPattern`, `RegexpPattern`, `Re`, and
//! `Pattern::split`).

use std::fmt::Write as _;

use nishiki::unstable::codegen::emit::template::write_template;
use nishiki::unstable::codegen::tables::Tables;

use super::dedent;

/// `Flavour` enum emitted near the top of `python/grammar.rs`.
pub(super) const HEADER: &str = dedent!(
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

const SPLIT_FN_HEADER: &str = dedent!(
    r#"
        impl Pattern {
            /// Which matchers decide the pattern, with the pattern typed for them.
            /// The dispatch then needs one jump, and each matcher's match is
            /// exhaustive over its own patterns.
            /// Inlined, as the matchers call it for every pattern they try.
            #[expect(clippy::too_many_lines, reason = "a generated table")]
            #[inline]
            pub(crate) fn split(self) -> Split {
                match self {
    "#
);

const SPLIT_ENUM: &str = dedent!(
    r"
                }
            }
        }

        /// A pattern as [`Pattern::split`] hands it to its matchers.
        #[derive(Clone, Copy, Debug)]
        pub(crate) enum Split {
            /// A pattern of code outside strings.
            Code(CodePattern),
            /// A pattern of a string or docstring that is not an f-string.
            String(StringPattern),
            /// A pattern of an f-string.
            Fstring(FstringPattern),
            /// A pattern of a regular-expression string that the grammar writes once.
            Regexp(RegexpPattern),
            /// A pattern of a regular-expression string that the grammar writes out
            /// once for each quote style.
            Flavoured(Flavour, Re),
        }

    "
);

const FAMILY_ENUM_HEADER: &str = dedent!(
    r"
        /// {{doc}}
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum {{name}}Pattern {
    "
);

const RE_ENUM_HEADER: &str = dedent!(
    r"
        /// The kinds of pattern a regular-expression string has for each quote style.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Re {
    "
);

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
pub(super) fn section(tables: &Tables) -> String {
    let mut re_patterns: Vec<&str> = Vec::new();
    let mut code: Vec<&str> = Vec::new();
    let mut string: Vec<&str> = Vec::new();
    let mut fstring: Vec<&str> = Vec::new();
    let mut regexp: Vec<&str> = Vec::new();
    let mut out = String::with_capacity(tables.patterns.len() * 80 + 1024);
    out.push_str(SPLIT_FN_HEADER);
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
        if 12 + "Pattern::".len() + id.len() + " => ".len() + rhs.len() < 100 {
            let _ = writeln!(out, "            Pattern::{id} => {rhs},");
        } else {
            let _ = writeln!(out, "            Pattern::{id} => {{");
            let _ = writeln!(out, "                {rhs}");
            out.push_str("            }\n");
        }
    }
    write_family_enums(&mut out, &code, &string, &fstring, &regexp, &re_patterns);
    out
}

/// Appends `Split`, the four family enums, and `Re` into `out`.
fn write_family_enums(
    out: &mut String,
    code: &[&str],
    string: &[&str],
    fstring: &[&str],
    regexp: &[&str],
    re_patterns: &[&str],
) {
    out.push_str(SPLIT_ENUM);
    for (name, doc, variants) in [
        ("Code", "The patterns of code outside strings.", code),
        (
            "String",
            "The patterns of strings and docstrings that are not f-strings.",
            string,
        ),
        ("Fstring", "The patterns of f-strings.", fstring),
        (
            "Regexp",
            "The patterns of regular-expression strings that the grammar writes once.",
            regexp,
        ),
    ] {
        write_template(out, FAMILY_ENUM_HEADER, &[("doc", doc), ("name", name)]);
        for id in variants {
            let _ = writeln!(out, "    {id},");
        }
        out.push_str("}\n");
        out.push('\n');
    }
    out.push_str(RE_ENUM_HEADER);
    for id in re_patterns {
        let _ = writeln!(out, "    {id},");
    }
    out.push_str("}\n");
    out.push('\n');
}
