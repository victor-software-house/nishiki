use super::parse;

fn holds(selector: &str, scopes: &[&str]) -> Option<(i8, bool)> {
    parse(selector)
        .first()
        .map(|m| (m.priority, m.expr.matches(scopes)))
}

#[test]
fn a_path_finds_its_names_in_order_and_by_prefix() {
    let stack = ["source.js", "meta.script.svelte", "meta.lang.js"];
    assert_eq!(holds("meta.script meta.lang", &stack), Some((0, true)));
    assert_eq!(holds("meta.lang meta.script", &stack), Some((0, false)));
    assert_eq!(holds("meta.scr", &stack), Some((0, false)));
}

#[test]
fn groups_alternatives_and_exclusions() {
    let stack = ["text.html", "meta.script.svelte", "meta.lang.ts"];
    let selector = [
        "L:(meta.script.svelte | meta.style.svelte)",
        "(meta.lang.js | meta.lang.ts) - (meta source)",
    ]
    .join(" ");
    assert_eq!(holds(&selector, &stack), Some((-1, true)));
    let excluded = [
        "text.html",
        "meta.script.svelte",
        "meta.lang.ts",
        "meta.x",
        "source.ts",
    ];
    assert_eq!(holds(&selector, &excluded), Some((-1, false)));
    let inside = [
        "meta.script.svelte",
        "meta.lang.ts",
        "meta.embedded",
        "source.ts",
    ];
    assert_eq!(
        holds("(meta.script.svelte) - (meta source)", &inside),
        Some((0, false))
    );
}

#[test]
fn commas_at_the_top_level_make_separate_selectors() {
    let matchers = parse("R:text.html - comment, L:source.js");
    assert_eq!(matchers.len(), 2);
    assert_eq!(matchers[0].priority, 1);
    assert_eq!(matchers[1].priority, -1);
}
