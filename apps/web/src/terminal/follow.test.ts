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

  it.prop("without spare rows, ending the stream never jumps or drops scrollTop", [View], ([v]) => {
    const running = followScrollTop(view({ ...v, spareRows: 0, ended: false }));
    const ended = followScrollTop(view({ ...v, spareRows: 0, ended: true }));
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

  it("keeps the active row on the bottom edge without predictive overshoot", () => {
    const base: FollowView = {
      rowHeight: 20,
      cursorLine: 99,
      cursorCol: 30,
      rowWidth: 60,
      spareRows: 0,
      ended: false,
      glide: true,
      topInset: 0,
      viewHeight: 400,
      visibleRows: 20,
    };
    assert.strictEqual(followScrollTop(base), 100 * 20 - 400);
    assert.strictEqual(followScrollTop({ ...base, ended: true }), 100 * 20 - 400);
    assert.strictEqual(followScrollTop({ ...base, spareRows: 3 }), (100 + 3) * 20 - 400);
  });
});
