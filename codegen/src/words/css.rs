//! `src/css/words.rs`: the words of the `css` grammar's big alternations, in
//! lower case, in one sorted table.
//!
//! Every list is matched without regard to case.
//! Each word carries the bits of the lists that hold it, so a matcher looks a
//! word up once for every list.

use std::{collections::BTreeMap, path::Path};

use indoc::indoc;
use proc_macro2::Literal;
use quote::quote;

use super::{Cut, Source, sorted};
use crate::{
    File,
    emit::tokens::{append_blocks, parse_ident},
    error::Error,
    header::header,
    numbers::fill,
};

/// A list after `(?<![-\w])(`, which ends before `(?![-\w])`.
const KEYWORDS: Cut = Cut::After(r"(?<![-\w])(", r")(?![-\w])");

/// A function's name after `(?<![-\w])(`, which ends before its `(`.
const FUNCTION: Cut = Cut::After(r"(?<![-\w])(", r")(\()");

/// Each list: its name, the repository entry whose pattern contains it, the
/// pattern's path under that entry, and where the list sits.
/// A list's bit is `1 << ` its place here.
const LISTS: &[(&str, &str, &[usize], Cut)] = &[
    (
        "PROPERTY_NAMES",
        "property-names",
        &[0],
        Cut::After(r"(?<![-\w])(?:", r")(?![-\w])"),
    ),
    ("PROPERTY_KEYWORDS", "property-keywords", &[0], KEYWORDS),
    ("COUNTER_STYLES", "property-keywords", &[1], KEYWORDS),
    (
        "FONT_FAMILIES",
        "property-keywords",
        &[3],
        Cut::After(r"(?<![-\w])(?i:", r")(?![-\w])"),
    ),
    ("COLORS_STANDARD", "color-keywords", &[0], KEYWORDS),
    ("COLORS_EXTENDED", "color-keywords", &[1], KEYWORDS),
    ("COLORS_SYSTEM", "color-keywords", &[3], KEYWORDS),
    (
        "TAG_NAMES",
        "tag-names",
        &[],
        Cut::After(r"(?<![-:\w])(?:", ")(?=[#"),
    ),
    ("FUNCTIONS", "functions", &[4], FUNCTION),
    ("FUNCTION_COLORS", "functions", &[1], FUNCTION),
    ("FUNCTION_GRADIENTS", "functions", &[2], FUNCTION),
    ("FUNCTION_TRANSFORMS", "functions", &[7], FUNCTION),
    (
        "PSEUDO_CLASSES",
        "pseudo-classes",
        &[],
        Cut::After("(:)(:*)(?:", r")(?![-\w]|\s*[;}])"),
    ),
    (
        "PSEUDO_ELEMENTS",
        "pseudo-elements",
        &[],
        Cut::After("(?:(::?)(?:", "|(?:-(?:"),
    ),
    (
        "PSEUDO_ELEMENTS_DOUBLE",
        "pseudo-elements",
        &[],
        Cut::After("|(::)(?:", r"))(?![-\w]|\s*[;}])"),
    ),
    (
        "VENDORS",
        "pseudo-elements",
        &[],
        Cut::After("|(?:-(?:", ")|(?:mso|prince))-"),
    ),
];

/// Generates the file.
pub(super) fn file(root: &Path) -> Result<File, Error> {
    let source = Source::load(root, "css")?;
    let mut bits: BTreeMap<String, u32> = BTreeMap::new();
    for (index, &(_, key, path, cut)) in (0u32..).zip(LISTS) {
        for word in sorted(cut.apply(source.pattern_at(key, path)?)?)? {
            *bits.entry(word.to_ascii_lowercase()).or_default() |= 1 << index;
        }
    }
    let file_header = header("codegen/src/words/css.rs", &source.path());
    let mut variants = Vec::with_capacity(LISTS.len());
    let mut bit_arms = Vec::with_capacity(LISTS.len());
    for (index, &(name, ..)) in LISTS.iter().enumerate() {
        let ident = parse_ident(&variant(name), "css_words")?;
        let shift = Literal::usize_unsuffixed(index);
        bit_arms.push(quote!(Self::#ident => 1 << #shift,));
        variants.push(ident);
    }
    let mut words_body = String::new();
    fill(
        &mut words_body,
        bits.iter()
            .map(|(word, mask)| format!("({word:?}, {mask})")),
    );
    let mut text = String::with_capacity(words_body.len() + 1024);
    text.push_str(&file_header);
    append_blocks(
        &mut text,
        &[
            quote! {
                #![doc = " The words that the big alternations of the `css` grammar spell out, lower"]
                #![doc = " case and sorted, in one table with the lists that hold each."]
            },
            quote! {
                #[doc = " A word list of the grammar."]
                #[derive(Clone, Copy, Debug, PartialEq, Eq)]
                pub(in crate::css) enum List {
                    #(#variants,)*
                }
            },
            quote! {
                impl List {
                    #[doc = " The bit of the list in [`WORDS`]."]
                    pub(in crate::css) const fn bit(self) -> u32 {
                        match self {
                            #(#bit_arms)*
                        }
                    }
                }
            },
        ],
        "css_words",
    )?;
    text.push('\n');
    text.push_str(indoc! {"
        /// Every word of the lists, sorted, with the bits of the lists that hold it.
        pub(in crate::css) const WORDS: &[(&str, u32)] = &[
    "});
    text.push_str(&words_body);
    text.push_str("];\n");
    Ok(File {
        path: "crates/nishiki-langs/src/css/words.rs".to_owned(),
        text,
    })
}

/// The enum variant of the list named `name`, such as `PropertyNames` for
/// `PROPERTY_NAMES`.
fn variant(name: &str) -> String {
    name.split('_')
        .map(|part| {
            let lower = part.to_ascii_lowercase();
            let mut chars = lower.chars();
            let first = chars.next().map(|c| c.to_ascii_uppercase());
            first.into_iter().chain(chars).collect::<String>()
        })
        .collect()
}
