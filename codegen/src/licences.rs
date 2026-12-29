//! Licence checks against `oracle/licences.ts`.
//!
//! Grammars listed under `testData` in `oracle/licences.ts` live under
//! `tests/engine/grammars/` for checks only and carry no entry in
//! `THIRD-PARTY-NOTICES.md`.
//! Shipped table generators refuse any grammar listed there.

use std::{collections::BTreeSet, fs, path::Path};

use crate::error::Error;

/// Repository-relative path to the grammar licence ledger.
const LICENCES: &str = "oracle/licences.ts";

/// Returns every grammar name listed in `export const testData` of
/// `oracle/licences.ts`.
pub(crate) fn test_data_grammars(root: &Path) -> Result<BTreeSet<String>, Error> {
    let path = root.join(LICENCES);
    let text = fs::read_to_string(&path).map_err(|source| Error::Io { path, source })?;
    parse_test_only_grammars(&text)
}

/// Refuses `grammar` when it appears in the parsed `testData` set.
pub(crate) fn ensure_shippable(test_only: &BTreeSet<String>, grammar: &str) -> Result<(), Error> {
    if test_only.contains(grammar) {
        return Err(Error::TestDataGrammar {
            grammar: grammar.to_owned(),
            licences: LICENCES,
        });
    }
    Ok(())
}

/// Parses top-level entry keys inside `export const testData: ... = { ... };`.
fn parse_test_only_grammars(text: &str) -> Result<BTreeSet<String>, Error> {
    let mut lines = text.lines();
    let mut found = false;
    for line in &mut lines {
        if line.starts_with("export const testData:") {
            found = true;
            break;
        }
    }
    if !found {
        return Err(Error::FactShape {
            path: LICENCES.to_owned(),
            detail: "missing `testData`",
        });
    }
    let mut names = BTreeSet::new();
    for line in lines {
        if line.starts_with("};") {
            return Ok(names);
        }
        let Some(rest) = line.strip_prefix("  ") else {
            continue;
        };
        if rest.starts_with(' ') || rest.starts_with("//") || rest.is_empty() {
            continue;
        }
        let Some((raw_key, _)) = rest.split_once(':') else {
            continue;
        };
        let key = raw_key.trim().trim_matches('"');
        if !key.is_empty() {
            names.insert(key.to_owned());
        }
    }
    Err(Error::FactShape {
        path: LICENCES.to_owned(),
        detail: "unterminated `testData` block",
    })
}

#[cfg(test)]
mod tests {
    use super::{ensure_shippable, test_data_grammars};
    use crate::root;

    #[test]
    fn test_data_grammars_rejects_test_only_and_allows_shipped() {
        let root = root().expect("repo root");
        let test_only = test_data_grammars(&root).expect("parse licences.ts");
        assert_eq!(
            (test_only.contains("abap"), test_only.contains("proto")),
            (true, false)
        );
        assert!(ensure_shippable(&test_only, "proto").is_ok());
        assert!(ensure_shippable(&test_only, "abap").is_err());
    }
}
