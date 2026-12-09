/** What the follow scroll position depends on, in CSS pixels and rows. */
export interface FollowView {
  /** The height of one row. */
  readonly rowHeight: number;
  /** The row the cursor writes on, from the top of the scrollback. */
  readonly cursorLine: number;
  /** The cursor's column on its row. */
  readonly cursorCol: number;
  /** The width of the widest row so far, in columns. */
  readonly rowWidth: number;
  /** The empty rows kept below the writing row while the stream runs. */
  readonly spareRows: number;
  /** Whether the stream has delivered its last chunk. */
  readonly ended: boolean;
  /** Whether the viewport eases smoothly between rows rather than snapping to whole rows. */
  readonly glide: boolean;
  /** The part of the first row hidden under the view's top edge. */
  readonly topInset: number;
  /** The height of the view. */
  readonly viewHeight: number;
  /** The whole rows the view shows. */
  readonly visibleRows: number;
  /** Final scrollback row of the stream when known, capping spare rows at the document end. */
  readonly finalLine?: number | undefined;
}

/**
 * Computes the scroll position that keeps `spareRows` below the writing row.
 *
 * Clamps at `finalLine` when known.
 * The viewport then stops as the stream reaches its last row instead of dropping backward.
 */
export function followScrollTop(view: FollowView): number {
  const { rowHeight, cursorLine, spareRows, ended, topInset, viewHeight, finalLine } = view;
  const spare = ended ? 0 : spareRows;
  const targetLine =
    finalLine !== undefined ? Math.min(cursorLine + spare, finalLine) : cursorLine + spare;
  if (!view.glide) {
    const hidden = Math.ceil(topInset / rowHeight);
    return Math.max(0, targetLine + 1 + hidden - view.visibleRows) * rowHeight;
  }
  return Math.max(0, (targetLine + 1) * rowHeight + topInset - viewHeight);
}
