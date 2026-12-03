use super::*;

#[test]
fn it_orders_as_slices_do() {
    let words: [&[u8]; 7] = [b"", b"a", b"an", b"and", b"ant", b"b", b"be"];
    for a in words {
        for b in words {
            assert_eq!(order(a, b), a.cmp(b), "{a:?} against {b:?}");
        }
    }
}

#[test]
fn it_finds_slices_the_same_as_eq_does() {
    let words: [&[u8]; 7] = [b"", b"a", b"an", b"and", b"ant", b"b", b"be"];
    for a in words {
        for b in words {
            assert_eq!(same(a, b), a == b, "{a:?} against {b:?}");
        }
    }
}

#[test]
fn it_finds_words_in_a_list_as_contains_does() {
    let words: [&[u8]; 7] = [b"", b"a", b"an", b"and", b"ant", b"b", b"be"];
    let list: [&[u8]; 3] = [b"an", b"b", b""];
    for word in words {
        assert_eq!(contains(&list, word), list.contains(&word), "{word:?}");
    }
}

#[test]
fn it_finds_heads_and_tails_as_slices_do() {
    let words: [&[u8]; 7] = [b"", b"a", b"an", b"and", b"ant", b"b", b"be"];
    for a in words {
        for b in words {
            assert_eq!(starts_with(a, b), a.starts_with(b), "{a:?} starting {b:?}");
            assert_eq!(ends_with(a, b), a.ends_with(b), "{a:?} ending {b:?}");
        }
    }
}
