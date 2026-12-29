//! The character class tables: `nishiki-core/src/classes/table.rs`.
//!
//! Five tables hold what Oniguruma's `\d`, `\w`, `\s`, `[[:alpha:]]` and
//! `\p{upper}` match beyond ASCII, as `oracle/classes.ts` measures them
//! through Shiki's grammars, in `oracle/facts/classes.json`.
//! The other twelve hold Unicode categories and unions of them, as
//! `oracle/unicode-tables.ts` measures them on Oniguruma, in
//! `oracle/facts/unicode-sets.json`.
//! Each table contains its set's characters among the points `classes.json`
//! lists, as sorted inclusive ranges, one to a line.
//!
//! The file contains data only.
//! Each lookup is one call of `contains`, which `nishiki-core/src/classes.rs`
//! defines by hand.

use std::path::Path;

use serde_json::Value;

use crate::{
    File,
    error::Error,
    facts::{Range, array, ranges, read},
    header::header,
};

/// The file this module writes, from the repository root.
const PATH: &str = "crates/nishiki-core/src/classes/table.rs";

/// The measured sets and the points they cover.
const CLASSES: &str = "oracle/facts/classes.json";

/// The Unicode categories, over every code point.
const UNICODE_SETS: &str = "oracle/facts/unicode-sets.json";

/// The file's own docs, after its header.
const DOCS: &[&str] = &[
    "The characters Oniguruma's `\\d`, `\\w`, `\\s`, `[[:alpha:]]`, `\\p{upper}`,",
    "`\\p{L}`, `\\p{N}`, `\\p{M}`, `[\\p{Lt}\\p{Lu}]`, `[\\p{Lo}\\p{Nl}\\p{Ll}]`,",
    "`[\\p{Sm}\\p{So}]`, `\\p{Ll}`, `[\\p{S}\\p{P}]`, `\\p{Nl}`, `[\\p{Mn}\\p{Mc}]` and",
    "`\\p{Pc}` match beyond ASCII, as Shiki 4.6.2 reads them.",
];

/// Where a table's characters come from.
#[derive(Clone, Copy, Debug)]
enum Members {
    /// The set of `classes.json` with this key.
    Measured(&'static str),
    /// The union of the sets of `unicode-sets.json` with these keys.
    Categories(&'static [&'static str]),
}

/// One table and the lookup that reads it.
#[derive(Clone, Copy, Debug)]
struct Class {
    /// The table's name, such as `DIGITS`.
    table: &'static str,
    /// The lookup's name, such as `is_digit`.
    lookup: &'static str,
    /// The regex the table answers for, as its docs spell it.
    regex: &'static str,
    /// Where its characters come from.
    members: Members,
}

/// Every table, in the file's order.
const TABLES: &[Class] = &[
    Class {
        table: "DIGITS",
        lookup: "is_digit",
        regex: "\\d",
        members: Members::Measured("digits"),
    },
    Class {
        table: "WORDS",
        lookup: "is_word",
        regex: "\\w",
        members: Members::Measured("words"),
    },
    Class {
        table: "SPACES",
        lookup: "is_space",
        regex: "\\s",
        members: Members::Measured("spaces"),
    },
    Class {
        table: "ALPHAS",
        lookup: "is_alpha",
        regex: "[[:alpha:]]",
        members: Members::Measured("alphas"),
    },
    Class {
        table: "UPPERS",
        lookup: "is_upper",
        regex: "\\p{upper}",
        members: Members::Measured("uppers"),
    },
    Class {
        table: "LETTERS",
        lookup: "is_letter",
        regex: "\\p{L}",
        members: Members::Categories(&["l"]),
    },
    Class {
        table: "NUMBERS",
        lookup: "is_number",
        regex: "\\p{N}",
        members: Members::Categories(&["n"]),
    },
    Class {
        table: "MARKS",
        lookup: "is_mark",
        regex: "\\p{M}",
        members: Members::Categories(&["m"]),
    },
    Class {
        table: "TITLE_UPPERS",
        lookup: "is_title_or_upper",
        regex: "[\\p{Lt}\\p{Lu}]",
        members: Members::Categories(&["lt", "lu"]),
    },
    Class {
        table: "LOWER_OTHERS",
        lookup: "is_lower_or_other_letter",
        regex: "[\\p{Lo}\\p{Nl}\\p{Ll}]",
        members: Members::Categories(&["lo", "nl", "ll"]),
    },
    Class {
        table: "SYMBOLS",
        lookup: "is_symbol",
        regex: "[\\p{Sm}\\p{So}]",
        members: Members::Categories(&["sm", "so"]),
    },
    Class {
        table: "LOWERS",
        lookup: "is_lower",
        regex: "\\p{Ll}",
        members: Members::Categories(&["ll"]),
    },
    Class {
        table: "TITLES",
        lookup: "is_title",
        regex: "\\p{Lt}",
        members: Members::Categories(&["lt"]),
    },
    Class {
        table: "SYMBOLS_OR_PUNCTUATION",
        lookup: "is_symbol_or_punctuation",
        regex: "[\\p{S}\\p{P}]",
        members: Members::Categories(&["s", "p"]),
    },
    Class {
        table: "LETTER_NUMBERS",
        lookup: "is_letter_number",
        regex: "\\p{Nl}",
        members: Members::Categories(&["nl"]),
    },
    Class {
        table: "NONENCLOSING_MARKS",
        lookup: "is_nonenclosing_mark",
        regex: "[\\p{Mn}\\p{Mc}]",
        members: Members::Categories(&["mn", "mc"]),
    },
    Class {
        table: "CONNECTORS",
        lookup: "is_connector",
        regex: "\\p{Pc}",
        members: Members::Categories(&["pc"]),
    },
];

/// The sets of a facts file, by key, as its `sets` array contains them.
struct Sets(Vec<(String, Vec<Range>)>);

impl Sets {
    /// The sets of the facts file `value`, read from `path`.
    fn read(path: &str, value: &Value) -> Result<Self, Error> {
        let mut sets = Vec::new();
        for set in array(path, value, "sets")? {
            let key = set
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| Error::FactShape {
                    path: path.to_owned(),
                    detail: "a set has no key",
                })?;
            let ranges = ranges(path, array(path, set, "ranges")?)?;
            sets.push((key.to_owned(), ranges));
        }
        Ok(Self(sets))
    }

    /// The ranges of the set with `key`.
    fn get(&self, path: &str, key: &str) -> Result<&[Range], Error> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, ranges)| ranges.as_slice())
            .ok_or_else(|| Error::FactEntry {
                path: path.to_owned(),
                key: key.to_owned(),
                detail: "missing set",
            })
    }
}

/// The table file, generated from the facts under `root`.
pub(crate) fn file(root: &Path) -> Result<File, Error> {
    let classes = read(root, CLASSES)?;
    let points = ranges(CLASSES, array(CLASSES, &classes, "points")?)?;
    let measured = Sets::read(CLASSES, &classes)?;
    let categories = Sets::read(UNICODE_SETS, &read(root, UNICODE_SETS)?)?;
    let mut lines: Vec<String> = DOCS.iter().map(|line| format!("//! {line}")).collect();
    lines.push(String::new());
    lines.push("use super::contains;".to_owned());
    for class in TABLES {
        let members = match class.members {
            Members::Measured(key) => measured.get(CLASSES, key)?.to_vec(),
            Members::Categories(keys) => {
                let mut union = Vec::new();
                for key in keys {
                    union.extend_from_slice(categories.get(UNICODE_SETS, key)?);
                }
                union
            }
        };
        lines.push(String::new());
        lines.push(format!(
            "/// The non-ASCII characters `{}` matches.",
            class.regex
        ));
        lines.push(format!("const {}: &[(u32, u32)] = &[", class.table));
        for (lo, hi) in within(members, &points) {
            lines.push(format!("    (0x{lo:x}, 0x{hi:x}),"));
        }
        lines.push("];".to_owned());
    }
    for class in TABLES {
        lines.push(String::new());
        lines.push(format!(
            "/// The regex `{}` for a non-ASCII character.",
            class.regex
        ));
        lines.push(format!(
            "pub(super) fn {}(c: char) -> bool {{",
            class.lookup
        ));
        lines.push(format!("    contains({}, c)", class.table));
        lines.push("}".to_owned());
    }
    let mut text = header("codegen/src/classes.rs", "oracle/facts/");
    for line in lines {
        text.push_str(&line);
        text.push('\n');
    }
    Ok(File {
        path: PATH.to_owned(),
        text,
    })
}

/// The characters of `members` that `points` hold, as sorted ranges, with
/// overlapping and adjacent ranges joined.
fn within(members: Vec<Range>, points: &[Range]) -> Vec<Range> {
    let mut clipped: Vec<Range> = members
        .into_iter()
        .flat_map(|(lo, hi)| {
            points.iter().filter_map(move |&(start, end)| {
                let (from, to) = (lo.max(start), hi.min(end));
                (from <= to).then_some((from, to))
            })
        })
        .collect();
    clipped.sort_unstable();
    let mut joined: Vec<Range> = Vec::with_capacity(clipped.len());
    for (lo, hi) in clipped {
        match joined.last_mut() {
            Some(last) if lo <= last.1.saturating_add(1) => last.1 = last.1.max(hi),
            Some(_) | None => joined.push((lo, hi)),
        }
    }
    joined
}

#[cfg(test)]
mod tests;
