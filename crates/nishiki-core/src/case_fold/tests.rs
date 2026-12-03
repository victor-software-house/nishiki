use super::*;

#[test]
fn a_fold_stands_for_its_letters_in_either_case() {
    let text = "\u{df}\u{fb03}\u{17f}".as_bytes();
    assert_eq!(literal_at(text, 0, b"SSe"), Some((2, 2)));
    assert_eq!(literal_at(text, 2, b"ffix"), Some((3, 3)));
    assert_eq!(literal_at(text, 5, b"s"), Some((2, 1)));
    assert_eq!(literal_at(text, 0, b"s"), None, "half of `ss` is no match");
    assert_eq!(literal_at(text, 2, b"ffl"), None);
    assert_eq!(literal_at("\u{e9}".as_bytes(), 0, b"e"), None);
    assert_eq!(letters('a'), None, "ASCII is the caller's");
}

#[test]
fn a_literal_ends_after_the_characters_that_fold_to_it() {
    let text = "X\u{fb01}eld\u{df}e\u{17f}".as_bytes();
    assert_eq!(literal_end(text, 1, b"field"), Some(7));
    assert_eq!(literal_end(text, 1, b"FIELDSSES"), Some(text.len()));
    assert_eq!(literal_end(text, 1, b"fieldse"), None, "half of `ss`");
    assert_eq!(literal_end(text, 0, b"xfi"), Some(4));
    assert_eq!(literal_end(text, 0, b"xfie"), Some(5));
    assert_eq!(literal_end(text, 1, b"f"), None, "half of `fi`");
    assert_eq!(literal_end(text, 1, b""), Some(1));
    assert_eq!(literal_end(b"ab", 0, b"abc"), None, "past the end");
}

#[test]
fn a_word_lowers_each_fold_to_its_letters() {
    let mut buf = [0; 8];
    let text = "A\u{fb03}X\u{212a}".as_bytes();
    assert_eq!(lower_into(text, &mut buf), Some(6));
    assert_eq!(&buf[..6], b"affixk");
    assert_eq!(lower_into("\u{e9}".as_bytes(), &mut buf), None);
    assert_eq!(lower_into(b"abcdefghi", &mut buf), None, "too long");
    assert_eq!(lower_into(b"", &mut buf), Some(0));
}

#[test]
fn a_reference_matches_a_text_with_the_same_folds() {
    let fi = "\u{fb01}lter>".as_bytes();
    assert_eq!(
        reference_end(b"</FILTER>", 2, "\u{fb01}lter".as_bytes()),
        Some(8)
    );
    assert_eq!(reference_end(fi, 0, b"filter"), Some(7));
    assert_eq!(reference_end(fi, 0, b"f"), None, "half of `fi`");
    assert_eq!(reference_end(fi, 0, b"fil"), Some(4));
    let e = "\u{e9}t\u{e9}".as_bytes();
    assert_eq!(reference_end(e, 0, e), Some(e.len()));
    assert_eq!(reference_end(e, 0, b"ete"), None, "no fold to ASCII");
    assert_eq!(reference_end(b"ab", 0, b"abc"), None, "past the end");
}
