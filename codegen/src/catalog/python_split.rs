//! Python-specific matcher dispatch enums (`Flavour`, `Split`, `CodePattern`,
//! `StringPattern`, `FstringPattern`, `RegexpPattern`, `Re`, and
//! `Pattern::split`).

use std::fmt::Write as _;

use indoc::indoc;
use nishiki::unstable::codegen::tables::Tables;
use proc_macro2::TokenStream;
use quote::quote;

use crate::{
    emit::tokens::{append_blocks, doc_attr, parse_ident},
    error::Error,
};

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
    out.push_str(indoc! {r#"
        impl Pattern {
            /// Which matchers decide the pattern, with the pattern typed for them.
            /// The dispatch then needs one jump, and each matcher's match is
            /// exhaustive over its own patterns.
            /// Inlined, as the matchers call it for every pattern they try.
            #[expect(clippy::too_many_lines, reason = "a generated table")]
            #[inline]
            pub(crate) fn split(self) -> Split {
                match self {
    "#});
    for arm in &split_arms {
        if arm.multiline {
            let _ = writeln!(out, "            Self::{} => {{", arm.id);
            let _ = writeln!(out, "                {}", arm.rhs);
            out.push_str("            }\n");
        } else {
            let _ = writeln!(out, "            Self::{} => {},", arm.id, arm.rhs);
        }
    }
    out.push_str(indoc! {"
                }
            }
        }

    "});
    write_split_enums(&mut out, &families, &re_patterns)?;
    out.push('\n');
    Ok(out)
}

/// Emits `enum Split`, the four family enums, and `enum Re`.
fn write_split_enums(
    out: &mut String,
    families: &[FamilyEnum<'_>],
    re_patterns: &[&str],
) -> Result<(), Error> {
    let mut family_items: Vec<TokenStream> = Vec::with_capacity(families.len());
    for family in families {
        let doc = doc_attr(family.doc);
        let enum_ident = parse_ident(&format!("{}Pattern", family.name), "python_split")?;
        let mut variants = Vec::with_capacity(family.variants.len());
        for &id in family.variants {
            variants.push(parse_ident(id, "python_split")?);
        }
        family_items.push(quote! {
            #doc
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub(crate) enum #enum_ident {
                #(#variants,)*
            }
        });
    }
    let mut re_idents = Vec::with_capacity(re_patterns.len());
    for &id in re_patterns {
        re_idents.push(parse_ident(id, "python_split")?);
    }
    let mut groups: Vec<TokenStream> = Vec::with_capacity(families.len() + 2);
    groups.push(quote! {
        #[doc = " A pattern as [`Pattern::split`] hands it to its matchers."]
        #[derive(Clone, Copy, Debug)]
        pub(crate) enum Split {
            #[doc = " A pattern of code outside strings."]
            Code(CodePattern),
            #[doc = " A pattern of a string or docstring that is not an f-string."]
            String(StringPattern),
            #[doc = " A pattern of an f-string."]
            Fstring(FstringPattern),
            #[doc = " A pattern of a regular-expression string that the grammar writes once."]
            Regexp(RegexpPattern),
            #[doc = " A pattern of a regular-expression string that the grammar writes out"]
            #[doc = " once for each quote style."]
            Flavoured(Flavour, Re),
        }
    });
    groups.extend(family_items);
    groups.push(quote! {
        #[doc = " The kinds of pattern a regular-expression string has for each quote style."]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Re {
            #(#re_idents,)*
        }
    });
    append_blocks(out, &groups, "python_split")
}
