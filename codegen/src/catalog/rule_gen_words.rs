//! Packed bitmask `words.rs` generator for `tex`, `latex`, and `objective_c`.

use std::{collections::BTreeMap, fmt::Write as _};

use indoc::{formatdoc, indoc};
use nishiki::unstable::codegen::tables::Tables;

use crate::{File, error::Error, words::expand};

/// How one word list is sliced out of a pattern's regex.
enum Slice {
    /// Whole regex bounded by `prefix` and `suffix`.
    Inside(&'static str, &'static str),
    /// First substring between `open` and `close`.
    Between(&'static str, &'static str),
}

/// One bitflag word list in a `words.rs` table.
struct WordListSpec {
    /// Bitflag constant name, such as `"CONTROL"`.
    name: &'static str,
    /// Doc comment text.
    doc: &'static str,
    /// Pattern id in `Tables::patterns`.
    pattern_id: &'static str,
    /// How to extract the alternation body from the pattern's regex.
    slice: Slice,
}

/// Generates `crates/nishiki-langs/src/<language>/words.rs` when `language` has
/// packed word lists.
pub(super) fn words_file(
    language: &str,
    grammar: &str,
    tables: &Tables,
) -> Result<Option<File>, Error> {
    let specs: &[WordListSpec] = match language {
        "tex" => TEX_WORDS,
        "latex" => LATEX_WORDS,
        "objective_c" => OBJECTIVE_C_WORDS,
        _ => return Ok(None),
    };
    if language == "objective_c" {
        let primary = extract(
            tables,
            "CCFunctionCall",
            &Slice::Between(r"(?!(?:", r")\s*\()"),
        )?;
        let other = extract(
            tables,
            "CFunctionCallInnardsAt5",
            &Slice::Between(r"(?!(?:", r")\s*\()"),
        )?;
        if primary != other {
            return Err(Error::Shape(
                "CFunctionCallInnardsAt5: another excluded list".to_owned(),
            ));
        }
    }
    let mut masks: BTreeMap<String, u32> = BTreeMap::new();
    for (index, spec) in specs.iter().enumerate() {
        let body = extract(tables, spec.pattern_id, &spec.slice)?;
        let bit = 1u32 << index;
        for word in expand(body)? {
            let valid = !word.text.is_empty()
                && word
                    .text
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_');
            if !valid {
                return Err(Error::GrammarShape {
                    language: spec.name.to_owned(),
                    subject: word.text,
                    detail: "is not one word",
                });
            }
            *masks.entry(word.text).or_insert(0) |= bit;
        }
    }
    let text = render_words_file(grammar, specs, &masks)?;
    Ok(Some(File {
        path: format!("crates/nishiki-langs/src/{language}/words.rs"),
        text,
    }))
}

/// Extracts a slice from `pattern_id`'s regex in `tables`.
fn extract<'a>(tables: &'a Tables, pattern_id: &str, slice: &Slice) -> Result<&'a str, Error> {
    let regex = tables
        .patterns
        .iter()
        .find(|p| p.id == pattern_id)
        .map(|p| p.regex.as_str())
        .ok_or_else(|| Error::GrammarShape {
            language: "rule_gen_words".to_owned(),
            subject: pattern_id.to_owned(),
            detail: "missing expression",
        })?;
    match *slice {
        Slice::Inside(head, tail) => regex
            .strip_prefix(head)
            .and_then(|rest| rest.strip_suffix(tail))
            .ok_or_else(|| Error::GrammarShape {
                language: pattern_id.to_owned(),
                subject: head.to_owned(),
                detail: "regex does not match expected head/tail",
            }),
        Slice::Between(open, close) => {
            let (_, after) = regex.split_once(open).ok_or_else(|| Error::GrammarShape {
                language: pattern_id.to_owned(),
                subject: open.to_owned(),
                detail: "missing opening delimiter",
            })?;
            let (body, _) = after.split_once(close).ok_or_else(|| Error::GrammarShape {
                language: pattern_id.to_owned(),
                subject: close.to_owned(),
                detail: "missing closing delimiter",
            })?;
            Ok(body)
        }
    }
}

/// Formats `words.rs` (`WORD_BYTES`, `WORD_ENDS`, `WORD_LISTS`, and bitflags)
/// staying strictly within 100 columns.
fn render_words_file(
    grammar: &str,
    specs: &[WordListSpec],
    masks: &BTreeMap<String, u32>,
) -> Result<String, Error> {
    let mut blob_len = 0usize;
    let mut ends: Vec<u16> = Vec::with_capacity(masks.len());
    let mut list_masks: Vec<u32> = Vec::with_capacity(masks.len());
    let mut lines: Vec<String> = vec![String::new()];
    for (word, &mask) in masks {
        blob_len += word.len();
        let Ok(end_u16) = u16::try_from(blob_len) else {
            return Err(Error::BoundsExceeded {
                context: grammar.to_owned(),
                what: "word bytes do not fit u16 ends",
                actual: blob_len,
                limit: usize::from(u16::MAX),
            });
        };
        ends.push(end_u16);
        list_masks.push(mask);
        if let Some(last) = lines.last_mut()
            && last.len() + word.len() > 90
        {
            lines.push(String::new());
        }
        if let Some(last) = lines.last_mut() {
            last.push_str(word);
        }
    }
    let mut ends_body = String::new();
    write_wrapped_entries(&mut ends_body, ends.iter().map(ToString::to_string));
    let mut lists_body = String::new();
    write_wrapped_entries(
        &mut lists_body,
        list_masks
            .iter()
            .map(|&m| format!("0x{:04x}_{:04x}", (m >> 16) & 0xffff, m & 0xffff)),
    );
    let mut out = String::with_capacity(blob_len * 2 + masks.len() * 20 + 512);
    let head = formatdoc! {
        "
            // @generated by codegen/src/catalog.rs from tests/engine/grammars/{grammar}.json.
            // Regenerate with `mise run codegen`; do not edit.
            //! The words of the grammar's long alternations, sorted, with the lists
            //! each belongs to.

        "
    };
    out.push_str(&head);
    for (index, spec) in specs.iter().enumerate() {
        let _ = writeln!(out, "/// {}", spec.doc);
        let _ = writeln!(out, "pub(super) const {}: u32 = 1 << {index};", spec.name);
    }
    out.push('\n');
    out.push_str(indoc! {"
        /// Every word of the lists, sorted by its bytes, end to end.
        pub(super) static WORD_BYTES: &[u8] = concat!(
    "});
    for line in &lines {
        let _ = writeln!(out, r#"    "{line}","#);
    }
    let mid = formatdoc! {
        "
            ).as_bytes();

            /// Where each word of [`WORD_BYTES`] ends: word `k` runs from the end of
            /// word `k - 1` to `WORD_ENDS[k]`.
            pub(super) static WORD_ENDS: [u16; {count}] = [
        ",
        count = ends.len(),
    };
    out.push_str(&mid);
    out.push_str(&ends_body);
    let tail = formatdoc! {
        "
            ];

            /// The lists each word of [`WORD_BYTES`] belongs to, in the same order.
            pub(super) static WORD_LISTS: [u32; {count}] = [
        ",
        count = ends.len(),
    };
    out.push_str(&tail);
    out.push_str(&lists_body);
    out.push_str("];\n");
    Ok(out)
}

/// Writes comma-separated entries packed into 4-space indented lines <= 100
/// columns.
fn write_wrapped_entries(out: &mut String, entries: impl IntoIterator<Item = String>) {
    let mut line = String::from("    ");
    for entry in entries {
        let sep = if line.len() == 4 { "" } else { " " };
        if line.len() > 4 && line.len() + sep.len() + entry.len() >= 100 {
            out.push_str(&line);
            out.push('\n');
            line.clear();
            line.push_str("    ");
        } else {
            line.push_str(sep);
        }
        line.push_str(&entry);
        line.push(',');
    }
    if line.len() > 4 {
        out.push_str(&line);
        out.push('\n');
    }
}

/// Word lists for TeX.
const TEX_WORDS: &[WordListSpec] = &[
    WordListSpec {
        name: "CONTROL",
        doc: "The primitives `MacroControl` names: `\\else`, `\\fi`, `\\ifcase` and the rest.",
        pattern_id: "MacroControl",
        slice: Slice::Inside(r"(\\)(", r")(?![@-Za-z])"),
    },
    WordListSpec {
        name: "SYMBOL",
        doc: "The math symbols `MathContentAt3` names, such as `\\alpha` and `\\leq`.",
        pattern_id: "MathContentAt3",
        slice: Slice::Inside(r"(\\)(", r")(?![@-Za-z])"),
    },
    WordListSpec {
        name: "OPERATOR",
        doc: "The big operators `MathContentAt4` names, such as `\\sum` and `\\int`.",
        pattern_id: "MathContentAt4",
        slice: Slice::Inside(r"(\\)(", r")\b"),
    },
    WordListSpec {
        name: "FUNCTION",
        doc: "The math functions `MathContentAt5` names, such as `\\sin` and `\\log`.",
        pattern_id: "MathContentAt5",
        slice: Slice::Inside(r"(\\)(", r")\b"),
    },
];

/// Word lists for LaTeX.
const LATEX_WORDS: &[WordListSpec] = &[WordListSpec {
    name: "TEXT_SYMBOL",
    doc: "The text symbols `AllOtherMacroAt4` names, such as `\\textdollar`.",
    pattern_id: "AllOtherMacroAt4",
    slice: Slice::Inside(r"(\\)(", r")\b"),
}];

/// Word lists for Objective-C.
const OBJECTIVE_C_WORDS: &[WordListSpec] = &[
    WordListSpec {
        name: "LEOPARD_FUNCTION",
        doc: "The Cocoa functions Leopard added, of `AnonymousPattern18`.",
        pattern_id: "AnonymousPattern18",
        slice: Slice::Inside(r"(\s*)\b(", r")\b"),
    },
    WordListSpec {
        name: "FUNCTION",
        doc: "The Cocoa functions of `AnonymousPattern19`.",
        pattern_id: "AnonymousPattern19",
        slice: Slice::Inside(r"(\s*)\b(", r")\b"),
    },
    WordListSpec {
        name: "LEOPARD_CLASS",
        doc: "The Cocoa classes Leopard added, of `AnonymousPattern20`.",
        pattern_id: "AnonymousPattern20",
        slice: Slice::Inside(r"\b", r"\b"),
    },
    WordListSpec {
        name: "CLASS",
        doc: "The Cocoa classes of `AnonymousPattern21`.",
        pattern_id: "AnonymousPattern21",
        slice: Slice::Inside(r"\b", r"\b"),
    },
    WordListSpec {
        name: "LEOPARD_TYPE",
        doc: "The Cocoa types Leopard added, of `AnonymousPattern22`.",
        pattern_id: "AnonymousPattern22",
        slice: Slice::Inside(r"\b", r"\b"),
    },
    WordListSpec {
        name: "QUARTZ_CLASS",
        doc: "The Quartz classes of `AnonymousPattern23`.",
        pattern_id: "AnonymousPattern23",
        slice: Slice::Inside(r"\b", r"\b"),
    },
    WordListSpec {
        name: "QUARTZ_TYPE",
        doc: "The Quartz types of `AnonymousPattern24`.",
        pattern_id: "AnonymousPattern24",
        slice: Slice::Inside(r"\b", r"\b"),
    },
    WordListSpec {
        name: "TYPE",
        doc: "The Cocoa types of `AnonymousPattern25`.",
        pattern_id: "AnonymousPattern25",
        slice: Slice::Inside(r"\b", r"\b"),
    },
    WordListSpec {
        name: "CONSTANT",
        doc: "The Cocoa constants of `AnonymousPattern26`.",
        pattern_id: "AnonymousPattern26",
        slice: Slice::Inside(r"\b", r"\b"),
    },
    WordListSpec {
        name: "LEOPARD_NOTIFICATION",
        doc: "The notifications Leopard added, of `AnonymousPattern27`.",
        pattern_id: "AnonymousPattern27",
        slice: Slice::Inside(r"\b", r"\b"),
    },
    WordListSpec {
        name: "NOTIFICATION",
        doc: "The notifications of `AnonymousPattern28`.",
        pattern_id: "AnonymousPattern28",
        slice: Slice::Inside(r"\b", r"\b"),
    },
    WordListSpec {
        name: "LEOPARD_CONSTANT",
        doc: "The Cocoa constants Leopard added, of `AnonymousPattern29`.",
        pattern_id: "AnonymousPattern29",
        slice: Slice::Inside(r"\b", r"\b"),
    },
    WordListSpec {
        name: "COCOA_CONSTANT",
        doc: "The Cocoa constants of `AnonymousPattern30`.",
        pattern_id: "AnonymousPattern30",
        slice: Slice::Inside(r"\b", r"\b"),
    },
    WordListSpec {
        name: "PROTOCOL",
        doc: "The Cocoa protocols of `ProtocolListAt0`.",
        pattern_id: "ProtocolListAt0",
        slice: Slice::Inside(r"\b", r"\b"),
    },
    WordListSpec {
        name: "C99_FUNCTION",
        doc: "The C library functions of `CFunctionsAt0`.",
        pattern_id: "CFunctionsAt0",
        slice: Slice::Inside(r"(\s*)\b(", r")\b"),
    },
    WordListSpec {
        name: "MAC_TYPE",
        doc: "The Mac Classic types of `CLangAt29`.",
        pattern_id: "CLangAt29",
        slice: Slice::Inside(r"\b(", r")\b"),
    },
    WordListSpec {
        name: "STORAGE",
        doc: "The storage types of `CStorageTypesAt1`.",
        pattern_id: "CStorageTypesAt1",
        slice: Slice::Inside(r"(?-im:(?<!\w)(?:", r")(?!\w))"),
    },
    WordListSpec {
        name: "MEMBER_EXCLUDED",
        doc: "The words a member name of `CMemberAccess` may not start with.",
        pattern_id: "CMemberAccess",
        slice: Slice::Between(r"\b((?!", r")[A-Z_a-z]"),
    },
    WordListSpec {
        name: "CALL_EXCLUDED",
        doc: "The words before `(` that are no function call to `CLangAt33`.",
        pattern_id: "CLangAt33",
        slice: Slice::Between(r"(?!\s*(?:", r")\s*\()"),
    },
    WordListSpec {
        name: "DEFINE_EXCLUDED",
        doc: "The words before `(` that are no call in `#define` contents.",
        pattern_id: "CPreprocessorRuleDefineLineContentsAt4",
        slice: Slice::Between(r"(?!(?:", r")\s*\()"),
    },
    WordListSpec {
        name: "FUNCTION_EXCLUDED",
        doc: "The words before `(` excluded from C function calls.",
        pattern_id: "CCFunctionCall",
        slice: Slice::Between(r"(?!(?:", r")\s*\()"),
    },
];
