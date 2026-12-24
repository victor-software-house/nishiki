//! Tests for `catalog`.

use nishiki::unstable::codegen::tables::RuleTables;

use super::generate_for;
use super::specs::BASE_EMIT;
use crate::emit::EmitSpec;
use crate::languages::proto::PROTO;
use crate::root;

#[test]
fn refuses_to_write_shipped_table_from_test_data_grammar() {
    let root = root().expect("repo root");
    let bad_tables = RuleTables {
        language: "abap",
        grammar: "abap",
        ..PROTO
    };
    let bad_emit = EmitSpec {
        language: "abap",
        grammar: "abap",
        engine: "Abap",
        table: "ABAP",
        suffix: "abap",
        ..BASE_EMIT
    };
    let error =
        generate_for(&root, &bad_tables, &bad_emit).expect_err("testData grammar must be refused");
    assert!(
        error.to_string().contains("testData"),
        "expected testData refusal, got: {error}"
    );
}
