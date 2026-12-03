use super::*;

#[test]
fn widths_follow_the_classes() {
    let s = "a_1 \u{3000}\u{663}\u{e9}".as_bytes();
    assert_eq!(word_width(s, 0), 1);
    assert_eq!(word_width(s, 1), 1);
    assert_eq!(digit_width(s, 2), 1);
    assert_eq!(space_width(s, 3), 1);
    assert_eq!(space_width(s, 4), 3);
    assert_eq!(digit_width(s, 7), 2);
    assert_eq!(word_width(s, 9), 2);
    assert_eq!(space_width(s, s.len()), 0);
    assert!(word_before(s, 1));
    assert!(!word_before(s, 4));
    assert!(word_before(s, s.len()));
    assert!(!word_before(s, 0));
}

#[test]
fn identifier_classes_follow_oniguruma() {
    let cases = [
        ('a', false, false, false),
        ('_', false, false, true),
        ('0', false, false, false),
        ('\u{16ee}', true, false, false),
        ('\u{2160}', true, false, false),
        ('\u{3007}', true, false, false),
        ('\u{10140}', true, false, false),
        ('\u{300}', false, true, false),
        ('\u{903}', false, true, false),
        ('\u{20dd}', false, false, false),
        ('\u{488}', false, false, false),
        ('\u{203f}', false, false, true),
        ('\u{fe33}', false, false, true),
        ('\u{ff3f}', false, false, true),
        ('\u{e9}', false, false, false),
        ('\u{663}', false, false, false),
        ('\u{1f600}', false, false, false),
    ];
    for (c, letter_number, mark, connector) in cases {
        assert_eq!(is_letter_number(c), letter_number, "{c:?} \\p{{Nl}}");
        assert_eq!(is_nonenclosing_mark(c), mark, "{c:?} [\\p{{Mn}}\\p{{Mc}}]");
        assert_eq!(is_connector(c), connector, "{c:?} \\p{{Pc}}");
    }
}
