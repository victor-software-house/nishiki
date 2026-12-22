use nishiki::unstable::codegen::starts::{
    BackrefStart, Start, can_match_empty, start, takes_one_blank,
};
use rstest::rstest;

/// Where a match of `regex` can start, with back references at a quote.
fn quoted(regex: &str) -> Start {
    start(regex, BackrefStart::Quote)
}

/// Where a match of `regex` can start, with back references at any byte.
fn any(regex: &str) -> Start {
    start(regex, BackrefStart::Any)
}

/// Whether some alternative of `regex` takes one blank, then a non-blank.
fn one_blank(regex: &str) -> bool {
    takes_one_blank(regex, BackrefStart::Quote)
}

/// A single blank, then a character that is not a blank, takes one blank.
#[test]
fn a_single_blank_then_a_character_that_is_not_a_blank_takes_one_blank() {
    assert!(one_blank(r"\s-\s"));
    assert!(!one_blank(r"\s+x"));
}

/// A line feed after the blank counts as a character that is not a blank.
#[test]
fn a_line_feed_after_the_blank_counts_as_a_character_that_is_not_a_blank() {
    assert!(one_blank(r".\n"));
}

/// A negative lookbehind whose body cannot match a blank is stepped over.
#[test]
fn a_negative_lookbehind_whose_body_cannot_match_a_blank_is_stepped_over() {
    assert!(one_blank(r"(\)|(?<!\.\.\.).\n)"));
}

/// A negative lookbehind whose body can match a blank is not stepped over.
#[test]
fn a_negative_lookbehind_whose_body_can_match_a_blank_is_not_stepped_over() {
    assert!(!one_blank(r"(?<! ).\n"));
    assert!(!one_blank(r"(?<!\s\s).\n"));
    assert!(!one_blank(r"(?<!(a)\1).\n"));
}

/// Each alternative of a leading group runs on into the rest.
#[test]
fn a_leading_groups_alternatives_each_run_on_with_the_rest() {
    assert!(one_blank(r"(;|(^|\s)#\s).*$"));
    assert!(!one_blank(r"(;|#)\s.*$"));
}

/// A quantified leading group does not distribute.
#[test]
fn a_quantified_leading_group_does_not_distribute() {
    assert!(!one_blank(r"(a|\s)+x"));
}

/// A leading group with an anchor counts only through its blank branch.
#[test]
fn a_leading_group_with_an_anchor_counts_only_through_its_blank_branch() {
    assert!(one_blank(r"(^|\s)#\s"));
    assert!(!one_blank(r"(^|a)#\s"));
}

/// A match of only a lookahead, or an optional atom, can match the empty text.
#[test]
fn a_lookahead_or_an_optional_atom_can_match_the_empty_text() {
    assert!(can_match_empty(r"(;)|(?=[)}])"));
    assert!(can_match_empty("a?"));
    assert!(!can_match_empty(r"(;)|[)}]"));
    assert!(!can_match_empty(r"\b\w+"));
}

/// An anchor, a negative lookahead or an optional atom can match where no
/// byte follows.
#[rstest]
#[case("$")]
#[case(r"\z")]
#[case("(?=$)")]
#[case("(?!x)")]
#[case("a?")]
#[case(r"(;)|(?=[)}]|$)")]
#[case(r"(\w*)\1")]
fn an_anchor_a_negative_lookahead_or_an_optional_atom_can_match_at_the_end(#[case] regex: &str) {
    assert!(quoted(regex).matches_at_end, "{regex}");
}

/// A lookahead that needs a byte cannot match where no byte follows.
#[rstest]
#[case("(?=<<)")]
#[case(r"(?=\n)")]
#[case("(?=[)}])")]
#[case(r"\b\w+")]
#[case(r"(?<=\{)(\s+)")]
fn a_lookahead_that_needs_a_byte_cannot_match_at_the_end(#[case] regex: &str) {
    assert!(!quoted(regex).matches_at_end, "{regex}");
}

/// A lookbehind that needs a byte cannot match at the start of the line.
#[rstest]
#[case(r"(?<=\.)foo")]
#[case(r"(?<=\w)x")]
#[case("(?<=ab)x")]
#[case("(?:(?<=,)|(?<=;))x")]
fn a_lookbehind_that_needs_a_byte_cannot_match_at_the_line_start(#[case] regex: &str) {
    assert!(!quoted(regex).places.line_start, "{regex}");
}

/// A lookbehind that can hold with no byte before it, or that a match can skip,
/// can match at the start of the line.
#[rstest]
#[case(r"(?<=^|\s)x")]
#[case(r"(?<=\.)?x")]
#[case(r"x|(?<=\.)y")]
#[case(r"(?<!\.)x")]
fn a_lookbehind_that_needs_no_byte_can_match_at_the_line_start(#[case] regex: &str) {
    assert!(quoted(regex).places.line_start, "{regex}");
}

/// A lookbehind of one character with no word character cannot match inside
/// a word.
#[rstest]
#[case(r"(?<=\.)foo")]
#[case(r"(?<=[,(])\s*x")]
#[case(r"(?<=\{)(\s+)")]
#[case(r"(?<=\W)x")]
fn a_lookbehind_of_one_non_word_character_cannot_match_inside_a_word(#[case] regex: &str) {
    assert!(!quoted(regex).places.in_word, "{regex}");
}

/// A lookbehind that a word character can satisfy can match inside a word.
#[rstest]
#[case(r"(?<=\w)x")]
#[case("(?<=[a.])x")]
#[case("(?<=..)x")]
#[case("(?<=.)x")]
fn a_lookbehind_that_a_word_character_satisfies_can_match_inside_a_word(#[case] regex: &str) {
    assert!(quoted(regex).places.in_word, "{regex}");
}

/// A lookbehind or `\b` after an item that can take the next byte leaves the
/// start free.
#[test]
fn a_lookbehind_or_a_boundary_after_an_item_that_can_take_a_byte_leaves_the_start_free() {
    assert!(quoted("x?(?<=x)y").places.line_start);
    assert!(!quoted(r"\s*(?<=\.)x").places.in_word);
    assert!(quoted(r"\s*(?<=\.)x").places.line_start);
    assert!(!quoted(r"\s*\bx").places.in_word);
    assert!(quoted(r"a?\bx").places.in_word);
    assert!(!quoted(r"(?<=\.)\s*x").places.line_start);
}

/// A back reference or a call that can match empty can match where no byte
/// follows.
#[rstest]
#[case(r"(\w*)\1")]
#[case(r"(?<n>a*)\k<n>")]
#[case(r"(?<n>a*)\g<n>")]
#[case(r"(a*)(?=\1)")]
fn a_back_reference_or_a_call_that_can_match_empty_can_match_at_the_end(#[case] regex: &str) {
    assert!(any(regex).matches_at_end, "{regex}");
}

/// A back reference in a lookahead that needs a byte cannot match at the end.
#[test]
fn a_back_reference_in_a_lookahead_that_needs_a_byte_cannot_match_at_the_end() {
    assert!(!any(r#"(?=(?><<[-~]("?)(SQL)\b\1))"#).matches_at_end);
}

/// A back reference behind a byte the match needs cannot match where no byte
/// follows.
#[test]
fn a_back_reference_behind_a_needed_byte_cannot_match_at_the_end() {
    assert!(!any(r"<(\w*)\1").matches_at_end);
}

/// A back reference that can repeat an empty capture can match at the end.
#[rstest]
#[case(r"(a?)\1")]
#[case(r"(?:x|())\1")]
#[case(r"(?=(a?))\1")]
fn a_back_reference_that_can_repeat_an_empty_capture_can_match_at_the_end(#[case] regex: &str) {
    assert!(any(regex).matches_at_end, "{regex}");
}

/// Every form of a call or a back reference keeps a match where no byte
/// follows.
#[rstest]
#[case(r"(?<n>a*)\g'n'")]
#[case(r"(?<n>a*)\k'n'")]
#[case(r"(a*)\g<-1>")]
#[case(r"(a*)\g<1>")]
#[case(r"a*\g<0>")]
fn every_form_of_a_call_or_a_back_reference_keeps_a_match_at_the_end(#[case] regex: &str) {
    assert!(any(regex).matches_at_end, "{regex}");
}

/// A call of the group it sits in is not followed.
#[test]
fn a_call_of_the_group_it_sits_in_is_not_followed() {
    assert!(!any(r"(?<n>a\g<n>?b)").matches_at_end);
    assert!(any(r"(?<n>a\g<n>|)").matches_at_end);
}

/// A `\G` anchor is zero-width, so the following atoms still limit start bytes.
/// A bare `\G` or optional prefix before `\G$` still matches at any byte and at
/// line end.
#[test]
fn a_last_match_anchor_keeps_following_start_bytes() {
    let gx = any(r"\Gx");
    assert_eq!(gx.bytes, [0, 1 << (b'x' - 64), 0, 0]);
    assert!(!gx.matches_at_end);
    let opt = any(r"x?\Gy");
    assert_eq!(
        opt.bytes,
        [0, (1 << (b'x' - 64)) | (1 << (b'y' - 64)), 0, 0]
    );
    assert!(!opt.matches_at_end);
    let bare = any(r"\G");
    assert_eq!(bare.bytes, [u64::MAX; 4]);
    assert!(bare.matches_at_end);
    let hack = any(r"(?i)(\\)?\bG(ender\Gender|lobIterator)\b");
    assert_ne!(hack.bytes, [u64::MAX; 4]);
    assert!(!hack.matches_at_end);
    assert!(!any(r"a\Gb").matches_at_end);
    assert!(any(r"x?\G$").matches_at_end);
}

/// A named back reference counts as empty where a numbered one does.
#[test]
fn a_named_back_reference_counts_as_empty_where_a_numbered_one_does() {
    assert!(any(r"(?<n>a?)\k<n>").matches_at_end);
    assert!(!any(r"(?=<<(?<n>x?)\k<n>)").matches_at_end);
}

/// An item before `\b` is safe in a word unless a match starts there and
/// none earlier.
#[test]
fn an_item_before_a_boundary_is_safe_in_a_word_unless_no_earlier_start_exists() {
    assert!(quoted(r"a?\b-").places.in_word);
    assert!(quoted(r"(?:a\b)?-").places.in_word);
    assert!(
        !quoted(r"(?:([-:\\_\p{L}\d])*\\)?\b(?i:Add|Get)")
            .places
            .in_word
    );
    let names = r"(')?((?:\b[\p{Lu}\p{Lt}]['_\p{Ll}\p{Lu}\p{Lt}\d]*\.)*)\b([\p{Lu}\p{Lt}])";
    assert!(!quoted(names).places.in_word);
    assert!(!quoted(r"[\w-]*\bx").places.in_word);
    assert!(any(r"(\w*)\1\bx").places.in_word);
    assert!(quoted(r"\G[\w-]*\bx").places.in_word);
}

/// A pattern kept out of words for an earlier start is tried where the scan
/// starts.
#[test]
fn a_pattern_kept_out_of_words_for_an_earlier_start_is_tried_where_the_scan_starts() {
    assert!(quoted(r"(?:([-:\\_\p{L}\d])*\\)?\b(?i:Add|Get)").in_word_first);
    assert!(!quoted(r"\s*\bx").in_word_first);
    let names = r"(')?((?:\b[\p{Lu}\p{Lt}]['_\p{Ll}\p{Lu}\p{Lt}\d]*\.)*)\b([\p{Lu}\p{Lt}])";
    assert!(!quoted(names).in_word_first);
    assert!(!quoted(r"a?\b-").in_word_first);
}

/// A run after a lookaround cannot move a match inside a word to the word's
/// start.
#[rstest]
#[case(r"(?=b)\w*\b-")]
#[case(r"(?<=a)\w*\b-")]
#[case(r"(?=b)(?:\w*)\b-")]
#[case(r"(?:(?=b)|-)\w*\b-")]
#[case(r"(?:-?(?=b))\w*\b-")]
fn a_run_after_a_lookaround_cannot_move_a_match_to_the_words_start(#[case] regex: &str) {
    assert!(any(regex).places.in_word, "{regex}");
}

/// A run with no lookaround before it moves a match inside a word to the word's
/// start.
#[rstest]
#[case(r"-?\w*\b-")]
#[case(r"\w*\b-")]
#[case(r"(?:\w*)\b-")]
fn a_run_with_no_lookaround_before_it_moves_a_match_to_the_words_start(#[case] regex: &str) {
    assert!(!any(regex).places.in_word, "{regex}");
}

/// A reversed interval such as `{1,0}` is an optional repeat, as Oniguruma
/// reads it.
#[test]
fn a_reversed_interval_is_an_optional_repeat() {
    let comment = quoted(r"^\s+{1,0}(//[!/]+)");
    assert_ne!(comment.bytes[0] & (1 << b'/'), 0);
    assert_ne!(comment.bytes[0] & (1 << b' '), 0);
}

/// A range above ASCII starts with its own lead bytes and no others.
#[test]
fn a_range_above_ascii_starts_with_its_own_lead_bytes() {
    assert_eq!(quoted("[à-ÿ]").bytes, [0, 0, 0, 1 << (0xc3 - 0xc0)]);
    let names = quoted(r"[_\x7F-\x{10FFFF}]");
    assert_eq!(names.bytes[2], 0);
    assert_eq!(names.bytes[3], (1 << (0xf5 - 0xc0)) - (1 << (0xc2 - 0xc0)));
}

/// Under `(?i)`, a lookbehind class that contains `\w` still keeps the match
/// out of words.
#[test]
fn an_insensitive_lookbehind_that_holds_a_word_class_keeps_out_of_words() {
    assert!(!quoted(r"(?i)(?<![-\w])ab").places.in_word);
    assert!(!quoted(r"(?<![-\w])ab").places.in_word);
}

/// A lookbehind of `\B` or `\G` can hold inside a word, so a match after it
/// can start there.
#[rstest]
#[case(r"(?<=\B)x")]
#[case(r"(?<=\G)x")]
fn a_lookbehind_of_an_anchor_that_holds_in_a_word_can_match_inside_a_word(#[case] regex: &str) {
    assert!(quoted(regex).places.in_word, "{regex}");
}

/// A lookbehind of `\b` or `^` cannot hold inside a word, so no match after it
/// starts there.
#[rstest]
#[case(r"(?<=\b)x")]
#[case(r"(?<=^)x")]
fn a_lookbehind_of_an_anchor_that_cannot_hold_in_a_word_keeps_out_of_words(#[case] regex: &str) {
    assert!(!quoted(regex).places.in_word, "{regex}");
}
