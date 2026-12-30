//! Parameterized `insta` snapshot tests for pure-Rust codegen emitters on
//! synthetic fixtures.

use insta::assert_snapshot;
use nishiki_codegen::emitters::{
    self, GroupVariant, ScopeTableKeying, StartWordScan, TrailingLine,
};
use rstest::rstest;

#[rstest]
#[case::without_group(GroupVariant::Omitted, "without_group")]
#[case::with_group(GroupVariant::Included, "with_group")]
fn sc_impl_snapshots(#[case] group: GroupVariant, #[case] suffix: &str) -> Result<(), String> {
    let rendered = emitters::sc_impl(group)?;
    assert_snapshot!(format!("sc_impl_{suffix}"), rendered);
    Ok(())
}

#[rstest]
#[case::scss_css(
    "scss",
    "The patterns a capture group is tokenized with.",
    "Own",
    "Css",
    "CssNested"
)]
#[case::hack_php("hack", "Nested capture rules.", "Local", "Host", "HostNested")]
fn nested_enum_snapshots(
    #[case] label: &str,
    #[case] doc: &str,
    #[case] rule_variant: &str,
    #[case] included_variant: &str,
    #[case] included_enum: &str,
) -> Result<(), String> {
    let rendered = emitters::nested_enum(doc, rule_variant, included_variant, included_enum)?;
    assert_snapshot!(format!("nested_enum_{label}"), rendered);
    Ok(())
}

#[rstest]
#[case::keyed_plain("keyed_plain", "DEMO", ScopeTableKeying::Keyed, None, None)]
#[case::dynamic_with_lint(
    "dynamic_with_lint",
    "SYNTH",
    ScopeTableKeying::Unkeyed,
    Some("the names are the scope names, and a scope ends in S"),
    Some("Extra synthetic scope note.")
)]
fn scope_file_snapshots(
    #[case] label: &str,
    #[case] table: &str,
    #[case] keying: ScopeTableKeying,
    #[case] lint_reason: Option<&str>,
    #[case] extra_doc: Option<&str>,
) -> Result<(), String> {
    let rows = [
        (None, "Source", "source.demo"),
        (
            Some(r#"#[cfg(feature = "lang-extra")]"#),
            "KwControlFlow",
            "keyword.control.flow.demo",
        ),
        (
            None,
            "MetaVeryLongSyntheticIdentifierForWrappingCheck",
            "meta.very.long.synthetic.scope.name.that.exceeds.one.hundred.columns.demo",
        ),
    ];
    let rendered = emitters::scope_file(table, keying, lint_reason, extra_doc, &rows)?;
    assert_snapshot!(format!("scope_file_{label}"), rendered);
    Ok(())
}

#[rstest]
#[case::with_blank("with_blank", 8, "Demo", TrailingLine::Blank)]
#[case::no_blank("no_blank", 16, "Synth", TrailingLine::None)]
fn groups_assert_snapshots(
    #[case] label: &str,
    #[case] needed: usize,
    #[case] engine: &str,
    #[case] trailing: TrailingLine,
) -> Result<(), String> {
    let rendered = emitters::groups_assert(needed, engine, trailing)?;
    let has_trailing_blank = rendered
        .strip_suffix('\n')
        .is_some_and(|rest| rest.ends_with('\n'));
    let expected_blank = trailing == TrailingLine::Blank;
    if has_trailing_blank != expected_blank {
        return Err(format!(
            "trailing blank mismatch for {label}: expected {expected_blank}, got {rendered:?}"
        ));
    }
    assert_snapshot!(format!("groups_assert_{label}"), rendered);
    Ok(())
}

#[rstest]
#[case::u8_default("u8_default", "Demo", "DEMO", None)]
#[case::u16_nine_bits("u16_nine_bits", "Wide", "WIDE", Some(9))]
fn rule_codes_snapshots(
    #[case] label: &str,
    #[case] engine: &str,
    #[case] table: &str,
    #[case] bits: Option<u32>,
) -> Result<(), String> {
    let rendered = emitters::rule_codes(engine, table, &["Root", "String", "Comment"], bits)?;
    assert_snapshot!(format!("rule_codes_{label}"), rendered);
    Ok(())
}

#[rstest]
#[case::enabled(StartWordScan::Enabled, "true")]
#[case::disabled(StartWordScan::Disabled, "false")]
fn words_at_start_snapshots(
    #[case] scan: StartWordScan,
    #[case] suffix: &str,
) -> Result<(), String> {
    let rendered = emitters::words_at_start(scan)?;
    assert_snapshot!(format!("words_at_start_{suffix}"), rendered);
    Ok(())
}

#[rstest]
#[case::two_items("two_items", &["use super::scope::S;", "pub(crate) const LIMIT: usize = 42;"])]
#[case::skips_empty(
    "skips_empty",
    &["pub(crate) enum Alpha { One, Two }", "", "pub(crate) type Beta = Alpha;"]
)]
fn token_blocks_snapshots(#[case] label: &str, #[case] blocks: &[&str]) -> Result<(), String> {
    let rendered = emitters::token_blocks(blocks)?;
    assert_snapshot!(format!("token_blocks_{label}"), rendered);
    Ok(())
}

#[test]
fn token_blocks_leading_empty_has_no_leading_blank_line() -> Result<(), String> {
    let rendered = emitters::token_blocks(&["", "pub(crate) const ONLY: usize = 1;"])?;
    let expected = "pub(crate) const ONLY: usize = 1;\n";
    if rendered != expected {
        return Err(format!("expected {expected:?}, got {rendered:?}"));
    }
    Ok(())
}
