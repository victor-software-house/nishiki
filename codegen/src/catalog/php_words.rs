//! Word-table extraction and rule-pattern collapsing for the PHP family
//! (`php`, `blade`, `hack`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use nishiki::unstable::codegen::tables::Tables;

use crate::{error::Error, format};

/// One word-list table configured for a PHP-family grammar.
#[derive(Clone, Copy)]
pub(super) struct WordTableSpec {
    /// Rust `Table` variant name, such as `"Support"` or `"SupportHead"`.
    pub name: &'static str,
    /// Repository key containing the word-list patterns, such as `"support"`.
    pub key: &'static str,
    /// Case-insensitive (`(?i)`) when `true`.
    pub fold: bool,
    /// Optional leading backslash (`(\\)?`) when `true`.
    pub slash: bool,
    /// Matches arbitrary nesting depths (`Key(At\d+)*`) when `true`.
    pub deep: bool,
}

/// Parsed word-list regex metadata.
struct ParsedWordList {
    fold: bool,
    slash: bool,
    body: String,
    words: Vec<String>,
}

/// Resolved word table paired with its pattern indices in `Tables::patterns`.
pub(super) struct ResolvedTable {
    pub spec: WordTableSpec,
    pub pattern_indices: Vec<usize>,
    bodies: Vec<String>,
    pub words: Vec<Vec<String>>,
}

impl ResolvedTable {
    /// Maps each word in the table to the earliest list slot that owns it.
    pub(super) fn first_slots(&self) -> BTreeMap<&str, usize> {
        let mut first = BTreeMap::new();
        for (slot, list_words) in self.words.iter().enumerate() {
            for word in list_words {
                first.entry(word.as_str()).or_insert(slot);
            }
        }
        first
    }
}

/// Result of extracting word tables and collapsing consecutive list runs in
/// `tables.rules`.
pub(super) struct PhpWordPlan {
    pub tables: Vec<ResolvedTable>,
    pub by_pattern: HashMap<usize, (usize, usize)>,
    pub start_regex_overrides: HashMap<String, String>,
}

/// Extracts word tables from `tables`, collapses consecutive list runs in
/// every rule to each table's head pattern, validates standalone lists and
/// separator-word prefixes, and computes head start-regex overrides.
pub(super) fn plan_word_tables(
    language: &str,
    tables: &mut Tables,
    specs: &[WordTableSpec],
    expected_support_lists: Option<usize>,
) -> Result<PhpWordPlan, Error> {
    let parsed: Vec<Option<ParsedWordList>> = tables
        .patterns
        .iter()
        .map(|p| parse_word_list(&p.regex))
        .collect();
    let mut resolved = Vec::with_capacity(specs.len());
    let mut by_pattern: HashMap<usize, (usize, usize)> = HashMap::new();
    for (table_idx, &spec) in specs.iter().enumerate() {
        let prefix = format::pascal_key(spec.key);
        let mut pattern_indices = Vec::new();
        let mut bodies = Vec::new();
        let mut words = Vec::new();
        for (pat_idx, pattern) in tables.patterns.iter().enumerate() {
            if !matches_key_id(
                &pattern.id,
                &prefix,
                if spec.deep { KeyDepth::Any } else { KeyDepth::One },
            ) {
                continue;
            }
            if let Some(Some(list)) = parsed.get(pat_idx)
                && list.fold == spec.fold
                && list.slash == spec.slash
            {
                let slot = pattern_indices.len();
                by_pattern.insert(pat_idx, (table_idx, slot));
                pattern_indices.push(pat_idx);
                bodies.push(list.body.clone());
                words.push(list.words.clone());
            }
        }
        if pattern_indices.is_empty() {
            return Err(Error::GrammarShape {
                language: language.to_owned(),
                subject: spec.name.to_owned(),
                detail: "no word lists matched",
            });
        }
        resolved.push(ResolvedTable {
            spec,
            pattern_indices,
            bodies,
            words,
        });
    }
    if let Some(expected) = expected_support_lists {
        let actual = resolved.first().map_or(0, |t| t.pattern_indices.len());
        if actual != expected {
            return Err(Error::BoundsExceeded {
                context: language.to_owned(),
                what: "Support word list count mismatch",
                actual,
                limit: expected,
            });
        }
    }
    collapse_and_validate(language, tables, &resolved, &by_pattern)?;
    let start_regex_overrides = build_start_regex_overrides(language, tables, &resolved)?;
    Ok(PhpWordPlan {
        tables: resolved,
        by_pattern,
        start_regex_overrides,
    })
}

fn build_start_regex_overrides(
    language: &str,
    tables: &Tables,
    resolved: &[ResolvedTable],
) -> Result<HashMap<String, String>, Error> {
    let mut overrides = HashMap::new();
    for table in resolved {
        let &head_idx = table
            .pattern_indices
            .first()
            .ok_or_else(|| Error::GrammarShape {
                language: language.to_owned(),
                subject: table.spec.name.to_owned(),
                detail: "word table has no patterns",
            })?;
        let head = tables
            .patterns
            .get(head_idx)
            .ok_or_else(|| Error::BoundsExceeded {
                context: language.to_owned(),
                what: "head pattern index out of bounds",
                actual: head_idx,
                limit: tables.patterns.len(),
            })?;
        let head_body = table.bodies.first().ok_or_else(|| Error::GrammarShape {
            language: language.to_owned(),
            subject: table.spec.name.to_owned(),
            detail: "word table has no bodies",
        })?;
        let lead_len = head
            .regex
            .len()
            .checked_sub(head_body.len() + 2)
            .ok_or_else(|| Error::GrammarShape {
                language: language.to_owned(),
                subject: head.id.clone(),
                detail: "word table regex shorter than body",
            })?;
        let lead = head
            .regex
            .get(..lead_len)
            .ok_or_else(|| Error::GrammarShape {
                language: language.to_owned(),
                subject: head.id.clone(),
                detail: "word table lead not on UTF-8 boundary",
            })?;
        let joined = table.bodies.join("|");
        overrides.insert(head.id.clone(), format!(r"{lead}(?:{joined})\b"));
    }
    Ok(overrides)
}

/// Collapses consecutive table lists in every rule and checks standalone lists
/// and separator-word prefixes.
fn collapse_and_validate(
    language: &str,
    tables: &mut Tables,
    resolved: &[ResolvedTable],
    by_pattern: &HashMap<usize, (usize, usize)>,
) -> Result<(), Error> {
    for (table_idx, table) in resolved.iter().enumerate() {
        let ids = &table.pattern_indices;
        let &head = ids.first().ok_or_else(|| Error::GrammarShape {
            language: language.to_owned(),
            subject: table.spec.name.to_owned(),
            detail: "word table has no patterns",
        })?;
        let first = table.first_slots();
        for rule in &mut tables.rules {
            if let Some(from) = rule.patterns.iter().position(|&idx| idx == head) {
                let end = from + ids.len();
                if rule.patterns.get(from..end) != Some(ids.as_slice()) {
                    return Err(Error::GrammarShape {
                        language: language.to_owned(),
                        subject: rule.id.clone(),
                        detail: "holds word lists out of order",
                    });
                }
                rule.patterns.drain((from + 1)..end);
            }
            for &pat_idx in &rule.patterns {
                let Some(&(t, slot)) = by_pattern.get(&pat_idx) else {
                    continue;
                };
                if t != table_idx || pat_idx == head {
                    continue;
                }
                if let Some(word) = table.words.get(slot).and_then(|list| {
                    list.iter()
                        .find(|word| first.get(word.as_str()) != Some(&slot))
                }) {
                    return Err(Error::GrammarShape {
                        language: language.to_owned(),
                        subject: word.clone(),
                        detail: "standalone word list is shadowed",
                    });
                }
            }
        }
        for word in first.keys() {
            if let Some((prefix, _)) = word.split_once(['\\', '-'])
                && first.contains_key(prefix)
            {
                return Err(Error::GrammarShape {
                    language: language.to_owned(),
                    subject: (*word).to_owned(),
                    detail: "starts with an earlier word",
                });
            }
        }
    }
    Ok(())
}

/// How deep under its key a pattern may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyDepth {
    /// Any number of `At` suffixes.
    Any,
    /// At most one.
    One,
}

/// Matches `^<prefix>(At\d+)?$`, or `^<prefix>(At\d+)*$` at
/// [`KeyDepth::Any`].
fn matches_key_id(id: &str, prefix: &str, depth: KeyDepth) -> bool {
    let Some(mut rest) = id.strip_prefix(prefix) else {
        return false;
    };
    let mut segments = 0_usize;
    while let Some(after_at) = rest.strip_prefix("At") {
        let after_digits = after_at.trim_start_matches(|c: char| c.is_ascii_digit());
        if after_digits.len() == after_at.len() {
            return false;
        }
        rest = after_digits;
        segments += 1;
        if depth == KeyDepth::One && segments > 1 {
            return false;
        }
    }
    rest.is_empty()
}

/// Parses `^(\(\?i\))?(\(\\\\\)\?)?\\b(.*)\\b$` into its deduplicated word
/// list.
fn parse_word_list(regex: &str) -> Option<ParsedWordList> {
    let (fold, rest) = regex
        .strip_prefix("(?i)")
        .map_or((false, regex), |rest| (true, rest));
    let (slash, rest) = rest
        .strip_prefix(r"(\\)?")
        .map_or((false, rest), |rest| (true, rest));
    let body = rest.strip_prefix(r"\b")?.strip_suffix(r"\b")?;
    let expanded = expand_php_words(body)?;
    if expanded.iter().any(|word| !is_php_word(word)) {
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut words = Vec::new();
    for word in expanded {
        let normalized = if fold { word.to_ascii_lowercase() } else { word };
        if seen.insert(normalized.clone()) {
            words.push(normalized);
        }
    }
    Some(ParsedWordList {
        fold,
        slash,
        body: body.to_owned(),
        words,
    })
}

/// Whether `word` matches `^[A-Za-z0-9_]+([\\-][A-Za-z0-9_]+)?$`.
fn is_php_word(word: &str) -> bool {
    let bytes = word.as_bytes();
    let is_word_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let first = bytes.iter().take_while(|&&b| is_word_byte(b)).count();
    if first == 0 {
        return false;
    }
    match bytes.get(first..) {
        Some([]) => true,
        Some([b'\\' | b'-', tail @ ..]) => {
            !tail.is_empty() && tail.iter().all(|&b| is_word_byte(b))
        }
        _ => false,
    }
}

/// Recursive-descent parser for PHP word-list regex bodies.
struct WordParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl WordParser<'_> {
    fn alt(&mut self) -> Option<Vec<String>> {
        let mut out = self.seq()?;
        while self.bytes.get(self.pos) == Some(&b'|') {
            self.pos += 1;
            out.extend(self.seq()?);
        }
        Some(out)
    }

    fn seq(&mut self) -> Option<Vec<String>> {
        let mut acc = vec![String::new()];
        while let Some(&b) = self.bytes.get(self.pos) {
            if b == b'|' || b == b')' {
                break;
            }
            let mut atom = self.atom(b)?;
            if self.bytes.get(self.pos) == Some(&b'?') {
                self.pos += 1;
                if self.bytes.get(self.pos) == Some(&b'?') {
                    self.pos += 1;
                }
                atom.push(String::new());
            }
            let mut next = Vec::with_capacity(acc.len().saturating_mul(atom.len()));
            for prefix in &acc {
                for piece in &atom {
                    let mut combined = String::with_capacity(prefix.len() + piece.len());
                    combined.push_str(prefix);
                    combined.push_str(piece);
                    next.push(combined);
                    if next.len() > 100_000 {
                        return None;
                    }
                }
            }
            acc = next;
        }
        Some(acc)
    }

    fn atom(&mut self, b: u8) -> Option<Vec<String>> {
        match b {
            b'(' => {
                self.pos += 1;
                if self.bytes.get(self.pos..self.pos + 2) == Some(b"?:") {
                    self.pos += 2;
                }
                let inner = self.alt()?;
                if self.bytes.get(self.pos) != Some(&b')') {
                    return None;
                }
                self.pos += 1;
                Some(inner)
            }
            b'[' => self.char_class(),
            b'\\' => {
                let next = *self.bytes.get(self.pos + 1)?;
                self.pos += 2;
                if next == b'G' {
                    Some(Vec::new())
                } else if next.is_ascii_alphanumeric() {
                    None
                } else {
                    Some(vec![char::from(next).to_string()])
                }
            }
            b'*' | b'+' | b'{' | b'.' | b'^' | b'$' => None,
            _ => {
                self.pos += 1;
                Some(vec![char::from(b).to_string()])
            }
        }
    }

    fn char_class(&mut self) -> Option<Vec<String>> {
        let start = self.pos + 1;
        let rest = self.bytes.get(start..)?;
        let rel = rest.iter().position(|&b| b == b']')?;
        let body = rest.get(..rel)?;
        self.pos = start + rel + 1;
        if body.iter().any(|&b| b == b'\\' || b == b'^') {
            return None;
        }
        let mut out = Vec::new();
        let mut slice = body;
        while let Some((&first, tail)) = slice.split_first() {
            if let [b'-', end, after @ ..] = tail {
                for c in first..=*end {
                    out.push(char::from(c).to_string());
                }
                slice = after;
            } else {
                out.push(char::from(first).to_string());
                slice = tail;
            }
        }
        Some(out)
    }
}

/// Expands a word-list regex body made of literals, groups, alternations,
/// `?`/`??`, simple ASCII classes, and `\G` (which produces an empty branch).
fn expand_php_words(src: &str) -> Option<Vec<String>> {
    let mut parser = WordParser {
        bytes: src.as_bytes(),
        pos: 0,
    };
    let words = parser.alt()?;
    (parser.pos == src.len()).then_some(words)
}
