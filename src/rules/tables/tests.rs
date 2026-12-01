use super::*;

/// Every place.
const ANYWHERE: &[Place] = &[Place::Away, Place::LineStart, Place::InWord];

/// A start that allows the bytes `bytes` at the places `places`.
fn start(bytes: &[u8], places: &[Place]) -> Start {
    let mut set = [0_u64; 4];
    for &byte in bytes {
        set[usize::from(byte >> 6)] |= 1 << (byte & 63);
    }
    Start {
        bytes: set,
        places: PlaceSet::of(places),
        matches_at_end: false,
    }
}

/// The list of `place` and `byte`.
fn list(tables: &CandidateLists, place: Place, byte: u8) -> &[usize] {
    let class = usize::from(tables.byte_class[place.index() * 256 + usize::from(byte)]);
    let (first, len) = tables.spans[class];
    &tables.picks[first..first + len]
}

#[test]
fn each_place_and_byte_lists_the_patterns_its_starts_allow_in_order() {
    let starts = [
        start(b"ab", &[Place::Away, Place::LineStart]),
        start(b"a", &[Place::LineStart]),
        start(b"bc", ANYWHERE),
    ];
    let tables = candidate_lists(&starts);
    assert_eq!(list(&tables, Place::Away, b'a'), [0]);
    assert_eq!(list(&tables, Place::LineStart, b'a'), [0, 1]);
    assert_eq!(list(&tables, Place::InWord, b'a'), [0_usize; 0]);
    assert_eq!(list(&tables, Place::Away, b'b'), [0, 2]);
    assert_eq!(list(&tables, Place::InWord, b'b'), [2]);
    assert_eq!(list(&tables, Place::InWord, b'c'), [2]);
    assert_eq!(list(&tables, Place::Away, b'z'), [0_usize; 0]);
}

#[test]
fn a_position_between_two_word_bytes_is_inside_a_word() {
    let s = b"ab cd";
    assert_eq!(place_of(s, 0, b'a'), Place::LineStart);
    assert_eq!(place_of(s, 1, b'b'), Place::InWord);
    assert_eq!(place_of(s, 3, b'c'), Place::Away);
    assert_eq!(place_of(s, 4, b'd'), Place::InWord);
}

#[test]
fn equal_lists_are_stored_once() {
    let starts = [start(b"xy", ANYWHERE)];
    let tables = candidate_lists(&starts);
    assert_eq!(tables.picks, [0]);
    assert_eq!(
        tables.byte_class[usize::from(b'x')],
        tables.byte_class[usize::from(b'y')]
    );
}

#[test]
fn a_pattern_that_needs_a_byte_before_it_is_left_out_at_the_line_start() {
    let starts = [
        start(b"a", &[Place::Away, Place::InWord]),
        start(b"a", ANYWHERE),
    ];
    let tables = candidate_lists(&starts);
    assert_eq!(list(&tables, Place::LineStart, b'a'), [1]);
    assert_eq!(list(&tables, Place::Away, b'a'), [0, 1]);
    assert_eq!(list(&tables, Place::InWord, b'a'), [0, 1]);
}

#[test]
fn a_pattern_past_the_first_word_of_the_sets_keeps_its_position() {
    let mut starts: Vec<Start> = (0..70).map(|_| start(b"q", ANYWHERE)).collect();
    starts.push(start(b"r", ANYWHERE));
    let tables = candidate_lists(&starts);
    assert_eq!(list(&tables, Place::Away, b'r'), [70]);
    assert_eq!(list(&tables, Place::Away, b'q').len(), 70);
}

#[test]
fn word_byte_table_matches_ascii_word_definition() {
    for byte in 0..=255_u8 {
        let expected = byte.is_ascii_alphanumeric() || byte == b'_';
        assert_eq!(is_word_byte(byte), expected, "mismatch at byte {byte}");
    }
}

#[test]
fn any_place_skip_holds_back_blanks_when_either_space_or_tab_has_candidates() {
    let mut byte_class = [0_u16; 768];
    let (_, both_empty) = build_skip_tables(&byte_class, BlankRuns::Skip);
    assert!(both_empty[usize::from(b' ')]);
    assert!(both_empty[usize::from(b'\t')]);

    byte_class[Place::Away.index() * 256 + usize::from(b'\t')] = 1;
    let (_, tab_has_candidate) = build_skip_tables(&byte_class, BlankRuns::Skip);
    assert!(!tab_has_candidate[usize::from(b' ')]);
    assert!(!tab_has_candidate[usize::from(b'\t')]);

    byte_class[Place::Away.index() * 256 + usize::from(b'\t')] = 0;
    byte_class[Place::Away.index() * 256 + usize::from(b' ')] = 1;
    let (_, space_has_candidate) = build_skip_tables(&byte_class, BlankRuns::Skip);
    assert!(!space_has_candidate[usize::from(b' ')]);
    assert!(!space_has_candidate[usize::from(b'\t')]);
}
