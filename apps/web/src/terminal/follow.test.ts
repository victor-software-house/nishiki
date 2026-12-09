import { assert, describe, it } from "@effect/vitest";
import { Schema } from "effect";

import { followScrollTop } from "@/terminal/follow";
import type { FollowView } from "@/terminal/follow";

const Count = (maximum: number) =>
  Schema.Int.pipe(Schema.check(Schema.isBetween({ minimum: 0, maximum })));
const RowHeight = Schema.Int.pipe(Schema.check(Schema.isBetween({ minimum: 8, maximum: 40 })));

const View = Schema.Struct({
  rowHeight: RowHeight,
  cursorLine: Count(5000),
  cursorCol: Count(400),
  rowWidth: Count(400),
  spareRows: Count(6),
  ended: Schema.Boolean,
  glide: Schema.Boolean,
  topInset: Count(7),
  viewRows: Schema.Int.pipe(Schema.check(Schema.isBetween({ minimum: 1, maximum: 80 }))),
});

/** A view whose height is a whole number of rows, as the stream window lays it out. */
function view(v: typeof View.Type): FollowView {
  const { viewRows, ...rest } = v;
  return { ...rest, viewHeight: viewRows * v.rowHeight, visibleRows: viewRows };
}

describe("followScrollTop", () => {
  it.prop("never scrolls above the top", [View], ([v]) => {
    assert.isAtLeast(followScrollTop(view(v)), 0);
  });

  it.prop("an ended stream never sits lower than a running one", [View], ([v]) => {
    const running = followScrollTop(view({ ...v, ended: false }));
    const ended = followScrollTop(view({ ...v, ended: true }));
    assert.isAtMost(ended, running);
  });

  it.prop("clamped to finalLine, ending on the last row never drops scrollTop", [View], ([v]) => {
    const running = followScrollTop({
      ...view({ ...v, ended: false }),
      finalLine: v.cursorLine,
    });
    const ended = followScrollTop({
      ...view({ ...v, ended: true }),
      finalLine: v.cursorLine,
    });
    assert.strictEqual(ended, running);
  });

  it.prop("without glide, the position stays on whole rows", [View], ([v]) => {
    const top = followScrollTop(view({ ...v, glide: false }));
    assert.strictEqual(top % v.rowHeight, 0);
  });

  it.prop(
    "an ended stream that fills the view puts its last row on the bottom edge",
    [View],
    ([v]) => {
      const ended = view({ ...v, ended: true, glide: true });
      const lastRowBottom = (ended.cursorLine + 1) * ended.rowHeight + ended.topInset;
      if (lastRowBottom < ended.viewHeight) {
        return;
      }
      assert.closeTo(followScrollTop(ended) + ended.viewHeight, lastRowBottom, 1e-9);
    },
  );

  it("keeps one row of padding while revealing and stops smoothly at finalLine", () => {
    const base: FollowView = {
      rowHeight: 20,
      cursorLine: 98,
      cursorCol: 30,
      rowWidth: 60,
      spareRows: 1,
      ended: false,
      glide: true,
      topInset: 0,
      viewHeight: 400,
      visibleRows: 20,
      finalLine: 100,
    };
    // Mid-stream: 1 row of breathing room below row 98 (target row 99).
    assert.strictEqual(followScrollTop(base), 100 * 20 - 400);
    // Penultimate row 99: scrolls to final row 100 (1 row of padding below row 99).
    assert.strictEqual(followScrollTop({ ...base, cursorLine: 99 }), 101 * 20 - 400);
    // Final row 100 while still revealing: stops at row 100 without overshooting.
    assert.strictEqual(followScrollTop({ ...base, cursorLine: 100 }), 101 * 20 - 400);
    // Final row 100 after ended flips true: exact same scrollTop (0 px drop).
    assert.strictEqual(followScrollTop({ ...base, cursorLine: 100, ended: true }), 101 * 20 - 400);
  });
});
