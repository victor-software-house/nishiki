//! Regression tests for multi-document and large-file memory layout cuts
//! (`openspec/changes/multi-doc-memory/proposal.md`).

use std::mem::size_of;

use indoc::indoc;
use nishiki::{Document, Highlighter, Language, Until, themes};

#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<Document<Language>>() <= 2_560);
#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<Highlighter<Language>>() <= 2_176);

#[test]
fn shrink_to_fit_releases_scratch_and_subsequent_edits_stay_exact() {
    let mut doc = Document::new(Language::Python, themes::GITHUB_DARK.clone());
    doc.push_str(indoc! {r#"
        def greet(name):
            return f"hi {name}"
    "#});
    doc.finish();
    doc.lex(Until::End);
    doc.shrink_to_fit();
    assert_eq!(doc.line_count(), 3);

    // Editing after shrink_to_fit lazily re-warms scratch and matches fresh
    // lexing.
    assert!(doc.replace(4..9, "hello").is_ok());
    doc.lex(Until::End);

    let mut fresh = Document::new(Language::Python, themes::GITHUB_DARK.clone());
    fresh.push_str(doc.text());
    fresh.finish();
    fresh.lex(Until::End);

    assert_eq!(doc.line_count(), fresh.line_count());
    for index in 0..doc.line_count() {
        let got_line = doc.line(index);
        let want_line = fresh.line(index);
        assert_eq!(
            got_line.map(|line| line.styled().collect::<Vec<_>>()),
            want_line.map(|line| line.styled().collect::<Vec<_>>()),
            "mismatch on line {index}"
        );
    }
}
