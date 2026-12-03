# Tasks

## 1. Field-pattern fixes

- [x] 1.1 `codegen/` drops a repeat's arm under the unit and order condition ([design][design], section 2).
  → verify: the arm-drop scenario passes, and the differential test shows 0 differences for Protocol Buffers
  - 2026-11-10: prototyped in the writer of `research/default-matchers`, at [9d804fae][fix-1-prototype], not yet in `codegen/`.
    On a box, its unit tests pass, and the differential test shows 0 differences in 8,292,000 Protocol Buffers matches.
  - 2026-12-02: landed in `codegen/src/matchers/shape.rs` (`drop_covered_arms`, [`4157c39c`][c-4157c39c]) with unit tests in `codegen/src/matchers/tests.rs` and differential coverage in `crates/nishiki-langs/src/proto/tests.rs` ([`98bb9820`][c-98bb9820]).
- [x] 1.2 The generated scan skips starts under the four conditions ([design][design], section 3).
  → verify: the keyword scenario passes, and the differential test shows 0 differences for Protocol Buffers
  - 2026-11-11: prototyped in the writer of `research/matchers-on-main`, at [30390626][fix-2-prototype], not yet in `codegen/`.
    On a box, the keyword case passes, and the differential test shows 0 differences in 8,292,000 Protocol Buffers matches.
    [The design][design], section 3.4, has the rows.
  - 2026-12-02: landed in `codegen/src/matchers/shape.rs` (`scan_skip`) and `writer.rs` ([`4157c39c`][c-4157c39c]) with unit tests in `codegen/src/matchers/tests.rs` and `a_skip_keeps_a_match_inside_the_failed_run` in `crates/nishiki-langs/src/proto/tests.rs` ([`98bb9820`][c-98bb9820]).
- [x] 1.3 Protocol Buffers' field lines end uncut.
  → verify: the field lines of 101 and 12,001 bytes end uncut under the default limits, in release and debug builds
  - 2026-11-10: with the prototype of fix 1 alone, in release and debug builds on a box:
    - the 101-byte line ends uncut;
    - the 12,001-byte line still ends at `Limit::Work`, so it waits for task 1.2 ([design][design], section 3).
  - 2026-11-11: with the prototypes of both fixes, at [30390626][fix-2-prototype], both lines end uncut in release and debug builds on a box.
  - 2026-12-02: verified in `tests/it/limits/proto.rs` (`a_failing_field_retried_at_every_start_ends_under_the_work_limit` and `a_long_failing_field_ends_under_the_work_limit`, [`98bb9820`][c-98bb9820]), running on every CI build.

Protocol Buffers moves to generated matchers in [rule-table-codegen][rule-table-codegen] task 1.1 only after these.

[c-4157c39c]: https://github.com/victor-software-house/nishiki/commit/4157c39c
[c-98bb9820]: https://github.com/victor-software-house/nishiki/commit/98bb9820
[design]: design.md
[fix-1-prototype]: https://github.com/victor-software-house/nishiki-archive/commit/9d804fae0de3b6073f38e3faf57d77ca915583cf
[fix-2-prototype]: https://github.com/victor-software-house/nishiki-archive/commit/30390626b75a582a60da875573339ee08c0286a9
[rule-table-codegen]: ../2026-12-03-rule-table-codegen/tasks.md
