//! The lists where a table hands regions to other languages.

use std::collections::BTreeSet;

use nishiki_textmate::__internal::table::{Grammar, NONE};
#[cfg(feature = "lang-haml")]
use rstest::rstest;

use super::{SHIPPED, table};
#[cfg(feature = "lang-haml")]
use crate::Language;

/// Every grammar with tables. HTML's joins when the languages it hands
/// regions to are built.
fn every_table() -> Vec<&'static Grammar> {
    let mut grammars: Vec<&'static Grammar> = SHIPPED.iter().map(|&(grammar, _)| grammar).collect();
    grammars.extend([
        table("javascript"),
        table("make"),
        table("markdown"),
        table("python"),
        table("rust"),
        table("shellscript"),
        table("toml"),
        table("typescript"),
        table("yaml"),
    ]);
    #[cfg(all(feature = "lang-javascript", feature = "lang-css"))]
    grammars.push(table("html"));
    grammars
}

/// Each list that contains a hand-off, with the hand-off's index in
/// [`Grammar::hand_offs`].
fn hand_off_lists(grammar: &Grammar) -> Vec<(usize, usize)> {
    grammar
        .list_hand_offs
        .iter()
        .enumerate()
        .filter_map(|(list, index)| Some((list, usize::from((*index)?))))
        .collect()
}

/// A grammar that hands off names a hand-off or none for every list. Exactly
/// one list names each hand-off. It contains the rules of the hand-off's
/// `before` list, then the rules of its `after` list. Neither part is the
/// list of a hand-off.
#[test]
fn a_hand_off_splits_its_list_in_two() {
    let mut wrong = Vec::new();
    for grammar in every_table() {
        let handed = hand_off_lists(grammar);
        if !grammar.hand_offs.is_empty() && grammar.list_hand_offs.len() != grammar.lists.len() {
            wrong.push(format!("{}: one entry per list", grammar.scope));
        }
        for (index, hand_off) in grammar.hand_offs.iter().enumerate() {
            let lists: Vec<usize> = handed
                .iter()
                .filter(|&&(_, at)| at == index)
                .map(|&(list, _)| list)
                .collect();
            let before = grammar.lists[hand_off.before].rules;
            let after = grammar.lists[hand_off.after].rules;
            let split = match lists.as_slice() {
                &[list] => grammar.lists[list].rules == [before, after].concat(),
                _ => false,
            };
            let part_handed = handed
                .iter()
                .any(|&(list, _)| list == hand_off.before || list == hand_off.after);
            if !split || part_handed {
                wrong.push(format!(
                    "{} hand-off {index} ({})",
                    grammar.scope, hand_off.target.identity.id
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "hand-offs that do not split their list: {}",
        wrong.join(", ")
    );
}

/// A capture runs the handing loop only when its rule can reach a hand-off.
/// `Grammar::handing_captures` lists exactly the capture rules that reach one,
/// in their own list or through a nested rule. A capture missing from it would
/// drop its hand-off.
#[test]
fn the_handing_captures_are_the_captures_that_reach_a_hand_off() {
    let mut wrong = Vec::new();
    for grammar in every_table() {
        let handed: Vec<usize> = hand_off_lists(grammar)
            .into_iter()
            .map(|(list, _)| list)
            .collect();
        let retokenized: BTreeSet<usize> = grammar
            .rules
            .iter()
            .flat_map(|rule| rule.captures.iter().chain(rule.end_captures))
            .map(|cap| cap.retokenize)
            .filter(|&rule| rule != NONE)
            .collect();
        let reaching: Vec<usize> = retokenized
            .into_iter()
            .filter(|&start| {
                let mut seen = BTreeSet::new();
                let mut stack = vec![start];
                while let Some(rule) = stack.pop() {
                    if !seen.insert(rule) {
                        continue;
                    }
                    let list = grammar.rules[rule].list;
                    if handed.contains(&list) {
                        return true;
                    }
                    stack.extend(grammar.lists[list].rules);
                }
                false
            })
            .collect();
        if reaching != grammar.handing_captures {
            wrong.push(format!(
                "{}: {:?}, not {:?}",
                grammar.scope, grammar.handing_captures, reaching
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "handing captures that differ from those that reach a hand-off: {}",
        wrong.join("; ")
    );
}

/// Each hand-off of HAML's table: its language, and how many rules stand before
/// and after the include.
#[cfg(feature = "lang-haml")]
fn haml_hand_offs() -> Vec<(Language, usize, usize)> {
    let grammar = table("haml");
    grammar
        .hand_offs
        .iter()
        .map(|hand_off| {
            (
                Language::from_name(hand_off.target.identity.id).unwrap(),
                grammar.lists[hand_off.before].rules.len(),
                grammar.lists[hand_off.after].rules.len(),
            )
        })
        .collect()
}

/// HAML's filters hand their whole region to Ruby, JavaScript, CSS and
/// Markdown. No rule of HAML's stands around their include.
#[cfg(feature = "lang-haml")]
#[rstest]
#[case(Language::Ruby)]
#[case(Language::JavaScript)]
#[case(Language::Css)]
#[case(Language::Markdown)]
fn haml_hands_its_filters_over_whole(#[case] filter: Language) {
    let hand_offs = haml_hand_offs();
    assert!(
        hand_offs.contains(&(filter, 0, 0)),
        "{filter:?}'s filter: {hand_offs:?}"
    );
}

/// A line of Ruby code, `= expr`, keeps HAML's rules before the include and
/// after it.
#[cfg(feature = "lang-haml")]
#[test]
fn haml_keeps_its_rules_around_a_line_of_ruby_code() {
    let hand_offs = haml_hand_offs();
    assert!(
        hand_offs
            .iter()
            .any(|&(language, before, after)| language == Language::Ruby
                && before > 0
                && after > 0),
        "Ruby code: {hand_offs:?}"
    );
}
