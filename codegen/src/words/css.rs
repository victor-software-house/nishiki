//! `src/css/words.rs`: the words of the `css` grammar's big alternations, in
//! lower case, in one sorted table.
//!
//! Every list is matched without regard to case.
//! Each word carries the bits of the lists that hold it, so a matcher looks a
//! word up once for every list.

use std::collections::BTreeMap;
use std::path::Path;

use askama::Template;

use super::{Cut, Source, sorted};
use crate::File;
use crate::emit::template::render_template;
use crate::error::Error;
use crate::header::header;
use crate::numbers::fill;

struct CssListEntry {
    variant: String,
    index: usize,
}

#[derive(Template)]
#[template(path = "css_words.rs.j2", escape = "none")]
struct CssWordsTemplate<'a> {
    file_header: &'a str,
    lists: &'a [CssListEntry],
    words_body: &'a str,
}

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
    let lists: Vec<CssListEntry> = LISTS
        .iter()
        .enumerate()
        .map(|(index, &(name, ..))| CssListEntry {
            variant: variant(name),
            index,
        })
        .collect();
    let mut words_body = String::new();
    fill(
        &mut words_body,
        bits.iter()
            .map(|(word, mask)| format!("({word:?}, {mask})")),
    );
    let mut text = String::with_capacity(words_body.len() + 1024);
    render_template(
        &mut text,
        &CssWordsTemplate {
            file_header: &file_header,
            lists: &lists,
            words_body: &words_body,
        },
        "css_words",
    )?;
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
