use indoc::{formatdoc, indoc};

use crate::{Language, test_support};

fn stack_of(text: &str, needle: &str) -> Vec<String> {
    test_support::rows::lex(Language::Markdown, text)
        .into_iter()
        .flatten()
        .find(|(part, _)| part == needle)
        .map_or_default(|(_, stack)| stack)
}

#[test]
fn a_bare_quote_line_closes_a_list_in_a_vue_markdown_template() {
    let rows = test_support::rows::lex(
        Language::Markdown,
        indoc! {r#"
            > ```vue
            > <template lang="md">
            > - item
            >
            > after
            > </template>
            > ```
        "#},
    );
    let after = rows[4]
        .iter()
        .find(|(text, _)| text == "after")
        .expect("after token on line 4");
    assert!(
        !after
            .1
            .iter()
            .any(|scope| scope == "markup.list.unnumbered.markdown"),
        "list stayed open across bare quote line: {:?}",
        after.1
    );
    assert!(
        after
            .1
            .iter()
            .any(|scope| scope == "meta.paragraph.markdown"),
        "after should be a plain paragraph: {:?}",
        after.1
    );
}

#[test]
fn a_whitespace_line_closes_a_vue_fence_inside_an_html_block_of_a_lang_md_body() {
    let doc = [
        "```vue",
        r#"<docs lang="md">one line</docs>"#,
        "<template>",
        "  <p>a</p>",
        "",
        "1. item",
        "   ~~~vue",
        "   <script setup>",
        "   const x = 1",
        "   ",
        "   const y = 2",
        "```",
    ]
    .join("\n");
    let rows = test_support::rows::lex(Language::Markdown, &doc);
    let const_y = rows[10]
        .iter()
        .find(|(text, _)| text.contains("const y"))
        .expect("const y token on line 10");
    assert!(
        const_y
            .1
            .iter()
            .any(|scope| scope == "meta.paragraph.markdown"),
        "vue fence should have closed on the whitespace-only line: {:?}",
        const_y.1
    );
    assert!(
        !const_y.1.iter().any(|scope| scope == "source.js"),
        "nested script stayed open past the whitespace-only line: {:?}",
        const_y.1
    );
}

#[test]
fn a_less_pop_in_a_vue_fence_inside_a_ts_script_reopens_tag_stuff_at_g() {
    let rows = test_support::rows::lex(
        Language::Markdown,
        indoc! {r#"
            ```vue
            <script setup lang="ts">
            const x = {
            ```vue
            <style lang="less">)
            */ x
            </style>
            <template><p>after</p></template>
            ```
        "#},
    );
    let star = rows[5]
        .iter()
        .find(|(text, _)| text == "*")
        .expect("star token on line 5");
    assert!(
        star.1
            .iter()
            .any(|scope| scope == "meta.attribute.unrecognized.*.html"),
        "expected meta.tag-stuff attribute scope after VueBodyWhile set \\G: {:?}",
        star.1
    );
    let after = rows[7]
        .iter()
        .find(|(text, _)| text.contains("after"))
        .expect("after token on line 7");
    assert!(
        after.1.iter().any(|scope| scope == "source.css.less"),
        "expected Less body to reopen after </style> tag-stuff close: {:?}",
        after.1
    );
}

#[test]
fn an_empty_remainder_at_root_leaves_embedded_markdown_state_unchanged() {
    use crate::arena::{Arena, ROOT};
    use crate::language::{Context, Line};
    use crate::limits::{Limits, LineReport};
    use crate::markdown;
    use crate::scope::TABLES;
    use crate::scratch::Scratch;

    let mut arena = Arena::new(None, &TABLES);
    let state = markdown::start_embedded(&mut arena, ROOT);
    let mut scratch = Scratch::default();
    scratch.core.start_line();
    let limits = Limits::default();
    let mut out = Vec::new();
    let mut report = LineReport::default();
    let mut cx = Context::new(&mut scratch, &mut arena, &limits, &mut out, &mut report);
    let never = |_: &[u8], _: usize| false;
    let (finished, halt) = markdown::lex_until(&mut cx, Line::new(">", 1), state, &never, None);
    assert_eq!(halt, None);
    assert_eq!(finished.state(), state);
}

/// A `vue` fence opens mid-line where a rule-engine language's begin match
/// ends, since `\G` matches there.
/// Less pops the host at root, and CSS and SCSS run on the rule engine.
#[test]
fn a_vue_fence_opens_where_a_rule_engine_rule_begins() {
    let cases: [(&str, &str, &str, &[&str]); 3] = [
        ("css", "/*", "css", &["comment.block.css"]),
        ("scss", "/*", "scss", &["comment.block.scss"]),
        ("less", "{", "less", &["meta.property-list.less"]),
    ];
    for (fence, opener, embedded, rules) in cases {
        let text = formatdoc! {"
            ```{fence}
            x
            {opener}````vue
            <p>a</p>
            ````
            ```
            after"};
        let mut body = vec![
            "text.html.markdown".to_owned(),
            "markup.fenced_code.block.markdown".to_owned(),
            format!("meta.embedded.block.{embedded}"),
        ];
        body.extend(rules.iter().map(|rule| (*rule).to_owned()));
        body.push("markup.fenced_code.block.markdown".to_owned());
        let mut language = body.clone();
        language.push("fenced_code.block.language.markdown".to_owned());
        assert_eq!(stack_of(&text, "vue"), language, "{fence} {opener:?}");
        let mut tag = body;
        tag.push("entity.name.tag.p.html.vue".to_owned());
        assert_eq!(stack_of(&text, "p"), tag, "{fence} {opener:?}");
        assert_eq!(
            stack_of(&text, "after"),
            ["text.html.markdown", "meta.paragraph.markdown"],
            "{fence} {opener:?}"
        );
    }
}
