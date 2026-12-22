use rstest::rstest;

use super::*;

#[rstest]
fn it_orders_as_slices_do(
    #[values(b"", b"a", b"an", b"and", b"ant", b"b", b"be")] a: &[u8],
    #[values(b"", b"a", b"an", b"and", b"ant", b"b", b"be")] b: &[u8],
) {
    assert_eq!(order(a, b), a.cmp(b), "{a:?} against {b:?}");
}

#[rstest]
fn it_finds_slices_the_same_as_eq_does(
    #[values(b"", b"a", b"an", b"and", b"ant", b"b", b"be")] a: &[u8],
    #[values(b"", b"a", b"an", b"and", b"ant", b"b", b"be")] b: &[u8],
) {
    assert_eq!(same(a, b), a == b, "{a:?} against {b:?}");
}

#[rstest]
#[case(b"")]
#[case(b"a")]
#[case(b"an")]
#[case(b"and")]
#[case(b"ant")]
#[case(b"b")]
#[case(b"be")]
fn it_finds_words_in_a_list_as_contains_does(#[case] word: &[u8]) {
    let list: [&[u8]; 3] = [b"an", b"b", b""];
    assert_eq!(contains(&list, word), list.contains(&word), "{word:?}");
}

#[rstest]
fn it_finds_heads_and_tails_as_slices_do(
    #[values(b"", b"a", b"an", b"and", b"ant", b"b", b"be")] a: &[u8],
    #[values(b"", b"a", b"an", b"and", b"ant", b"b", b"be")] b: &[u8],
) {
    assert_eq!(starts_with(a, b), a.starts_with(b), "{a:?} starting {b:?}");
    assert_eq!(ends_with(a, b), a.ends_with(b), "{a:?} ending {b:?}");
}
