use std::str;

use super::*;

#[test]
fn characters_are_found_from_any_of_their_bytes() {
    let s = "a\u{e9}\u{20ac}".as_bytes();
    assert_eq!(char_at(s, 0), Some(('a', 1)));
    assert_eq!(char_at(s, 1), Some(('\u{e9}', 2)));
    assert_eq!(char_at(s, 2), None);
    assert_eq!(char_at(s, 3), Some(('\u{20ac}', 3)));
    assert_eq!(char_at(s, 6), None);
    assert_eq!(char_start(s, 2), 1);
    assert_eq!(char_start(s, 5), 3);
    assert_eq!(char_start(s, 0), 0);
    assert!(is_continuation(s[2]));
    assert!(!is_continuation(s[3]));
}

#[test]
fn char_at_reads_ascii_multibyte_and_continuation_leads() {
    assert_eq!(char_at(b"\x00", 0), Some(('\0', 1)));
    assert_eq!(char_at(b"z", 0), Some(('z', 1)));
    assert_eq!(char_at(b"\x7f", 0), Some(('\x7f', 1)));
    let s = "\u{17f}\u{212a}\u{1f600}".as_bytes();
    assert_eq!(char_at(s, 0), Some(('\u{17f}', 2)));
    assert_eq!(char_at(s, 2), Some(('\u{212a}', 3)));
    assert_eq!(char_at(s, 5), Some(('\u{1f600}', 4)));
    assert_eq!(char_at(s, 1), None, "a continuation byte starts nothing");
    assert_eq!(char_at(s, 6), None, "nor does a later one");
    assert_eq!(char_at(b"\xc3", 0), None, "a lead cut off at the end");
    assert_eq!(char_at(b"\xc3a", 0), None, "a lead before ASCII");
    assert_eq!(char_at(b"\xc0\xaf", 0), None, "an overlong form");
    assert_eq!(char_at(b"\xed\xa0\x80", 0), None, "a surrogate");
    assert_eq!(char_at(b"\xff", 0), None, "a byte no character starts with");
}

#[test]
fn char_at_reads_every_character_as_str_chars_does() {
    let mut buffer = [0; 4];
    for code in 0..=0x10_ffff {
        let Some(c) = char::from_u32(code) else {
            continue;
        };
        let bytes = c.encode_utf8(&mut buffer).as_bytes();
        let expected = str::from_utf8(bytes)
            .ok()
            .and_then(|text| text.chars().next());
        assert_eq!(expected, Some(c));
        assert_eq!(char_at(bytes, 0), Some((c, bytes.len())), "{code:#x}");
        for i in 1..bytes.len() {
            assert_eq!(char_at(bytes, i), None, "{code:#x} at {i}");
        }
    }
}

#[test]
fn char_at_agrees_with_from_utf8_on_every_short_input() {
    let reference = |s: &[u8]| {
        let width = s.first().map_or(0, |&lead| char_len(lead));
        s.get(..width)
            .and_then(|bytes| str::from_utf8(bytes).ok())
            .and_then(|text| text.chars().next())
            .map(|c| (c, width))
    };
    for first in 0..=u8::MAX {
        assert_eq!(char_at(&[first], 0), reference(&[first]), "{first:#x}");
        for second in 0..=u8::MAX {
            let s = [first, second];
            assert_eq!(char_at(&s, 0), reference(&s), "{first:#x} {second:#x}");
        }
    }
}
