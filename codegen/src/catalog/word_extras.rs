//! Word-list constants embedded in `grammar.rs` (Batchfile, Elixir, GDScript,
//! Visual Basic) and standalone `words.rs` tables (Common Lisp).

use std::{
    array,
    collections::{BTreeSet, HashSet},
    fmt::Write as _,
};

use indoc::indoc;
use nishiki::unstable::codegen::{
    starts::{BackrefStart, takes_one_blank},
    tables::Tables,
};
use proc_macro2::Literal;
use quote::quote;

use crate::{File, emit::tokens::append_blocks, error::Error, words::expand};

const VB_BUCKETS_HEADER: &str = indoc!(
    r"
        /// A word list split by first letter `a` to `z`, lowercase in grammar order.
        pub(crate) type Buckets = [&'static [&'static [u8]]; 26];

    "
);

/// Extra Rust code inserted right after `Pattern::definition` in `grammar.rs`.
pub(super) fn extra_after_patterns(language: &str, tables: &Tables) -> Result<String, Error> {
    match language {
        "bat" => bat_words(tables),
        "elixir" => elixir_words(tables),
        "gdscript" => gdscript_words(tables),
        "vb" => vb_words(tables),
        _ => Ok(String::new()),
    }
}

/// Extra generated files beyond `scope.rs` and `grammar.rs`.
pub(super) fn extra_files(language: &str, tables: &Tables) -> Result<Vec<File>, Error> {
    match language {
        "common_lisp" => Ok(vec![common_lisp_words(tables)?]),
        _ => Ok(Vec::new()),
    }
}

/// Looks up pattern `id`'s regex in `tables`.
fn pattern_regex<'a>(tables: &'a Tables, id: &str) -> Result<&'a str, Error> {
    tables
        .patterns
        .iter()
        .find(|pattern| pattern.id == id)
        .map(|pattern| pattern.regex.as_str())
        .ok_or_else(|| Error::GrammarShape {
            language: "word_extras".to_owned(),
            subject: id.to_owned(),
            detail: "missing pattern",
        })
}

/// Extracts the substring of `id`'s regex bounded by `prefix` and `suffix`.
fn cut<'a>(tables: &'a Tables, id: &str, prefix: &str, suffix: &str) -> Result<&'a str, Error> {
    let regex = pattern_regex(tables, id)?;
    regex
        .strip_prefix(prefix)
        .and_then(|rest| rest.strip_suffix(suffix))
        .ok_or_else(|| Error::GrammarShape {
            language: "word_extras".to_owned(),
            subject: id.to_owned(),
            detail: "regex changed shape",
        })
}

/// Expands an alternation body in order, deduplicating while preserving first
/// occurrence.
fn expand_ordered(body: &str) -> Result<Vec<String>, Error> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for word in expand(body)? {
        if seen.insert(word.text.clone()) {
            out.push(word.text);
        }
    }
    Ok(out)
}

/// Formats one byte literal `b"..."` with `\` and `"` escaped.
fn push_byte_lit(out: &mut String, word: &str) {
    out.push_str(r#"b""#);
    for ch in word.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    out.push('"');
}

/// Appends a byte-slice array literal `&[...]` wrapped to stay within 100
/// columns, with base indentation `indent`.
fn write_byte_slice(out: &mut String, words: &[String], col: usize, indent: &str) {
    if words.is_empty() {
        out.push_str("&[]");
        return;
    }
    let single_len: usize = words
        .iter()
        .map(|w| 3 + w.len() + w.matches(['\\', '"']).count())
        .sum::<usize>()
        + words.len().saturating_sub(1) * 2
        + 3;
    if col + single_len < 100 {
        out.push_str("&[");
        for (i, word) in words.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            push_byte_lit(out, word);
        }
        out.push(']');
        return;
    }
    out.push_str("&[\n");
    let item_indent = format!("{indent}    ");
    let mut line = String::from(&item_indent);
    for word in words {
        let mut lit = String::with_capacity(word.len() + 4);
        push_byte_lit(&mut lit, word);
        let sep = if line.len() == item_indent.len() { "" } else { " " };
        if line.len() > item_indent.len() && line.len() + sep.len() + lit.len() >= 100 {
            out.push_str(&line);
            out.push('\n');
            line.clear();
            line.push_str(&item_indent);
        } else {
            line.push_str(sep);
        }
        line.push_str(&lit);
        line.push(',');
    }
    if line.len() > item_indent.len() {
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str(indent);
    out.push(']');
}

/// Appends a top-level `const NAME: &[&[u8]] = ...;` item into `out`.
fn write_const_list(out: &mut String, vis: &str, name: &str, doc: &str, words: &[String]) {
    let _ = writeln!(out, "/// {doc}");
    let head = format!("{vis} const {name}: &[&[u8]] = ");
    out.push_str(&head);
    write_byte_slice(out, words, head.len(), "");
    let _ = writeln!(out, ";\n");
}

/// Batchfile's `COMMANDS`, `COMMAND_PAIRS`, and `LONGEST_COMMAND`.
fn bat_words(tables: &Tables) -> Result<String, Error> {
    let body = cut(tables, "CommandsAt0", r"(?<=^|[@\s])(?i:", r")(?=$|\s)")?;
    let all: Vec<String> = expand(body)?.into_iter().map(|w| w.text).collect();
    for word in &all {
        let valid = word.split(' ').count() <= 2
            && word.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b' ')
            });
        if !valid {
            return Err(Error::GrammarShape {
                language: "bat".to_owned(),
                subject: word.clone(),
                detail: "command changed shape",
            });
        }
    }
    let singles: Vec<String> = all
        .iter()
        .filter(|w| !w.contains(' '))
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let pairs: Vec<String> = all.iter().filter(|w| w.contains(' ')).cloned().collect();
    for pair in &pairs {
        let first = pair.split(' ').next().unwrap_or("");
        let pair_pos = all.iter().position(|w| w == pair);
        let single_pos = all.iter().position(|w| w == first);
        if let (Some(sp), Some(pp)) = (single_pos, pair_pos)
            && sp < pp
        {
            return Err(Error::ScopeClash {
                language: "bat".to_owned(),
                ident: "command hides pair".to_owned(),
                names: Box::new((first.to_owned(), pair.clone())),
            });
        }
    }
    let longest = all.iter().map(String::len).max().unwrap_or(0);
    let mut out = String::new();
    write_const_list(
        &mut out,
        "pub(crate)",
        "COMMANDS",
        "Command names of `CommandsAt0` without spaces, lowercase and sorted.",
        &singles,
    );
    write_const_list(
        &mut out,
        "pub(crate)",
        "COMMAND_PAIRS",
        "Command names of `CommandsAt0` with a space, in grammar order.",
        &pairs,
    );
    let _ = writeln!(out, "/// The longest command name, in bytes.");
    let _ = writeln!(
        out,
        "pub(crate) const LONGEST_COMMAND: usize = {longest};\n"
    );
    Ok(out)
}

/// Elixir's `GUARDS`, `KEYWORDS`, and `WORD_OPERATORS`, plus embedding end
/// verification.
fn elixir_words(tables: &Tables) -> Result<String, Error> {
    for rule in &tables.rules {
        if rule.embed.as_deref() == Some("text.html.basic") {
            let end_regex = rule
                .end
                .and_then(|idx| tables.patterns.get(idx))
                .map(|p| p.regex.as_str());
            if end_regex != Some(r#"\s*""""#) {
                return Err(Error::GrammarShape {
                    language: "elixir".to_owned(),
                    subject: rule.id.clone(),
                    detail: "HTML embedding rule has unexpected end",
                });
            }
        }
    }
    let guards_regex = pattern_regex(tables, "CoreSyntaxAt3At2")?;
    if pattern_regex(tables, "CoreSyntaxAt4At2")? != guards_regex {
        return Err(Error::Shape("elixir guard lists differ".to_owned()));
    }
    let guards = expand_ordered(cut(tables, "CoreSyntaxAt3At2", r"\b(", r")\b")?)?;
    let keywords = expand_ordered(cut(
        tables,
        "CoreSyntaxAt13",
        r"(?<!\.)\b(",
        r")\b(?![!:?])",
    )?)?;
    let ops = expand_ordered(cut(tables, "CoreSyntaxAt14", r"(?<!\.)\b(", r")\b")?)?;
    let mut out = String::new();
    write_const_list(
        &mut out,
        "pub(crate)",
        "GUARDS",
        "Functions allowed in a guard, from `CoreSyntaxAt3At2`.",
        &guards,
    );
    write_const_list(
        &mut out,
        "pub(crate)",
        "KEYWORDS",
        "Keywords of `CoreSyntaxAt13`.",
        &keywords,
    );
    write_const_list(
        &mut out,
        "pub(crate)",
        "WORD_OPERATORS",
        "Word operators of `CoreSyntaxAt14`.",
        &ops,
    );
    Ok(out)
}

/// GDScript's five keyword/annotation/builtin lists.
fn gdscript_words(tables: &Tables) -> Result<String, Error> {
    let annotations = expand_ordered(cut(tables, "Annotations", r"(@)(", r")\b")?)?;
    let builtins_body =
        cut(tables, "BuiltinClasses", r"(?<![^.]\.|:)\b(", r")\b")?.replace("??", "?");
    let builtins = expand_ordered(&builtins_body)?;
    let keywords = expand_ordered(cut(tables, "Keywords", r"\b(?:", r")\b")?)?;
    let control = expand_ordered(cut(tables, "ControlFlow", r"\b(?:", r")\b")?)?;
    let statements = expand_ordered(cut(tables, "StatementKeywordAt0", r"\b(?<!\.)(", r")\b")?)?;
    let mut out = String::new();
    write_const_list(
        &mut out,
        "pub(crate)",
        "ANNOTATIONS",
        "Annotations after `@` in `Annotations`.",
        &annotations,
    );
    write_const_list(
        &mut out,
        "pub(crate)",
        "BUILTIN_CLASSES",
        "Builtin classes of `BuiltinClasses`, with lazy `i??` expanded.",
        &builtins,
    );
    write_const_list(
        &mut out,
        "pub(crate)",
        "KEYWORDS",
        "Keywords of `Keywords`.",
        &keywords,
    );
    write_const_list(
        &mut out,
        "pub(crate)",
        "CONTROL_FLOW",
        "Keywords of `ControlFlow`.",
        &control,
    );
    write_const_list(
        &mut out,
        "pub(crate)",
        "STATEMENT_KEYWORDS",
        "Keywords of `StatementKeywordAt0`.",
        &statements,
    );
    Ok(out)
}

const VB_WORD_LISTS: &[(&str, &str, &str)] = &[
    ("CONTROL", "Control", "Control keywords of `Control`."),
    ("OPERATORS", "Operators", "Word operators of `Operators`."),
    ("STORAGE", "Storage", "Storage words of `Storage`."),
    ("MODIFIERS", "Modifiers", "Modifiers of `Modifiers`."),
    ("CONSTANTS", "Constants", "Constants of `Constants`."),
    ("ASP_CLASSES", "AspClasses", "ASP objects of `AspClasses`."),
    (
        "ASP_COLLECTIONS",
        "AspCollections",
        "ASP collections of `AspCollections`.",
    ),
    (
        "ASP_CONSTANTS",
        "AspConstants",
        "ASP properties of `AspConstants`.",
    ),
    (
        "ASP_FUNCTIONS",
        "AspFunctions",
        "ASP methods of `AspFunctions`.",
    ),
    ("ASP_EVENTS", "AspEvents", "ASP events of `AspEvents`."),
    ("FUNCTIONS", "Functions", "Functions of `Functions`."),
    ("VB_CONSTANTS", "VbConstants", "Constants of `VbConstants`."),
];

/// Visual Basic's `Buckets` alias and 12 first-letter word tables.
fn vb_words(tables: &Tables) -> Result<String, Error> {
    let mut out = String::from(VB_BUCKETS_HEADER);
    for &(const_name, id, doc) in VB_WORD_LISTS {
        let regex = pattern_regex(tables, id)?;
        let body = regex
            .strip_prefix(r"(?i:\s*\b(")
            .and_then(|r| {
                r.strip_suffix(r")\b\s*)")
                    .or_else(|| r.strip_suffix(r")\b)"))
            })
            .or_else(|| {
                regex
                    .strip_prefix(r"(?i:\b(")
                    .and_then(|r| r.strip_suffix(r")\b)"))
            })
            .ok_or_else(|| Error::GrammarShape {
                language: "vb".to_owned(),
                subject: id.to_owned(),
                detail: "regex changed shape",
            })?;
        let mut winners: Vec<String> = Vec::new();
        for piece in body.split('|') {
            let expanded = if let Some(stem) = piece.strip_suffix("??") {
                let Some((head, _)) = stem.char_indices().next_back() else {
                    return Err(Error::GrammarShape {
                        language: "vb".to_owned(),
                        subject: id.to_owned(),
                        detail: "empty ?? stem",
                    });
                };
                let short = stem.get(..head).ok_or_else(|| Error::GrammarShape {
                    language: "vb".to_owned(),
                    subject: id.to_owned(),
                    detail: "invalid ?? stem boundary",
                })?;
                vec![short.to_ascii_lowercase(), stem.to_ascii_lowercase()]
            } else {
                vec![piece.to_ascii_lowercase()]
            };
            for word in expanded {
                let hidden = winners
                    .iter()
                    .any(|prev| *prev == word || word.starts_with(&format!("{prev} ")));
                if !hidden {
                    winners.push(word);
                }
            }
        }
        let mut buckets: [Vec<String>; 26] = array::from_fn(|_| Vec::new());
        for word in winners {
            let Some(&first) = word.as_bytes().first() else {
                return Err(Error::GrammarShape {
                    language: "vb".to_owned(),
                    subject: id.to_owned(),
                    detail: "empty word",
                });
            };
            if !first.is_ascii_lowercase() {
                return Err(Error::GrammarShape {
                    language: "vb".to_owned(),
                    subject: word,
                    detail: "starts with no letter",
                });
            }
            if let Some(bucket) = buckets.get_mut(usize::from(first - b'a')) {
                bucket.push(word);
            }
        }
        let _ = writeln!(out, "/// {doc}");
        let _ = writeln!(out, "pub(crate) const {const_name}: Buckets = [");
        for bucket in &buckets {
            out.push_str("    ");
            write_byte_slice(&mut out, bucket, 5, "    ");
            out.push_str(",\n");
        }
        let _ = writeln!(out, "];\n");
    }
    Ok(out)
}

const COMMON_LISP_LOOKBEHINDS: &[&str] = &[
    r"(?i)(?<=^|[(\s])",
    r"(?i)(?<=^|[(\s]|,@|,\.?)",
    r"(?i)(?<=^|[(\s]|#')",
];
const COMMON_LISP_DELIMITER: &str = r"(?=([()\s]))";
const COMMON_LISP_WORD_PATS: &[(&str, &str)] = &[
    ("CONSTANTS", "ConstantAt0"),
    ("ACCESSORS", "FunctionAt0"),
    ("SIDE_EFFECTS", "FunctionAt1"),
    ("FUNCTIONS", "FunctionAt2"),
    ("GENERICS", "FunctionAt3"),
    ("REINITIALIZE", "FunctionAt4"),
    ("TYPE_SPECIFIERS", "FunctionAt5"),
    ("PURE_MACROS", "MacroAt0"),
    ("MACROS", "MacroAt1"),
    ("SPECIAL_FORMS", "MacroAt2"),
    ("SYMBOLS", "Symbol"),
    ("DECLARATIONS", "Declaration"),
    ("TYPES", "Type"),
    ("CLASSES", "Class"),
    ("CONDITIONS", "ConditionType"),
    ("GLOBALS", "VariableAt0"),
    ("REPL", "VariableAt1"),
];
const COMMON_LISP_HEADS: &[(&str, &str)] = &[
    ("DEF_FUNCTIONS", "DefNameAt0"),
    ("DEF_TYPES", "DefNameAt1"),
    ("DEF_CONSTANT", "DefNameAt2"),
    ("DEF_VARIABLES", "DefNameAt3"),
    ("DEF_STRUCT", "DefNameAt4"),
    ("LOCAL_FUNCTIONS", "DefNameAt5"),
];

/// Common Lisp's standalone `crates/nishiki-langs/src/common_lisp/words.rs`.
fn common_lisp_words(tables: &Tables) -> Result<File, Error> {
    for pattern in &tables.patterns {
        if takes_one_blank(&pattern.regex, BackrefStart::Quote) {
            return Err(Error::GrammarShape {
                language: "common_lisp".to_owned(),
                subject: pattern.id.clone(),
                detail: "takes one blank; needs BlankRuns::ToLast",
            });
        }
    }
    let mut entries: Vec<(&str, &str, Vec<String>)> = Vec::with_capacity(24);
    for &(const_name, id) in COMMON_LISP_WORD_PATS {
        let regex = pattern_regex(tables, id)?;
        let body = COMMON_LISP_LOOKBEHINDS
            .iter()
            .find_map(|prefix| regex.strip_prefix(prefix))
            .and_then(|rest| rest.strip_suffix(COMMON_LISP_DELIMITER))
            .ok_or_else(|| Error::GrammarShape {
                language: "common_lisp".to_owned(),
                subject: id.to_owned(),
                detail: "not a word pattern",
            })?;
        entries.push((const_name, id, common_lisp_spelled(id, body)?));
    }
    let special_body = cut(tables, "SpecialOperator", r"(?i)(\(\s*)(", r")(?=([()\s]))")?;
    entries.push((
        "SPECIAL_OPERATORS",
        "SpecialOperator",
        common_lisp_spelled("SpecialOperator", special_body)?,
    ));
    for &(const_name, id) in COMMON_LISP_HEADS {
        let regex = pattern_regex(tables, id)?;
        let body = regex
            .strip_prefix(r"(?i)(?<=^|[(\s])(")
            .and_then(|rest| rest.split_once(r")\s+").map(|(head, _)| head))
            .ok_or_else(|| Error::GrammarShape {
                language: "common_lisp".to_owned(),
                subject: id.to_owned(),
                detail: "head changed shape",
            })?;
        entries.push((const_name, id, common_lisp_spelled(id, body)?));
    }
    let longest = entries
        .iter()
        .flat_map(|(_, _, list)| list.iter().map(String::len))
        .max()
        .unwrap_or(0);
    let mut lists_body = String::new();
    for (const_name, id, list) in &entries {
        write_const_list(
            &mut lists_body,
            "pub(super)",
            const_name,
            &format!("The words of the `{id}` pattern."),
            list,
        );
    }
    let mut text = String::with_capacity(lists_body.len() + 256);
    text.push_str(indoc! {"
        // @generated by codegen/src/catalog.rs from tests/engine/grammars/common-lisp.json.
        // Regenerate with `mise run codegen`; do not edit.
    "});
    let longest_lit = Literal::usize_unsuffixed(longest);
    append_blocks(
        &mut text,
        &[
            quote!(#![doc = " The words of the grammar's word alternations, lowercase and sorted."]),
            quote! {
                #[doc = " The longest word of the lists, which sizes a lowered run."]
                pub(super) const LONGEST: usize = #longest_lit;
            },
        ],
        "common_lisp_words",
    )?;
    text.push('\n');
    text.push_str(lists_body.strip_suffix('\n').unwrap_or(&lists_body));
    text.push('\n');
    Ok(File {
        path: "crates/nishiki-langs/src/common_lisp/words.rs".to_owned(),
        text,
    })
}

/// Expands, lowercases, validates, and sorts one Common Lisp word alternation.
fn common_lisp_spelled(id: &str, source: &str) -> Result<Vec<String>, Error> {
    let mut set = BTreeSet::new();
    for word in expand(source)? {
        let lower = word.text.to_ascii_lowercase();
        let bad = lower.is_empty()
            || lower.chars().any(|c| {
                c.is_whitespace()
                    || matches!(c, '(' | ')' | '"' | '\'' | ';' | '`' | ',' | '|' | '\\')
            });
        if bad {
            return Err(Error::GrammarShape {
                language: "common_lisp".to_owned(),
                subject: format!("{id}: {lower}"),
                detail: "delimiter in word",
            });
        }
        set.insert(lower);
    }
    Ok(set.into_iter().collect())
}
