use indoc::indoc;

use super::*;
use crate::compile::compile;
use crate::compile::link::link;

#[test]
fn range_queries_record_before_and_after_hits() {
    let starts = [5, 12];
    let tracked = TrackedStarts {
        starts: &starts,
        hit: Cell::new(None),
    };
    assert_eq!(tracked.first(b"0123456789abcdef", 0, 10), Some(5));
    assert_eq!(tracked.hit.get(), Some(5));
}

#[test]
fn root_query_invalidates_cache_when_from_moves_backward() {
    let json = indoc! {r#"
        {
            "scopeName": "text.host",
            "patterns": [
                { "name": "markup.tag.host", "match": "TAG" }
            ]
        }
    "#};
    let unlinked = Box::leak(Box::new(compile(json).unwrap()));
    let grammar = link(unlinked, &[], None, &[]).unwrap();
    let mut scratch = Scratch::default();
    let line = "xxTAGyyyyyyyyyy";
    let cells = scratch.open_line(grammar, line.as_bytes());
    let mut query = RootQuery {
        grammar,
        cells,
        s: &mut scratch,
        line_len: line.len(),
        end: line.len() + 1,
        allow_a: DocStart::Open,
        steps: 10_000,
        stopped: false,
        last_origin: 0,
    };
    assert_eq!(
        query.first_root_start(line.as_bytes(), LineFeed::Present, 10, None),
        None
    );
    assert_eq!(
        query.first_root_start(line.as_bytes(), LineFeed::Present, 0, None),
        Some(2)
    );
}
