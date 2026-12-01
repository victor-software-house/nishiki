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

mod tab_grammar {
    use std::sync::OnceLock;

    use super::{ANYWHERE, BlankRuns, RuleDefinition, Start, Tables, start};
    use crate::arena::{Arena, ROOT};
    use crate::language::Parts;
    use crate::limits::{Limits, LineReport};
    use crate::rules::{
        Act, Captures, Grammar, Lexer, ScopeName, Scratch, Tabled, Text, WideSpaceLookbehind,
        table_scan,
    };
    use crate::scope::{Scope, Scopes, TABLES, scopes};

    #[derive(Clone, Copy, Debug)]
    pub(super) struct TabGrammar;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(super) struct Root;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum TabPattern {
        TabFoo,
    }

    const ROOT_SCOPE: Scope = Scope::dynamic(1);
    const TAB_FOO: Scope = Scope::dynamic(2);

    impl Grammar for TabGrammar {
        type Scope = Scope;
        const NO_SCOPES: Scopes<Scope> = Scope::NO_SCOPES;
        type Rule = Root;
        type Pattern = TabPattern;
        type Nested = ();
        type Extra = ();
        type Kept = ();

        const NAME: &'static str = "tab-skip-test";
        const ROOT: Root = Root;
        const SOURCE: Scope = ROOT_SCOPE;
        const GROUPS: usize = 1;
        const BLANK_RUNS: BlankRuns = BlankRuns::Skip;

        fn scope(scope: Scope) -> ScopeName {
            ScopeName::Fixed(scope)
        }

        fn rule_code(_: Root) -> u16 {
            0
        }

        fn rule_from_code(_: u16) -> Root {
            Root
        }

        fn rule_name(_: Root) -> Scopes<Scope> {
            Scope::NO_SCOPES
        }

        fn rule_content(_: Root) -> Scopes<Scope> {
            Scope::NO_SCOPES
        }

        fn pattern_act(_: TabPattern) -> Act<Self> {
            Act::Match(scopes![TAB_FOO])
        }

        fn pattern_captures(_: TabPattern) -> Captures<Self> {
            (&[], &[])
        }

        fn scan(lexer: &mut Lexer<'_, Self>) -> Option<(usize, TabPattern, usize)> {
            table_scan(lexer)
        }

        fn matcher(lexer: &mut Lexer<'_, Self>, _: TabPattern, p: usize) -> Option<usize> {
            lexer.s.get(p..)?.starts_with(b"\tfoo").then_some(p + 4)
        }

        fn tokenize_nested(_: &mut Lexer<'_, Self>, (): (), _: usize, _: usize, _: u32) {}
    }

    impl WideSpaceLookbehind for TabGrammar {
        const LOOKS_BEHIND_AT_A_WIDE_SPACE: bool = false;
    }

    impl Tabled for TabGrammar {
        const WORDS_AT_START: bool = false;

        fn pattern_start(_: TabPattern) -> Start {
            start(b"\t", ANYWHERE)
        }

        fn tables(_: Root) -> &'static Tables<Self> {
            static TABLES_CELL: OnceLock<Tables<TabGrammar>> = OnceLock::new();
            TABLES_CELL.get_or_init(|| {
                Tables::build(RuleDefinition {
                    name: Scope::NO_SCOPES,
                    content: Scope::NO_SCOPES,
                    end: None,
                    backref: None,
                    patterns: &[TabPattern::TabFoo],
                })
            })
        }
    }

    pub(super) fn lex(bytes: &[u8]) -> Vec<(usize, String)> {
        let mut arena = Arena::new(None, &TABLES);
        assert_eq!(arena.named_scope("source.tab-skip-test"), Some(ROOT_SCOPE));
        assert_eq!(arena.named_scope("tab.foo.test"), Some(TAB_FOO));
        let limits = Limits::default();
        let mut tokens = Vec::new();
        let mut report = LineReport::default();
        let mut scratch = Scratch::<TabGrammar>::default();
        let text = Text {
            bytes,
            start: 0,
            anchored: false,
            anchored_at_root: false,
        };
        let parts = Parts {
            arena: &mut arena,
            limits: &limits,
            out: &mut tokens,
            report: &mut report,
            work_remaining: u64::MAX,
        };
        let _ = Lexer::new(parts, text, ROOT, &mut scratch).run();
        tokens
            .iter()
            .map(|token| {
                (
                    token.end(),
                    arena
                        .scopes(token.stack().raw())
                        .next()
                        .unwrap_or("")
                        .to_owned(),
                )
            })
            .collect()
    }
}

#[test]
fn table_scan_decides_mixed_blank_run_at_first_blank() {
    #[cfg(target_pointer_width = "64")]
    assert_eq!(size_of::<Tables<tab_grammar::TabGrammar>>(), 8);

    // A tab at the start of a blank run matches `\tfoo`.
    assert_eq!(
        tab_grammar::lex(b"x\tfoo"),
        vec![(1, String::new()), (5, "tab.foo.test".to_owned())]
    );
    // A leading space starts the `" \t"` run, so `BlankRuns::Skip` skips the
    // whole run instead of letting `any_place_skip` step over `' '` into
    // `'\t'`.
    assert_eq!(tab_grammar::lex(b"x \tfoo"), vec![(6, String::new())]);
}
