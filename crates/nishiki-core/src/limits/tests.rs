use super::*;

#[test]
fn a_report_names_what_it_records() {
    let mut report = LineReport::default();
    assert!(report.is_complete());
    report.record(Limit::Depth);
    report.record(Limit::Work);
    report.record(Limit::RegexCalls);
    assert!(!report.is_complete());
    assert_eq!(
        report.limits().collect::<Vec<_>>(),
        [Limit::Work, Limit::Depth, Limit::RegexCalls]
    );
    let mut merged = LineReport::default();
    merged.record(Limit::Nodes);
    merged.record(Limit::LoopIterations);
    merged.merge(report);
    assert_eq!(
        merged.limits().collect::<Vec<_>>(),
        [
            Limit::Work,
            Limit::Depth,
            Limit::Nodes,
            Limit::RegexCalls,
            Limit::LoopIterations,
        ]
    );
}

#[test]
fn work_saturates() {
    assert_eq!(
        Work {
            per_byte: u32::MAX,
            base: 1,
        }
        .steps(usize::MAX),
        u64::MAX
    );
    assert_eq!(
        Work {
            per_byte: 2,
            base: 3,
        }
        .steps(5),
        13
    );
}

#[test]
fn depth_counts_the_contexts_above_the_root() {
    let limits = Limits::unlimited().to_builder().depth(Some(2)).build();
    assert!(!limits.depth_reached(1));
    assert!(limits.depth_reached(2));
    assert!(!Limits::unlimited().depth_reached(usize::MAX));
    let none = Limits::unlimited().to_builder().depth(Some(0)).build();
    assert!(none.depth_reached(0));
}

#[test]
fn a_budget_sets_only_what_it_names() {
    let limits = Limits::for_budget(Budget::new().with_memory(Some(6_400)));
    assert_eq!(limits.nodes, Some(100));
    assert_eq!(limits.work, Limits::default().work);
}

#[test]
fn builder_constructs_and_overrides_every_limit() {
    let defaults = Limits::new();
    assert_eq!(Limits::builder().build(), defaults);
    assert_eq!(LimitsBuilder::unlimited().build(), Limits::unlimited());
    assert_eq!(defaults.max_end_patterns, Some(32_767));
    assert_eq!(defaults.max_regex_instructions, Some(40_000));
    assert_eq!(defaults.max_regex_calls, Some(256));
    assert_eq!(defaults.max_type_depth, Some(64));
    assert_eq!(defaults.max_qualified_segments, Some(64));
    assert_eq!(defaults.max_loop_iterations, Some(64));

    let custom = Limits::unlimited()
        .to_builder()
        .line_bytes(Some(128))
        .work(Some(Work::new(4, 16)))
        .depth(Some(8))
        .nodes(Some(32))
        .max_end_patterns(Some(10))
        .max_regex_instructions(Some(500))
        .max_regex_calls(Some(12))
        .max_type_depth(Some(6))
        .max_qualified_segments(Some(7))
        .max_loop_iterations(Some(9))
        .build();
    assert_eq!(custom.line_bytes, Some(128));
    assert_eq!(custom.work, Some(Work::new(4, 16)));
    assert_eq!(custom.depth, Some(8));
    assert_eq!(custom.nodes, Some(32));
    assert_eq!(custom.max_end_patterns, Some(10));
    assert_eq!(custom.max_regex_instructions, Some(500));
    assert_eq!(custom.max_regex_calls, Some(12));
    assert_eq!(custom.max_type_depth, Some(6));
    assert_eq!(custom.max_qualified_segments, Some(7));
    assert_eq!(custom.max_loop_iterations, Some(9));
    assert_eq!(LimitsBuilder::from(custom).build(), custom);
}
